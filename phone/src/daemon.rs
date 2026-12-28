//! The service: the music goes on with the window closed. It is started by the
//! first call on the bus and leaves by itself after ten quiet minutes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use music::connect::Repeat;
use music::{Album, LyricsProvider, LyricsQuery, MusicProvider, Playlist, SavedArtist, SignIn, Track, TrackKey};
use serde_json::{Value, json};
use zbus::blocking::{Connection, connection::Builder};
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedValue, Str, Value as Z};

use crate::deck::{Deck, Mode, Note, Sleep};
use crate::{BUS, IFACE, PATH, store};

const MPRIS: &str = "/org/mpris/MediaPlayer2";
const QUIET: Duration = Duration::from_secs(600);
/// Lists of songs the window has asked for lately, to play from.
const LISTS: usize = 30;
/// Cover sizes in physical pixels: rows, and everything bigger.
pub const SMALL: u32 = 160;
pub const LARGE: u32 = 900;

struct Srv {
    deck: Arc<Deck>,
    lists: Mutex<Vec<(String, Vec<Track>)>>,
    lyrics: Mutex<Option<(String, Value)>>,
    sources: Vec<Arc<dyn LyricsProvider>>,
    http: reqwest::Client,
    rt: tokio::runtime::Handle,
    /// Seconds since `born` of the last request.
    asked: AtomicU64,
    born: Instant,
}



fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn song(t: &Track) -> Value {
    json!({
        "id": t.provider_id().unwrap_or(""), "name": t.name, "artists": &*t.artists,
        "artistId": t.artist_refs.iter().find(|a| !a.channel).and_then(|a| a.id.as_ref()).map(|i| i.as_str().to_owned()),
        "album": &*t.album, "albumId": t.album_id.as_ref().map(|i| i.as_str().to_owned()),
        "cover": t.cover.as_deref().unwrap_or(""), "ms": t.duration.as_millis() as u64,
        "ok": t.playable && t.id.is_some(),
    })
}
fn songs(t: &[Track]) -> Value {
    t.iter().map(song).collect()
}
fn album(a: &Album) -> Value {
    json!({ "kind": "album", "id": a.id.as_str(), "name": a.name, "sub": a.artists, "year": a.year, "type": a.release_type.label(), "cover": a.cover_large.as_ref().or(a.cover.as_ref()) })
}
fn artist(a: &SavedArtist) -> Value {
    json!({ "kind": "artist", "id": a.id.as_str(), "name": a.name, "sub": "Artista", "cover": a.cover })
}
fn playlist(p: &Playlist) -> Value {
    json!({ "kind": "playlist", "id": p.id.as_str(), "name": p.name, "sub": p.owner, "count": p.track_count, "cover": p.cover })
}

impl Srv {
    fn keep(&self, key: &str, tracks: &[Track]) {
        let mut l = hold(&self.lists);
        l.retain(|(k, _)| k != key);
        l.push((key.to_owned(), tracks.to_vec()));
        if l.len() > LISTS {
            l.remove(0);
        }
    }

    /// The song `spot` ("index<TAB>id") of the list `key`: by its place, or by
    /// its id if the list changed since it was shown.
    fn pick(&self, key: &str, spot: &str) -> Result<(Vec<Track>, usize)> {
        let (n, id) = spot.split_once('\t').context("orden mal escrita")?;
        let list = match key {
            "queue" => {
                let i = self.deck.lock();
                i.order.past().chain(i.order.current()).chain(i.order.upcoming()).cloned().collect()
            }
            _ => hold(&self.lists).iter().find(|(k, _)| k == key).map(|(_, t)| t.clone()).context("Vuelve a abrir la lista")?,
        };
        let at = n
            .parse()
            .ok()
            .filter(|n: &usize| list.get(*n).is_some_and(|t| t.has_id(id)))
            .or_else(|| list.iter().position(|t| t.has_id(id)))
            .context("Esa canción ya no está en la lista")?;
        Ok((list, at))
    }

