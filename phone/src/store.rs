//! What Lemon keeps between runs (the queue, its modes, what was played) and
//! the covers. The saved songs are not here: the `youtube` crate keeps a
//! guest's library where the desktop app does, so both see the same one.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use logic::queue::Resume;
use music::Track;
use music::connect::Repeat;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The covers kept on disk, at most.
const COVERS: u64 = 120 * 1024 * 1024;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub queue: Option<Resume<String>>,
    /// Seconds into the current song.
    pub position: f32,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// Go on with similar songs when the queue runs out.
    pub radio: Radio,
    /// The latest first.
    pub played: Vec<Track>,
    pub searches: Vec<String>,
}

/// On unless it was turned off.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Radio(pub bool);

impl Default for Radio {
    fn default() -> Self {
        Self(true)
    }
}

fn dir(var: &str, home: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(home))
        .join("lemon")
}

fn file() -> PathBuf {
    dir("XDG_STATE_HOME", ".local/state").join("state.json")
}

/// For the shell. Not in our own folder: it can only watch one that exists.
pub fn now_file() -> PathBuf {
    dir("XDG_STATE_HOME", ".local/state").with_file_name("lemon-now.json")
}

pub fn load() -> Saved {
    let Ok(body) = std::fs::read(file()) else { return Saved::default() };
    serde_json::from_slice(&body).unwrap_or_else(|e| {
        log::warn!("the saved state does not parse, kept aside: {e}");
        let _ = std::fs::rename(file(), file().with_extension("broken.json"));
        Saved::default()
    })
}

pub fn save(s: &Saved) {
    let r = serde_json::to_vec(s).map_err(anyhow::Error::from).and_then(|b| Ok(write(&file(), &b)?));
    if let Err(e) = r {
        log::warn!("cannot save the state: {e}");
    }
}

/// Whole or not at all, and only for this user.
pub fn write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("{:?}.tmp", std::thread::current().id()));
    std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?.write_all(body)?;
    std::fs::rename(tmp, path)
}

/// Where the cover `url` is kept at `edge` pixels, there or not.
pub fn cover_file(url: &str, edge: u32) -> PathBuf {
    let sum = Sha256::digest(format!("{edge} {url}").as_bytes());
    let name: String = sum.iter().take(16).map(|b| format!("{b:02x}")).collect();
    dir("XDG_CACHE_HOME", ".cache").join("covers").join(name)
}

/// The same picture `edge` pixels wide, larger or smaller, where Google's image
/// server hands it out: lists carry the address of a small one.
pub fn sized(url: &str, edge: u32) -> String {
    let same = || url.to_owned();
    let Some((base, options)) = url.rsplit_once('=') else { return same() };
    let host = base.strip_prefix("https://").and_then(|b| b.split('/').next()).unwrap_or("");
    let google = host.ends_with(".googleusercontent.com") || host.ends_with(".ggpht.com");
    if !google || base.contains('?') || options.contains(['/', '?', '&']) {
        return same();
    }
    let side = |c: char| options.split('-').find_map(|o| o.strip_prefix(c)?.parse::<u32>().ok());
    match (side('w'), side('h'), side('s')) {
        (Some(w), Some(h), _) if w == h => format!("{base}=w{edge}-h{edge}-l90-rj"),
        (None, None, Some(_)) => format!("{base}=s{edge}"),
        // a wide one: by its height, so that it covers the square
        (Some(_), Some(_), _) => format!("{base}=h{edge}-l90-rj"),
        _ => same(),
    }
}

/// Drops the covers least recently written until they fit.
pub fn trim_covers() {
    let Some(dir) = cover_file("", 0).parent().map(Path::to_path_buf) else { return };
    let Ok(all) = std::fs::read_dir(dir) else { return };
    let mut all: Vec<(SystemTime, u64, PathBuf)> = all
        .flatten()
        .filter_map(|f| f.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), f.path()))))
        .collect();
    let mut size: u64 = all.iter().map(|f| f.1).sum();
    all.sort();
    for (_, len, path) in all {
        if size <= COVERS {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            size -= len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_reads_back_and_old_or_empty_ones_do_too() {
        let s: Saved = serde_json::from_str("{}").unwrap();
        assert!(s.radio.0 && s.queue.is_none() && s.repeat == Repeat::Off);
        let s = Saved { radio: Radio(false), repeat: Repeat::One, position: 3.5, ..Saved::default() };
        let s: Saved = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(!s.radio.0 && s.repeat == Repeat::One && s.position == 3.5);
    }

    #[test]
    fn a_small_cover_asks_for_the_size_it_needs() {
        assert_eq!(sized("https://lh3.googleusercontent.com/ab=w120-h120-l90-rj", 900), "https://lh3.googleusercontent.com/ab=w900-h900-l90-rj");
        assert_eq!(sized("https://yt3.ggpht.com/ab=s88-c-k", 160), "https://yt3.ggpht.com/ab=s160");
        assert_eq!(sized("https://i.ytimg.com/vi/a/hq.jpg?sqp=w1-h1", 900), "https://i.ytimg.com/vi/a/hq.jpg?sqp=w1-h1");
    }

    #[test]
    fn a_cover_has_one_file_per_size() {
        assert_eq!(cover_file("https://a/b", 200), cover_file("https://a/b", 200));
        assert_ne!(cover_file("https://a/b", 200), cover_file("https://a/b", 800));
    }
}
