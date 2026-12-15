//! What a listener without an account keeps. YouTube Music only saves things for an account, so a
//! guest's songs, albums, artists and playlists are written to a file of the app's own instead.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyhow::{Context as _, Result};
use music::{Album, Playlist, SavedArtist, Track, credentials};
use serde::{Deserialize, Serialize};

/// Everything kept, with what was saved last first, the way YouTube lists its likes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Kept {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<SavedArtist>,
    pub playlists: Vec<Playlist>,
}

pub(crate) struct GuestShelf {
    file: PathBuf,
    kept: Mutex<Kept>,
}

impl GuestShelf {
    pub(crate) fn open(file: PathBuf) -> Self {
        let kept = read(&file);
        Self {
            file,
            kept: Mutex::new(kept),
        }
    }

    pub(crate) fn kept(&self) -> Kept {
        self.lock().clone()
    }

    /// Applies `change` and writes the result down. What is held only moves once the file has it,
    /// so a change that could not be written is not shown as saved.
    pub(crate) fn edit(&self, change: impl FnOnce(&mut Kept)) -> Result<()> {
        let mut kept = self.lock();
        let mut next = kept.clone();
        change(&mut next);
        let body = serde_json::to_vec(&next).context("cannot encode the guest library")?;
        credentials::write(&self.file, &body).context("cannot store the guest library")?;
        *kept = next;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What `file` holds. One that cannot be read is moved aside rather than written over, so nothing
/// saved is lost to it.
fn read(file: &Path) -> Kept {
    let body = match std::fs::read(file) {
        Ok(body) => body,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Kept::default(),
        Err(error) => {
            log::warn!("youtube: cannot read the guest library: {error}");
            return Kept::default();
        }
    };
    match serde_json::from_slice(&body) {
        Ok(kept) => kept,
        Err(error) => {
            log::warn!("youtube: the guest library does not parse: {error}");
            if let Err(error) = std::fs::rename(file, file.with_extension("broken.json")) {
                log::warn!("youtube: cannot move the guest library aside: {error}");
            }
            Kept::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use music::{ItemId, TrackId};

    use super::*;

    #[test]
    fn what_is_kept_reads_back_the_same() {
        let kept = Kept {
            tracks: vec![Track {
                id: Some(TrackId::Provider("song".into())),
                name: "Song".into(),
                playable: true,
                ..Track::default()
            }],
            artists: vec![SavedArtist {
                id: ItemId::provider("artist"),
                name: "Artist".into(),
                ..SavedArtist::default()
            }],
            ..Kept::default()
        };
        let body = serde_json::to_vec(&kept).expect("the shelf encodes");
        assert_eq!(
            serde_json::from_slice::<Kept>(&body).expect("the shelf decodes"),
            kept
        );
    }
}