    fn state(&self) -> Value {
        let i = self.deck.lock();
        json!({
            "song": i.order.current().map(song),
            "mode": match i.mode { Mode::Idle => "idle", Mode::Loading => "loading", Mode::Playing => "playing", Mode::Paused => "paused" },
            "wants": i.wants,
            "at": i.position().as_millis() as u64, "ms": i.length.as_millis() as u64,
            "shuffle": i.order.shuffle(), "radio": i.radio,
            "repeat": match i.repeat { Repeat::Off => "off", Repeat::All => "all", Repeat::One => "one" },
            "next": i.order.has_next() || i.repeat == Repeat::All,
            "sleep": match i.sleep {
                None => json!(0),
                Some(Sleep::Song) => json!(-1),
                Some(Sleep::At(t)) => json!(t.saturating_duration_since(Instant::now()).as_secs().div_ceil(60)),
            },
        })
    }

    async fn get(self: Arc<Self>, what: String, arg: String) -> Result<Value> {
        let api = &self.deck.session.api;
        Ok(match what.as_str() {
            "state" => self.state(),
            "queue" => {
                let i = self.deck.lock();
                json!({
                    "past": i.order.past().map(song).collect::<Vec<_>>(), "now": i.order.current().map(song),
                    "next": i.order.upcoming().map(song).collect::<Vec<_>>(),
                    "similar": i.order.similar().count(),
                })
            }
            "history" => {
                let (played, searches) = {
                    let i = self.deck.lock();
                    (i.played.clone(), i.searches.clone())
                };
                self.keep("history", &played);
                json!({ "key": "history", "songs": songs(&played), "searches": searches })
            }
            "search" => {
                let f = api.search_all(&arg).await;
                if let (true, Err(e)) = (f.is_failed(), &f.tracks) {
                    anyhow::bail!("{e:#}");
                }
                let tracks = f.tracks.unwrap_or_default();
                let key = format!("search:{arg}");
                self.keep(&key, &tracks);
                {
                    let mut i = self.deck.lock();
                    let q = arg.trim().to_owned();
                    i.searches.retain(|s| !s.eq_ignore_ascii_case(&q));
                    i.searches.insert(0, q);
                    i.searches.truncate(12);
                }
                json!({
                    "key": key, "songs": songs(&tracks),
                    "albums": f.albums.unwrap_or_default().iter().map(album).collect::<Vec<_>>(),
                    "artists": f.artists.unwrap_or_default().iter().map(artist).collect::<Vec<_>>(),
                    "playlists": f.playlists.unwrap_or_default().iter().map(playlist).collect::<Vec<_>>(),
                })
            }
            "album" => {
                let d = api.album(&arg).await?;
                let key = format!("album:{arg}");
                self.keep(&key, &d.tracks);
                json!({ "key": key, "head": album(&d.album), "songs": songs(&d.tracks) })
            }
            "playlist" => {
                let d = api.playlist(&arg).await?;
                let tracks = match d.continuation {
                    Some(_) => api.playlist_tracks(&arg).await.unwrap_or(d.tracks),
                    None => d.tracks,
                };
                let key = format!("playlist:{arg}");
                self.keep(&key, &tracks);
                json!({ "key": key, "head": playlist(&d.playlist), "songs": songs(&tracks) })
            }
            "artist" => {
                let a = api.artist(&arg).await?;
                let key = format!("artist:{arg}");
                self.keep(&key, &a.top_tracks);
                json!({
                    "key": key, "songs": songs(&a.top_tracks),
                    "head": { "kind": "artist", "id": arg, "name": a.name, "sub": "Artista", "cover": a.cover_large, "bio": a.biography },
                    "albums": a.albums.iter().map(album).collect::<Vec<_>>(),
                })
            }
            "library" => {
                let (t, al, ar, pl) = (api.saved_tracks().await?, api.saved_albums().await?, api.saved_artists().await?, api.playlists().await?);
                self.keep("library", &t);
                json!({
                    "key": "library", "songs": songs(&t), "albums": al.iter().map(album).collect::<Vec<_>>(),
                    "artists": ar.iter().map(artist).collect::<Vec<_>>(), "playlists": pl.iter().map(playlist).collect::<Vec<_>>(),
                })
            }
            "cover" => {
                let (edge, url) = arg.split_once(' ').context("orden mal escrita")?;
                json!(self.cover(url, edge.parse()?).await?)
            }
            "lyrics" => self.words().await?,
            _ => anyhow::bail!("no existe: {what}"),
        })
    }

