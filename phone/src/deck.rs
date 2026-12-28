//! The deck: the queue, the engine that sounds, and what both say. It holds no
//! interface; `daemon.rs` serves it over D-Bus.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use logic::queue::{Order, QueuePlacement, QueuePosition};
use music::connect::Repeat;
use music::features::Radio;
use music::{PlaybackConfig, PlaybackEvent as Ev, Player, ProviderSession, Track, TrackId, Tuning};
use sound::audio::Meter;
use sound::equalizer::{Curve, EqualizerWriter};
use sound::spectrum::Analyzer;
use tokio::sync::mpsc::UnboundedSender;

use crate::store::{self, Saved};

const PLAYED: usize = 100;
/// Songs that fail one after another before it gives up.
const FAILURES: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Nothing loaded in the engine: a queue from the last run, or its end.
    Idle,
    Loading,
    Playing,
    Paused,
}

#[derive(Clone, Debug)]
pub enum Note {
    /// What plays, or how, changed.
    State,
    Queue,
    /// The position jumped.
    Seeked,
    Failed(String),
}

pub struct Inner {
    pub order: Order<String>,
    pub mode: Mode,
    /// What the listener wants; it differs from `mode` while a song loads.
    pub wants: bool,
    at: Duration,
    /// When `at` was true, while it sounds.
    since: Option<Instant>,
    pub length: Duration,
    pub repeat: Repeat,
    pub radio: bool,
    pub played: Vec<Track>,
    pub searches: Vec<String>,
    engine: Option<Box<dyn Player>>,
    /// Which engine the events belong to.
    born: u64,
    /// The song lined up behind the current one.
    lined: Option<TrackId>,
    /// The whole current song is here: the next may be fetched.
    whole: bool,
    failures: u32,
    /// The song the radio grows from and where it goes on.
    seed: Option<(String, Option<String>)>,
    asking: bool,
    /// Stop at this moment, or at the end of the song.
    pub sleep: Option<Sleep>,
    sleeps: u64,
    pub quiet_since: Instant,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sleep {
    At(Instant),
    Song,
}

impl Inner {
    pub fn position(&self) -> Duration {
        let at = self.at + self.since.map_or(Duration::ZERO, |s| s.elapsed());
        if self.length.is_zero() { at } else { at.min(self.length) }
    }

    fn clock(&mut self, at: Duration, runs: bool) {
        self.at = at;
        self.since = runs.then(Instant::now);
    }

    fn is_current(&self, id: &Option<TrackId>) -> bool {
        id.is_none() || self.order.current().is_some_and(|t| t.id == *id)
    }

    /// The song that follows by itself.
    fn next_up(&self) -> Option<TrackId> {
        match self.repeat {
            Repeat::One => None,
            _ => self.order.upcoming().next()?.id.clone(),
        }
    }
}

pub struct Deck {
    pub session: ProviderSession,
    inner: Mutex<Inner>,
    notes: UnboundedSender<Note>,
    rt: tokio::runtime::Handle,
    equalizer: EqualizerWriter,
    gain: f32,
}

impl Deck {
    pub fn new(session: ProviderSession, saved: Saved, notes: UnboundedSender<Note>) -> Arc<Self> {
        let mut order = Order::new(saved.shuffle);
        let mut at = Duration::ZERO;
        let mut length = Duration::ZERO;
        if let Some(t) = saved.queue.and_then(|q| order.revive(q)) {
            at = Duration::try_from_secs_f32(saved.position).unwrap_or_default();
            length = t.duration;
        }
        Arc::new(Self {
            session,
            notes,
            rt: tokio::runtime::Handle::current(),
            equalizer: EqualizerWriter::new(false, Curve::bands(&[])),
            // tests play in silence
            gain: std::env::var("LEMON_GAIN").ok().and_then(|g| g.parse().ok()).unwrap_or(1.0),
            inner: Mutex::new(Inner {
                order,
                mode: Mode::Idle,
                wants: false,
                at,
                since: None,
                length,
                repeat: saved.repeat,
                radio: saved.radio.0,
                played: saved.played,
                searches: saved.searches,
                engine: None,
                born: 0,
                lined: None,
                whole: false,
                failures: 0,
                seed: None,
                asking: false,
                sleep: None,
                sleeps: 0,
                quiet_since: Instant::now(),
            }),
        })
    }

    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn note(&self, n: Note) {
        let _ = self.notes.send(n);
    }

