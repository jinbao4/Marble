//! Podcast episodes kept for listening offline. Only the publisher's public audio,
//! the same that Marble streams. Spotify's own protected songs are never saved.
use crate::{
    error::{Error, Result},
    podcast_audio,
    state::catalog_uri,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use tauri::{AppHandle, Manager, ipc::Channel};
use tokio::io::AsyncWriteExt;

const PREFIX: &str = "spotify:episode:";
/// Far longer than any episode, so a broken feed can't fill the disk.
const MOST_BYTES: u64 = 1 << 30;

/// Shown like any other track. Keep in step with src/lib/types.ts.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub uri: String,
    pub title: String,
    /// The publisher
    pub artist: String,
    /// The show
    pub album: String,
    pub duration_ms: u64,
    pub artwork: Option<String>,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub mime: String,
}

static ACTIVE: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn active() -> MutexGuard<'static, Option<HashSet<String>>> {
    ACTIVE.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn is_active(uri: &str) -> bool {
    active().as_ref().is_some_and(|all| all.contains(uri))
}

/// Ends the download however it finishes.
struct Active(String);

impl Active {
    fn start(uri: &str) -> Option<Self> {
        active()
            .get_or_insert_default()
            .insert(uri.into())
            .then(|| Self(uri.into()))
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        if let Some(all) = active().as_mut() {
            all.remove(&self.0);
        }
    }
}

fn folder(app: &AppHandle) -> Result<PathBuf> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("episodes"))
        .map_err(|_| Error::Other("Marble couldn’t find a place for downloads.".into()))
}

// The id is only letters and digits, so it can't lead out of the folder.
fn file(dir: &Path, uri: &str, kind: &str) -> Result<PathBuf> {
    if !catalog_uri(uri, PREFIX) {
        return Err(Error::InvalidInput("Expected a podcast episode."));
    }
    Ok(dir.join(format!("{}.{kind}", &uri[PREFIX.len()..])))
}

fn read(dir: &Path, uri: &str) -> Option<(Saved, PathBuf)> {
    let saved: Saved =
        serde_json::from_slice(&std::fs::read(file(dir, uri, "json").ok()?).ok()?).ok()?;
    let audio = file(dir, uri, "audio").ok()?;
    let whole = std::fs::metadata(&audio).is_ok_and(|found| found.len() == saved.bytes);
    (saved.uri == uri && whole).then_some((saved, audio))
}

fn list(dir: &Path) -> Vec<Saved> {
    let mut found: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let id = name.strip_suffix(".json")?;
            let (saved, _) = read(dir, &format!("{PREFIX}{id}"))?;
            Some((entry.metadata().ok()?.modified().ok()?, saved))
        })
        .collect();
    found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    found.into_iter().map(|(_, saved)| saved).collect()
}