    async fn cover(&self, url: &str, edge: u32) -> Result<String> {
        let file = store::cover_file(url, edge);
        if !file.exists() {
            anyhow::ensure!(url.starts_with("https://"), "carátula sin https");
            let from = store::sized(url, edge);
            let body = self.http.get(from).timeout(Duration::from_secs(20)).send().await?.error_for_status()?.bytes().await?;
            anyhow::ensure!(body.len() < 8 << 20, "carátula demasiado grande");
            store::write(&file, &body)?;
        }
        Ok(file.to_string_lossy().into_owned())
    }

    /// The words of the current song, from whoever has them best: synced ones
    /// end the wait shortly after they come.
    async fn words(&self) -> Result<Value> {
        let Some(t) = self.deck.lock().order.current().cloned() else { return Ok(json!({ "id": "", "lines": [] })) };
        let id = t.provider_id().unwrap_or("").to_owned();
        if let Some((k, v)) = &*hold(&self.lyrics)
            && *k == id
        {
            return Ok(v.clone());
        }
        let length = self.deck.lock().length;
        let q = LyricsQuery {
            title: t.name.clone(),
            artist: t.artists.to_string(),
            album: (!t.album.is_empty()).then(|| t.album.to_string()),
            duration: if length.is_zero() { t.duration } else { length },
            track: Some(TrackKey { provider: "youtube", kind: "youtube", id: id.clone() }),
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let job = tokio::spawn(logic::lyrics::gather(self.sources.clone(), q.clone(), tx));
        let mut hits = Vec::new();
        let mut until = tokio::time::Instant::now() + Duration::from_secs(10);
        let mut answers = 0;
        while let Ok(Some((_, found))) = tokio::time::timeout_at(until, rx.recv()).await {
            answers += 1;
            if found.iter().any(|h| h.lyrics.synced()) {
                until = until.min(tokio::time::Instant::now() + Duration::from_millis(900));
            }
            hits.extend(found);
        }
        job.abort();
        let best = lyrics::rank(&q, hits).into_iter().next();
        let v = match &best {
            None => json!({ "id": id, "source": "", "synced": false, "lines": [] }),
            Some(h) => {
                let lines: Vec<Value> = match &h.lyrics {
                    music::Lyrics::Synced { lines } => {
                        lines.iter().map(|l| json!({ "t": l.start.as_millis() as u64, "text": l.text })).collect()
                    }
                    music::Lyrics::Plain { text, .. } => text.lines().map(|l| json!({ "t": 0, "text": l })).collect(),
                };
                json!({ "id": id, "source": h.source, "synced": h.lyrics.synced(), "lines": lines })
            }
        };
        // nobody answered: the network, not the song
        if best.is_some() || answers > 0 {
            *hold(&self.lyrics) = Some((id, v.clone()));
        }
        Ok(v)
    }

    /// True if it changed the library.
    async fn order(self: Arc<Self>, what: String, a: String, b: String) -> Result<bool> {
        let d = &self.deck;
        let api = &d.session.api;
        match what.as_str() {
            "start" => {
                let (list, at) = self.pick(&a, &b)?;
                d.start(list, at, &a)?;
            }
            // the whole list, from a song at random if shuffled
            "startall" => {
                let list = hold(&self.lists).iter().find(|(k, _)| *k == a).map(|(_, t)| t.clone()).context("Vuelve a abrir la lista")?;
                let good: Vec<usize> = (0..list.len()).filter(|n| list[*n].playable && list[*n].id.is_some()).collect();
                anyhow::ensure!(!good.is_empty(), "Aquí no hay nada que reproducir");
                let mixed = b == "shuffle";
                d.shuffle(mixed);
                let nth = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.subsec_nanos() as usize) % good.len();
                d.start(list, good[if mixed { nth } else { 0 }], &a)?;
            }
            // one song and similar ones after it
            "mix" => {
                let (list, at) = self.pick(&a, &b)?;
                d.radio(true);
                d.start(vec![list[at].clone()], 0, "mix")?;
            }
            "next-up" | "enqueue" => {
                let (list, at) = self.pick(&a, &b)?;
                d.add(list[at].clone(), what == "next-up");
            }
            "play" => d.play(),
            "pause" => d.pause(),
            "toggle" => d.toggle(),
            "next" => d.next(),
            "previous" => d.previous(),
            "seek" => d.seek(Duration::from_millis(a.parse()?)),
            "jump" => d.jump(a.parse()?),
            "remove" => d.remove(a.parse()?),
            "move" => d.shift(a.parse()?, b.parse()?),
            "clear" => d.clear(),
            "shuffle" => d.shuffle(a == "1"),
            "radio" => d.radio(a == "1"),
            "repeat" => d.repeat(match a.as_str() { "all" => Repeat::All, "one" => Repeat::One, _ => Repeat::Off }),
            "sleep" => d.sleep(a.parse()?),
            "forget" => d.lock().searches.retain(|s| *s != a),
            "save" | "unsave" => {
                let on = what == "save";
                match a.as_str() {
                    "song" => api.set_track_saved(&b, on).await?,
                    "album" => api.set_album_saved(&b, on).await?,
                    "artist" => api.set_artist_saved(&b, on).await?,
                    "playlist" if on => api.add_playlist_to_library(&b).await?,
                    "playlist" => api.remove_playlist_from_library(&b).await?,
                    _ => anyhow::bail!("no existe: {a}"),
                }
                return Ok(true);
            }
            // the island's heart: the song that plays
            "heart" => {
                let id = d.lock().order.current().and_then(|t| t.provider_id().map(str::to_owned)).context("No suena nada")?;
                let on = !api.saved_tracks().await?.iter().any(|t| t.has_id(&id));
                api.set_track_saved(&id, on).await?;
                return Ok(true);
            }
            // the island asks for the words when it opens
            "lyrics" => {
                self.words().await?;
                self.tell().await;
            }
            _ => anyhow::bail!("no existe: {what}"),
        }
        Ok(false)
    }