    pub fn save(&self) {
        let i = self.lock();
        let s = Saved {
            queue: i.order.record("youtube"),
            position: i.position().as_secs_f32(),
            shuffle: i.order.shuffle(),
            repeat: i.repeat,
            radio: store::Radio(i.radio),
            played: i.played.clone(),
            searches: i.searches.clone(),
        };
        drop(i);
        store::save(&s);
    }

    // ── the engine ──
    fn engine<'a>(self: &Arc<Self>, i: &'a mut Inner) -> &'a dyn Player {
        if i.engine.is_none() {
            i.born += 1;
            let born = i.born;
            let (player, mut events) = self.session.playback.start(PlaybackConfig {
                tuning: Tuning { normalisation: true, gapless: true, ..Tuning::default() },
                position_interval: Duration::from_secs(1),
                gain: self.gain,
                equalizer: self.equalizer.reader(),
                meter: Meter::default(),
                analyzer: Analyzer::default(),
                vault: None,
            });
            i.engine = Some(player);
            let me = Arc::downgrade(self);
            self.rt.spawn(async move {
                while let Some(ev) = events.next().await {
                    let Some(deck) = me.upgrade() else { return };
                    if !deck.heard(born, ev) {
                        return;
                    }
                }
            });
        }
        i.engine.as_deref().expect("just made")
    }

    /// Puts the current song in the engine.
    fn load(self: &Arc<Self>, i: &mut Inner, at: Duration, segue: bool) {
        let Some(track) = i.order.current().cloned() else { return };
        let Some(id) = track.id.clone() else { return };
        i.length = track.duration;
        i.clock(at, false);
        i.mode = Mode::Loading;
        i.wants = true;
        i.lined = None;
        i.whole = false;
        if let Err(e) = self.engine(i).load(&id, at, segue) {
            log::error!("load: {e:#}");
            i.engine = None;
            i.mode = Mode::Idle;
            i.wants = false;
            self.note(Note::Failed("El sonido no responde".into()));
        }
        self.note(Note::State);
        self.note(Note::Queue);
        self.grow(i);
    }

    /// Fetches ahead what comes next, once this song is whole.
    fn line_up(self: &Arc<Self>, i: &mut Inner) {
        let next = i.next_up();
        if next == i.lined || !i.whole || i.engine.is_none() {
            return;
        }
        if let Some(e) = i.engine.as_deref() {
            if i.lined.is_some() {
                e.unline();
            }
            if let Some(id) = &next {
                let _ = e.preload(id, true);
            }
        }
        i.lined = next;
    }

    /// The queue changed by hand.
    fn edited(self: &Arc<Self>, i: &mut Inner) {
        self.line_up(i);
        self.grow(i);
        self.note(Note::Queue);
    }

    /// With one song left or none, asks for similar ones.
    fn grow(self: &Arc<Self>, i: &mut Inner) {
        if !i.radio || i.asking || i.repeat != Repeat::Off || i.order.ahead() > 1 {
            return;
        }
        let Some(radio) = self.session.features.get::<dyn Radio>() else { return };
        let Some(now) = i.order.current().and_then(|t| t.provider_id().map(str::to_owned)) else { return };
        let (seed, from) = match i.seed.clone() {
            Some((s, Some(from))) => (s, Some(from)),
            _ => (now, None),
        };
        i.asking = true;
        let me = self.clone();
        self.rt.spawn(async move {
            let r = radio.track_radio(&seed, from.as_deref()).await;
            let mut i = me.lock();
            i.asking = false;
            match r {
                Ok((tracks, more)) => {
                    let known = i.order.ids();
                    let fresh: Vec<Track> =
                        tracks.into_iter().filter(|t| t.playable && t.id.as_ref().is_some_and(|id| !known.contains(id))).collect();
                    i.seed = Some((seed.clone(), more));
                    if i.radio && !fresh.is_empty() {
                        i.order.extend_similar(fresh, format!("radio:{seed}"));
                        me.line_up(&mut i);
                        me.note(Note::Queue);
                    }
                }
                Err(e) => log::warn!("radio: {e:#}"),
            }
        });
    }

    /// False once these events belong to an engine that is gone.
    fn heard(self: &Arc<Self>, born: u64, ev: Ev) -> bool {
        let mut i = self.lock();
        if i.born != born || i.engine.is_none() {
            return false;
        }
        // from the song before: the queue already moved on
        if ev.id().is_some() && !matches!(ev, Ev::Signal { .. }) && !i.is_current(&ev.id().cloned()) {
            return true;
        }
        match ev {
            Ev::Loading { .. } => {
                i.mode = Mode::Loading;
                self.note(Note::State);
            }
            Ev::Playing { at, .. } => {
                let first = i.mode != Mode::Paused;
                i.mode = Mode::Playing;
                i.failures = 0;
                i.clock(at, true);
                if first && let Some(t) = i.order.current().cloned() {
                    i.played.retain(|p| p.id != t.id);
                    i.played.insert(0, t);
                    i.played.truncate(PLAYED);
                }
                self.note(Note::State);
            }
            Ev::Paused { at, .. } => {
                i.mode = Mode::Paused;
                i.clock(at, false);
                i.quiet_since = Instant::now();
                self.note(Note::State);
            }
            Ev::Seeked { at, .. } => {
                let runs = i.mode == Mode::Playing;
                i.clock(at, runs);
                self.note(Note::Seeked);
            }
            Ev::Position { at, .. } => {
                // it runs a little ahead of what is heard: only a real drift counts
                if i.mode == Mode::Playing && i.position().abs_diff(at) > Duration::from_secs(3) {
                    i.clock(at, true);
                    self.note(Note::Seeked);
                }
            }
            Ev::Length { duration, .. } => {
                i.length = duration;
                self.note(Note::State);
            }
            Ev::Downloaded { .. } => {
                i.whole = true;
                self.line_up(&mut i);
            }
            Ev::Ended { .. } => self.ended(&mut i),
            Ev::Unavailable { timed_out, .. } => {
                let name = i.order.current().map(|t| t.name.clone()).unwrap_or_default();
                i.failures += 1;
                let last = i.failures >= FAILURES || !i.wants || i.repeat == Repeat::One;
                self.note(Note::Failed(match timed_out {
                    true => "La conexión no responde".to_string(),
                    false => format!("No se puede reproducir «{name}»"),
                }));
                if last || i.order.advance().is_none() {
                    self.halt(&mut i);
                } else {
                    self.load(&mut i, Duration::ZERO, false);
                }
            }
            Ev::Throttled { .. } => {
                let id = i.order.current().and_then(|t| t.id.clone());
                let at = i.position();
                i.failures += 1;
                if i.failures >= FAILURES {
                    self.note(Note::Failed("YouTube pide esperar un poco".into()));
                    self.halt(&mut i);
                } else {
                    let (me, wait) = (self.clone(), Duration::from_secs(5 * u64::from(i.failures)));
                    self.rt.spawn(async move {
                        tokio::time::sleep(wait).await;
                        let mut i = me.lock();
                        if i.born == born && i.wants && i.is_current(&id) && i.mode != Mode::Playing {
                            me.load(&mut i, at, false);
                        }
                    });
                }
            }
            // headphones came or went
            Ev::OutputChanged { heard } => {
                let runs = i.wants;
                let at = match heard {
                    Some((id, at)) if i.is_current(&Some(id.clone())) => at,
                    _ => i.position(),
                };
                i.engine = None;
                i.mode = Mode::Idle;
                i.clock(at, false);
                if runs {
                    self.load(&mut i, at, false);
                } else {
                    self.note(Note::State);
                }
                return false;
            }
            Ev::Blocked => {
                self.note(Note::Failed("YouTube rechaza esta red".into()));
                self.halt(&mut i);
            }
            Ev::Refused | Ev::Gated | Ev::Unsubscribed { .. } => {
                self.note(Note::Failed("YouTube no deja reproducir esta canción".into()));
                self.halt(&mut i);
            }
            _ => {}
        }
        true
    }

    fn halt(&self, i: &mut Inner) {
        if let Some(e) = i.engine.as_deref() {
            e.stop();
        }
        i.mode = Mode::Idle;
        i.wants = false;
        i.failures = 0;
        i.quiet_since = Instant::now();
        i.clock(Duration::ZERO, false);
        self.note(Note::State);
    }

    fn ended(self: &Arc<Self>, i: &mut Inner) {
        if i.sleep == Some(Sleep::Song) {
            i.sleep = None;
            i.order.advance();
            i.length = i.order.current().map_or(Duration::ZERO, |t| t.duration);
            self.note(Note::Queue);
            return self.halt(i);
        }
        let more = match i.repeat {
            Repeat::One => true,
            Repeat::All if !i.order.has_next() => i.order.rewind().is_some(),
            _ => i.order.advance().is_some(),
        };
        match more {
            true => self.load(i, Duration::ZERO, true),
            // the last song stays, from its start
            false => self.halt(i),
        }
    }

    // ── orders ──
    pub fn start(self: &Arc<Self>, tracks: Vec<Track>, index: usize, origin: &str) -> Result<()> {
        let mut i = self.lock();
        i.seed = None;
        i.failures = 0;
        i.order.start(tracks, index, Some(origin.to_owned())).context("Esa canción no se puede reproducir")?;
        self.load(&mut i, Duration::ZERO, false);
        Ok(())
    }

    pub fn play(self: &Arc<Self>) {
        let mut i = self.lock();
        i.wants = true;
        match i.mode {
            Mode::Paused if i.engine.is_some() => i.engine.as_deref().expect("some").play(),
            Mode::Idle => {
                let at = i.position();
                self.load(&mut i, at, false);
            }
            Mode::Loading => {
                if let Some(e) = i.engine.as_deref() {
                    e.play();
                }
            }
            _ => {}
        }
    }

    pub fn pause(&self) {
        let mut i = self.lock();
        i.wants = false;
        i.quiet_since = Instant::now();
        if let Some(e) = i.engine.as_deref() {
            e.pause();
        }
        self.note(Note::State);
    }

    pub fn toggle(self: &Arc<Self>) {
        let on = {
            let i = self.lock();
            i.wants && i.mode != Mode::Idle
        };
        if on { self.pause() } else { self.play() }
    }

    pub fn next(self: &Arc<Self>) {
        let mut i = self.lock();
        i.failures = 0;
        let some = i.order.advance().is_some() || (i.repeat == Repeat::All && i.order.rewind().is_some());
        if some {
            self.load(&mut i, Duration::ZERO, false);
        }
    }

    pub fn previous(self: &Arc<Self>) {
        let mut i = self.lock();
        if i.position() > Duration::from_secs(4) || i.order.previous().is_none() {
            drop(i);
            return self.seek(Duration::ZERO);
        }
        i.failures = 0;
        self.load(&mut i, Duration::ZERO, false);
    }

    pub fn seek(self: &Arc<Self>, to: Duration) {
        let mut i = self.lock();
        let to = if i.length.is_zero() { to } else { to.min(i.length) };
        let runs = i.mode == Mode::Playing;
        i.clock(to, runs);
        if i.mode != Mode::Idle && let Some(e) = i.engine.as_deref() {
            e.seek(to);
        }
        self.note(Note::Seeked);
    }

    /// Plays the song at `n` of the queue: -1 the one before, 0 the current, 1 the next.
    pub fn jump(self: &Arc<Self>, n: i64) {
        let mut i = self.lock();
        let Some(p) = place(&i.order, n) else { return };
        if p == QueuePosition::Current {
            drop(i);
            return self.play();
        }
        if i.order.select(p).is_some() {
            i.failures = 0;
            self.load(&mut i, Duration::ZERO, false);
        }
    }

    pub fn remove(self: &Arc<Self>, n: i64) {
        let mut i = self.lock();
        if let Some(p @ QueuePosition::Upcoming(_)) = place(&i.order, n) {
            i.order.remove(p);
            self.edited(&mut i);
        }
    }

    /// Moves the upcoming song `from` to where `to` is, both from 1.
    pub fn shift(self: &Arc<Self>, from: usize, to: usize) {
        let mut i = self.lock();
        let len = i.order.upcoming().len();
        if from == to || from == 0 || to == 0 || from > len || to > len {
            return;
        }
        // a gap is counted with the song still in its place
        i.order.move_upcoming_to_gap(from - 1, if to > from { to } else { to - 1 });
        self.edited(&mut i);
    }

    pub fn add(self: &Arc<Self>, track: Track, next: bool) {
        let mut i = self.lock();
        if i.order.current().is_none() {
            drop(i);
            let _ = self.start(vec![track], 0, "cola");
            return;
        }
        i.order.insert([track], Some("cola".into()), if next { QueuePlacement::Next } else { QueuePlacement::End });
        self.edited(&mut i);
    }

    pub fn clear(self: &Arc<Self>) {
        let mut i = self.lock();
        i.order.clear_upcoming();
        self.edited(&mut i);
    }

    pub fn shuffle(self: &Arc<Self>, on: bool) {
        let mut i = self.lock();
        i.order.set_shuffle(on);
        self.edited(&mut i);
        self.note(Note::State);
    }

    pub fn repeat(self: &Arc<Self>, r: Repeat) {
        let mut i = self.lock();
        i.repeat = r;
        self.edited(&mut i);
        self.note(Note::State);
    }

    pub fn radio(self: &Arc<Self>, on: bool) {
        let mut i = self.lock();
        i.radio = on;
        if !on {
            i.order.clear_similar();
            i.seed = None;
        }
        self.edited(&mut i);
        self.note(Note::State);
    }

    /// Pauses after `minutes`, at the end of the song with -1, never with 0.
    pub fn sleep(self: &Arc<Self>, minutes: i64) {
        let mut i = self.lock();
        i.sleeps += 1;
        let mine = i.sleeps;
        i.sleep = match minutes {
            0 => None,
            m if m < 0 => Some(Sleep::Song),
            m => {
                let wait = Duration::from_secs(60 * m.unsigned_abs().min(24 * 60));
                let me = self.clone();
                self.rt.spawn(async move {
                    tokio::time::sleep(wait).await;
                    {
                        let mut i = me.lock();
                        if i.sleeps != mine {
                            return;
                        }
                        i.sleep = None;
                    }
                    me.pause();
                });
                Some(Sleep::At(Instant::now() + wait))
            }
        };
        self.note(Note::State);
    }
}