fn remove(dir: &Path, uri: &str) -> Result<()> {
    for kind in ["json", "audio", "part"] {
        match std::fs::remove_file(file(dir, uri, kind)?) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}

/// The saved audio of an episode, if there is any.
pub fn find(app: &AppHandle, uri: &str) -> Option<(PathBuf, String)> {
    let (saved, audio) = read(&folder(app).ok()?, uri)?;
    Some((audio, saved.mime))
}

async fn save(
    dir: &Path,
    mut episode: Saved,
    mut source: reqwest::Response,
    mut progress: impl FnMut(f64),
) -> Result<Option<Saved>> {
    let total = source.content_length().filter(|total| *total > 0);
    if total.is_some_and(|total| total > MOST_BYTES) {
        return Err(Error::Other("This episode is too big to download.".into()));
    }
    let part = file(dir, &episode.uri, "part")?;
    let mut out = tokio::fs::File::create(&part).await?;
    let (mut bytes, mut shown) = (0u64, 0.0);
    while let Some(chunk) = source.chunk().await? {
        // Taking it off the list is how a download is cancelled.
        if !is_active(&episode.uri) {
            return Ok(None);
        }
        bytes += chunk.len() as u64;
        if bytes > MOST_BYTES {
            return Err(Error::Other("This episode is too big to download.".into()));
        }
        out.write_all(&chunk).await?;
        if let Some(total) = total {
            let done = bytes as f64 / total as f64;
            if done - shown >= 0.01 {
                shown = done;
                progress(done);
            }
        }
    }
    out.flush().await?;
    drop(out);
    if bytes == 0 || !is_active(&episode.uri) {
        return if bytes == 0 {
            Err(Error::Network("The publisher sent an empty file.".into()))
        } else {
            Ok(None)
        };
    }
    episode.bytes = bytes;
    std::fs::rename(&part, file(dir, &episode.uri, "audio")?)?;
    let about = serde_json::to_vec(&episode).map_err(|error| Error::Other(error.to_string()))?;
    std::fs::write(file(dir, &episode.uri, "json")?, about)?;
    Ok(Some(episode))
}

/// Answers with nothing if it was cancelled.
#[tauri::command]
pub async fn download_episode(
    app: AppHandle,
    mut episode: Saved,
    progress: Channel<f64>,
) -> Result<Option<Saved>> {
    let dir = folder(&app)?;
    if let Some((saved, _)) = read(&dir, &episode.uri) {
        return Ok(Some(saved));
    }
    let part = file(&dir, &episode.uri, "part")?;
    let audio = podcast_audio::find(
        &episode.uri,
        &episode.album,
        &episode.artist,
        &episode.title,
    )
    .await?;
    let Some(_active) = Active::start(&episode.uri) else {
        return Ok(None);
    };
    std::fs::create_dir_all(&dir)?;
    let (source, mime) = podcast_audio::open(audio).await?;
    episode.mime = mime;
    let saved = save(&dir, episode, source, |done| {
        let _ = progress.send(done);
    })
    .await;
    if !matches!(saved, Ok(Some(_))) {
        let _ = std::fs::remove_file(part);
    }
    saved
}

#[tauri::command]
pub async fn downloads(app: AppHandle) -> Result<Vec<Saved>> {
    Ok(list(&folder(&app)?))
}

/// Deletes a download, or stops one that's still going.
#[tauri::command]
pub async fn remove_download(app: AppHandle, uri: String) -> Result<()> {
    if let Some(all) = active().as_mut() {
        all.remove(&uri);
    }
    remove(&folder(&app)?, &uri)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::async_runtime::block_on;

    fn episode(id: &str) -> Saved {
        Saved {
            uri: format!("{PREFIX}{id}"),
            title: "One".into(),
            artist: "Publisher".into(),
            album: "Show".into(),
            duration_ms: 60_000,
            artwork: None,
            bytes: 0,
            mime: "audio/mpeg".into(),
        }
    }

    fn answer(body: &'static [u8]) -> reqwest::Response {
        tauri::http::Response::new(body).into()
    }

    #[test]
    fn keeps_whole_episodes_and_forgets_cancelled_ones() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let first = episode("downloadA");
        let going = Active::start(&first.uri).unwrap();
        assert!(Active::start(&first.uri).is_none());
        let saved = block_on(save(&dir, first.clone(), answer(b"sound"), |_| {}))
            .unwrap()
            .unwrap();
        drop(going);
        assert_eq!(saved.bytes, 5);
        assert_eq!(list(&dir), [saved.clone()]);
        assert_eq!(
            std::fs::read(read(&dir, &first.uri).unwrap().1).unwrap(),
            b"sound"
        );

        // Not on the list of downloads, so it was cancelled.
        let second = episode("downloadB");
        let cancelled = block_on(save(&dir, second.clone(), answer(b"sound"), |_| {}));
        assert!(cancelled.unwrap().is_none());
        assert_eq!(list(&dir).len(), 1);

        let going = Active::start(&second.uri).unwrap();
        assert!(block_on(save(&dir, second.clone(), answer(b""), |_| {})).is_err());
        drop(going);

        // A file cut short doesn't count.
        std::fs::write(file(&dir, &first.uri, "audio").unwrap(), b"so").unwrap();
        assert!(read(&dir, &first.uri).is_none());
        remove(&dir, &first.uri).unwrap();
        remove(&dir, &first.uri).unwrap();
        assert!(list(&dir).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_episode_ids_become_file_names() {
        for uri in [
            "spotify:episode:../../a",
            "spotify:episode:",
            "spotify:track:abc",
            "abc",
        ] {
            assert!(file(Path::new("/tmp"), uri, "json").is_err());
        }
    }
}