    /// What the shell shows and MPRIS cannot say:
    /// $XDG_STATE_HOME/lemon-now.json (saved or not, the words, what follows).
    async fn tell(&self) {
        let (now, next, id) = {
            let i = self.deck.lock();
            let t = i.order.current();
            (t.map(song), i.order.upcoming().next().map(song), t.and_then(|t| t.provider_id().map(str::to_owned)).unwrap_or_default())
        };
        let saved = self.deck.session.api.saved_tracks().await.is_ok_and(|l| l.iter().any(|t| t.has_id(&id)));
        let words = hold(&self.lyrics).as_ref().filter(|(k, _)| *k == id && !id.is_empty()).map(|(_, v)| v.clone());
        let art = now.as_ref().and_then(|s| s["cover"].as_str()).map(|c| store::cover_file(c, LARGE)).filter(|f| f.exists());
        let v = json!({ "song": now, "next": next, "saved": saved, "lyrics": words, "art": art });
        let _ = store::write(&store::now_file(), v.to_string().as_bytes());
    }

    fn touch(&self) {
        self.asked.store(self.born.elapsed().as_secs(), Ordering::Relaxed);
    }
}

/// What went wrong, for a person.
fn plain(e: &anyhow::Error) -> String {
    let t = format!("{e:#}");
    log::warn!("{t}");
    if music::trouble::offline(&t) { "Sin conexión".into() } else { t.chars().take(160).collect() }
}

struct Face(Arc<Srv>);