fn place(o: &Order<String>, n: i64) -> Option<QueuePosition> {
    match n {
        0 => o.current().map(|_| QueuePosition::Current),
        1.. => (n as usize <= o.upcoming().len()).then(|| QueuePosition::Upcoming(n as usize - 1)),
        _ => o.past().len().checked_sub(n.unsigned_abs() as usize).map(QueuePosition::Past),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order() -> Order<String> {
        let mut o = Order::new(false);
        let t = |n: &str| Track { id: Some(n.into()), name: n.into(), playable: true, ..Track::default() };
        o.start(["a", "b", "c", "d", "e"].map(t).to_vec(), 2, None).unwrap();
        o
    }

    #[test]
    fn places_count_from_the_current_song() {
        let o = order();
        assert_eq!(place(&o, 0), Some(QueuePosition::Current));
        assert_eq!(place(&o, 2), Some(QueuePosition::Upcoming(1)));
        assert_eq!(place(&o, 3), None);
        assert_eq!(place(&o, -1), Some(QueuePosition::Past(1)));
        assert_eq!(place(&o, -2), Some(QueuePosition::Past(0)));
        assert_eq!(place(&o, -3), None);
    }

    #[test]
    fn a_song_moves_to_the_place_of_another() {
        let names = |o: &Order<String>| o.upcoming().map(|t| t.name.clone()).collect::<String>();
        let mut o = order();
        o.insert(["x", "y"].map(|n| Track { id: Some(n.into()), name: n.into(), playable: true, ..Track::default() }), None, QueuePlacement::Last);
        assert_eq!(names(&o), "dexy");
        o.move_upcoming_to_gap(0, 3); // 1 -> 3
        assert_eq!(names(&o), "exdy");
        o.move_upcoming_to_gap(3, 0); // 4 -> 1
        assert_eq!(names(&o), "yexd");
    }
}