#[zbus::interface(name = "org.nx769j.Lemon1")]
impl Face {
    /// JSON; {"error": TEXT} if it could not.
    async fn get(&self, what: String, arg: String) -> String {
        self.0.touch();
        // reqwest needs tokio's runtime, and this runs on zbus's
        let r = self.0.rt.spawn(self.0.clone().get(what, arg)).await;
        match r {
            Ok(Ok(v)) => v.to_string(),
            Ok(Err(e)) => json!({ "error": plain(&e) }).to_string(),
            Err(e) => json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[zbus(name = "Do")]
    async fn order(&self, what: String, a: String, b: String, #[zbus(signal_emitter)] out: zbus::object_server::SignalEmitter<'_>) {
        self.0.touch();
        match self.0.rt.spawn(self.0.clone().order(what, a, b)).await {
            Ok(Ok(true)) => {
                let _ = Self::changed(&out, "library").await;
                let s = self.0.clone();
                let _ = self.0.rt.spawn(async move { s.tell().await }).await;
            }
            Ok(Ok(false)) => {}
            Ok(Err(e)) => {
                let _ = Self::failed(&out, &plain(&e)).await;
            }
            Err(e) => log::error!("{e}"),
        }
    }

    /// "state", "queue", "seek" or "library": read it again.
    #[zbus(signal)]
    async fn changed(out: &zbus::object_server::SignalEmitter<'_>, what: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn failed(out: &zbus::object_server::SignalEmitter<'_>, text: &str) -> zbus::Result<()>;
}

// ── MPRIS: the island, the lock screen, headphone buttons ──
struct Root;

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {
        if let Ok(me) = std::env::current_exe()
            && let Ok(mut c) = std::process::Command::new(me).spawn()
        {
            std::thread::spawn(move || c.wait());
        }
    }
    fn quit(&self) {}
    #[zbus(property)]
    fn can_quit(&self) -> bool { false }
    #[zbus(property)]
    fn can_raise(&self) -> bool { true }
    #[zbus(property)]
    fn has_track_list(&self) -> bool { false }
    #[zbus(property)]
    fn identity(&self) -> &str { "Lemon" }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str { "lemon" }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> { vec![] }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> { vec![] }
}

struct Keys(Arc<Srv>);

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Keys {
    fn next(&self) { self.0.deck.next() }
    fn previous(&self) { self.0.deck.previous() }
    fn pause(&self) { self.0.deck.pause() }
    fn play_pause(&self) { self.0.deck.toggle() }
    fn stop(&self) { self.0.deck.pause() }
    fn play(&self) { self.0.deck.play() }
    fn seek(&self, by: i64) {
        let at = self.0.deck.lock().position().as_micros() as i64;
        self.0.deck.seek(Duration::from_micros((at + by).max(0) as u64));
    }
    fn set_position(&self, _track: ObjectPath<'_>, at: i64) {
        self.0.deck.seek(Duration::from_micros(at.max(0) as u64));
    }
    #[zbus(property)]
    fn playback_status(&self) -> &str {
        let i = self.0.deck.lock();
        match (i.order.current().is_some(), i.wants && i.mode != Mode::Idle) {
            (false, _) => "Stopped",
            (_, true) => "Playing",
            _ => "Paused",
        }
    }
    #[zbus(property)]
    fn loop_status(&self) -> &str {
        match self.0.deck.lock().repeat { Repeat::Off => "None", Repeat::All => "Playlist", Repeat::One => "Track" }
    }
    #[zbus(property)]
    fn set_loop_status(&self, v: String) {
        self.0.deck.repeat(match v.as_str() { "Playlist" => Repeat::All, "Track" => Repeat::One, _ => Repeat::Off });
    }
    #[zbus(property)]
    fn shuffle(&self) -> bool { self.0.deck.lock().order.shuffle() }
    #[zbus(property)]
    fn set_shuffle(&self, on: bool) { self.0.deck.shuffle(on) }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let i = self.0.deck.lock();
        let mut m = HashMap::new();
        let Some(t) = i.order.current() else { return m };
        let mut put = |k: &str, v: Z<'_>| {
            if let Ok(v) = v.try_to_owned() {
                m.insert(k.to_owned(), v);
            }
        };
        // the id has characters a path cannot carry
        let hex: String = t.provider_id().unwrap_or("").bytes().map(|b| format!("{b:02x}")).collect();
        if let Ok(p) = ObjectPath::try_from(format!("/org/nx769j/Lemon/t{hex}")) {
            put("mpris:trackid", Z::from(p));
        }
        put("mpris:length", Z::from(i.length.as_micros() as i64));
        put("xesam:title", Z::from(Str::from(t.name.as_str())));
        put("xesam:artist", Z::from(vec![t.artists.to_string()]));
        put("xesam:album", Z::from(Str::from(&*t.album)));
        if let Some(c) = t.cover.as_deref() {
            let f = store::cover_file(c, LARGE);
            put("mpris:artUrl", Z::from(if f.exists() { format!("file://{}", f.display()) } else { c.to_owned() }));
        }
        m
    }
    #[zbus(property)]
    fn volume(&self) -> f64 { 1.0 }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 { self.0.deck.lock().position().as_micros() as i64 }
    #[zbus(property)]
    fn rate(&self) -> f64 { 1.0 }
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 { 1.0 }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 { 1.0 }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        let i = self.0.deck.lock();
        i.order.has_next() || i.repeat == Repeat::All
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool { self.0.deck.lock().order.current().is_some() }
    #[zbus(property)]
    fn can_play(&self) -> bool { self.0.deck.lock().order.current().is_some() }
    #[zbus(property)]
    fn can_pause(&self) -> bool { true }
    #[zbus(property)]
    fn can_seek(&self) -> bool { true }
    #[zbus(property)]
    fn can_control(&self) -> bool { true }
    #[zbus(signal)]
    async fn seeked(out: &zbus::object_server::SignalEmitter<'_>, position: i64) -> zbus::Result<()>;
}

/// Keeps the phone from suspending (hypridle, nx769j-autosleep) while it is
/// held; the screen still goes off.
fn stay_awake() -> Option<OwnedFd> {
    let c = Connection::system().ok()?;
    let m = c.call_method(Some("org.freedesktop.login1"), "/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"),
        "Inhibit", &("sleep", "Lemon", "Suena música", "block"));
    match m.and_then(|m| m.body().deserialize::<OwnedFd>()) {
        Ok(fd) => Some(fd),
        Err(e) => {
            log::warn!("cannot hold the sleep: {e}");
            None
        }
    }
}

/// A call rings or goes on (written by the shell and by apps/telefono).
fn in_call() -> bool {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else { return false };
    ["nx769j-call-ringing", "nx769j-call-active"]
        .iter()
        .any(|f| std::fs::read_to_string(std::path::Path::new(&dir).join(f)).is_ok_and(|t| !t.trim().is_empty()))
}

pub fn run() -> Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
    let (tx, mut notes) = tokio::sync::mpsc::unbounded_channel();
    let provider = youtube::YouTubeProvider::new();
    let deck = rt.block_on(async {
        let session = match provider.restore().await {
            Ok(Some(s)) => s,
            other => {
                if let Err(e) = other {
                    log::warn!("the stored session: {e:#}");
                }
                // an account's session that fails must not be written over
                anyhow::ensure!(!provider.stored() || provider.stored_guest(), "la sesión guardada no se puede abrir");
                provider.sign_in(SignIn::Anonymous, Arc::new(|_| {}), tokio::sync::mpsc::unbounded_channel().1).await?
            }
        };
        anyhow::Ok(Deck::new(session, store::load(), tx))
    })?;
    let http = music::tls::client();
    let srv = Arc::new(Srv {
        deck: deck.clone(),
        lists: Mutex::default(),
        lyrics: Mutex::default(),
        sources: vec![
            Arc::new(youtube::YouTubeLyrics::new()),
            Arc::new(lyric_sources::lrcred::LrcRed::new(http.clone())),
            Arc::new(lyric_sources::lrclib::LrcLib::new(http.clone())),
            Arc::new(lyric_sources::kugou::Kugou::new(http.clone())),
            Arc::new(lyric_sources::netease::NetEase::new(http.clone())),
        ],
        http,
        rt: rt.handle().clone(),
        asked: AtomicU64::new(0),
        born: Instant::now(),
    });
    let conn = Builder::session()?
        .serve_at(PATH, Face(srv.clone()))?
        .serve_at(MPRIS, Root)?
        .serve_at(MPRIS, Keys(srv.clone()))?
        .name(BUS)?
        .name("org.mpris.MediaPlayer2.lemon")?
        .build()?;
    log::info!("ready");
    rt.spawn_blocking(store::trim_covers);

    // the clock: calls, saving, leaving
    let (s, d) = (srv.clone(), deck.clone());
    let clock = std::thread::spawn(move || {
        let mut held = false; // paused by a call
        let mut kept = Instant::now();
        loop {
            let (runs, quiet) = {
                let i = d.lock();
                (i.wants && i.mode != Mode::Idle, i.quiet_since.elapsed())
            };
            if runs || held {
                let call = in_call();
                if call && runs {
                    held = true;
                    d.pause();
                } else if !call && held {
                    held = false;
                    d.play();
                }
                if kept.elapsed() > Duration::from_secs(60) {
                    kept = Instant::now();
                    d.save();
                }
            } else if quiet > QUIET && s.born.elapsed().as_secs().saturating_sub(s.asked.load(Ordering::Relaxed)) > QUIET.as_secs() {
                d.save();
                log::info!("quiet: leaving");
                std::process::exit(0);
            }
            // woken at once when something starts to play
            std::thread::park_timeout(Duration::from_secs(if runs || held { 1 } else { 20 }));
        }
    });

    let quit = srv.deck.clone();
    rt.spawn(async move {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            term.recv().await;
            quit.save();
            std::process::exit(0);
        }
    });

    // tells everyone what changed
    let keys = conn.object_server().interface::<_, Keys>(MPRIS)?;
    let mut awake: Option<OwnedFd> = None;
    let mut shown = String::new();
    while let Some(first) = notes.blocking_recv() {
        // a change of song says several things at once
        std::thread::sleep(Duration::from_millis(25));
        let mut all = vec![first];
        while let Ok(n) = notes.try_recv() {
            all.push(n);
        }
        let emit = |member: &str, text: &str| {
            let _ = conn.emit_signal(None::<&str>, PATH, IFACE, member, &(text,));
        };
        let (mut state, mut queue, mut seek) = (false, false, false);
        for n in all {
            match n {
                Note::State => state = true,
                Note::Queue => queue = true,
                Note::Seeked => seek = true,
                Note::Failed(t) => emit("Failed", &t),
            }
        }
        if state || queue {
            let runs = {
                let i = deck.lock();
                i.wants && i.mode != Mode::Idle
            };
            match runs {
                true if awake.is_none() => awake = stay_awake(),
                false => awake = None,
                _ => {}
            }
            let cover = deck.lock().order.current().and_then(|t| t.cover.as_deref().map(str::to_owned));
            // the island takes the picture from the disk
            if let Some(url) = cover.filter(|u| *u != shown) {
                shown = url.clone();
                let s = srv.clone();
                rt.spawn(async move {
                    if s.cover(&url, LARGE).await.is_ok() {
                        s.deck.note(Note::State);
                    }
                });
            }
            zbus::block_on(async {
                let k = keys.get();
                let out = keys.signal_emitter();
                let _ = k.playback_status_changed(out).await;
                let _ = k.metadata_changed(out).await;
                let _ = k.can_go_next_changed(out).await;
                let _ = k.can_go_previous_changed(out).await;
                let _ = k.can_play_changed(out).await;
                let _ = k.loop_status_changed(out).await;
                let _ = k.shuffle_changed(out).await;
            });
            let s = srv.clone();
            rt.spawn(async move { s.tell().await });
            deck.save();
        }
        if state {
            clock.thread().unpark();
            emit("Changed", "state")
        }
        if queue { emit("Changed", "queue") }
        if seek {
            let at = deck.lock().position().as_micros() as i64;
            let _ = zbus::block_on(Keys::seeked(keys.signal_emitter(), at));
            emit("Changed", "seek");
        }
    }
    Ok(())
}
