//! Songs you already have, in a folder you picked. Marble only reads them: nothing
//! is copied, changed or sent anywhere.
use crate::error::{Error, Result};
use lofty::{
    config::ParseOptions,
    file::{AudioFile, TaggedFileExt},
    picture::PictureType,
    probe::Probe,
    tag::Accessor,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use tauri::{AppHandle, Manager, http, ipc};
use tauri_plugin_dialog::DialogExt;

const PREFIX: &str = "marble:song:";
const KINDS: &[&str] = &[
    "mp3", "m4a", "aac", "flac", "wav", "aif", "aiff", "ogg", "opus",
];
const MOST_SONGS: usize = 20_000;
const DEEPEST: usize = 12;
/// A song is read whole to play it.
const MOST_BYTES: u64 = 500_000_000;

/// Shown like any other track. Keep in step with src/lib/types.ts.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    uri: String,
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
    /// Whether the file, or its folder, has a picture.
    cover: bool,
    #[serde(skip)]
    order: (u32, u32),
}

#[derive(Debug, Serialize)]
pub struct Music {
    /// The folder's name, without where it is.
    folder: String,
    songs: Vec<Song>,
}

#[derive(Serialize, Deserialize)]
struct Choice {
    folder: PathBuf,
}

/// Where each song is, so the app only ever names one by its id.
static PLACES: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);

fn places() -> MutexGuard<'static, Option<HashMap<String, PathBuf>>> {
    PLACES.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn choice_file(app: &AppHandle) -> Result<PathBuf> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|_| Error::Other("Marble couldn’t find a place for its settings.".into()))?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("music.json"))
}

fn chosen(file: &Path) -> Option<PathBuf> {
    let saved = std::fs::read(file).ok()?;
    serde_json::from_slice::<Choice>(&saved)
        .ok()
        .map(|choice| choice.folder)
}

fn kind(path: &Path) -> Option<String> {
    let kind = path.extension()?.to_str()?.to_ascii_lowercase();
    KINDS.contains(&kind.as_str()).then_some(kind)
}

/// Every song in the folder and the folders inside it. Links aren't followed, so it can't leave.
fn files(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let Ok(what) = entry.file_type() else {
            continue;
        };
        if found.len() >= MOST_SONGS || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if what.is_dir() && depth < DEEPEST {
            files(&entry.path(), depth + 1, found);
        } else if what.is_file() && kind(&entry.path()).is_some() {
            found.push(entry.path());
        }
    }
}

/// The same as long as the file stays where it is in the folder.
fn id(folder: &Path, path: &Path) -> String {
    let inside = path.strip_prefix(folder).unwrap_or(path);
    let hash = ring::digest::digest(
        &ring::digest::SHA256,
        inside.to_string_lossy().replace('\\', "/").as_bytes(),
    );
    let name: String = hash.as_ref()[..12]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{name}.{}", kind(path).unwrap_or_default())
}

fn song(id: &str, path: &Path) -> Song {
    let text = |value: Option<std::borrow::Cow<str>>| {
        value
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    let mut song = Song {
        uri: format!("{PREFIX}{id}"),
        title: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        artist: "Unknown artist".into(),
        album: String::new(),
        duration_ms: 0,
        cover: false,
        order: (0, 0),
    };
    // A file with broken details still plays under its own name.
    let read = Probe::open(path)
        .and_then(|probe| probe.guess_file_type().map_err(Into::into))
        .and_then(|probe| probe.read());
    if let Ok(file) = read {
        song.duration_ms = file.properties().duration().as_millis() as u64;
        song.cover = file.tags().iter().any(|tag| !tag.pictures().is_empty());
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            if let Some(title) = text(tag.title()) {
                song.title = title;
            }
            if let Some(artist) = text(tag.artist()) {
                song.artist = artist;
            }
            song.album = text(tag.album()).unwrap_or_default();
            song.order = (tag.disk().unwrap_or(0), tag.track().unwrap_or(0));
        }
    }
    song.cover |= beside(path).is_some();
    song
}

/// A picture many albums keep next to their songs.
fn beside(path: &Path) -> Option<PathBuf> {
    let folder = path.parent()?;
    ["cover.jpg", "cover.png", "folder.jpg", "folder.png"]
        .iter()
        .map(|name| folder.join(name))
        .find(|picture| picture.is_file())
}

fn scan(folder: &Path) -> Music {
    let mut found = Vec::new();
    files(folder, 0, &mut found);
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    let part = found.len().div_ceil(workers).max(1);
    let read = |paths: &[PathBuf]| -> Vec<(String, PathBuf, Song)> {
        paths
            .iter()
            .map(|path| {
                let id = id(folder, path);
                let song = song(&id, path);
                (id, path.clone(), song)
            })
            .collect()
    };
    let all: Vec<_> = std::thread::scope(|scope| {
        let parts: Vec<_> = found
            .chunks(part)
            .map(|paths| scope.spawn(move || read(paths)))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_default())
            .collect()
    });
    let mut known = HashMap::new();
    let mut songs = Vec::new();
    for (id, path, song) in all {
        known.insert(id, path);
        songs.push(song);
    }
    songs.sort_by_cached_key(|song| {
        (
            song.artist.to_lowercase(),
            song.album.to_lowercase(),
            song.order,
            song.title.to_lowercase(),
        )
    });
    *places() = Some(known);
    Music {
        folder: folder
            .file_name()
            .unwrap_or(folder.as_os_str())
            .to_string_lossy()
            .into(),
        songs,
    }
}

async fn read_folder(folder: PathBuf) -> Result<Music> {
    tauri::async_runtime::spawn_blocking(move || {
        if !folder.is_dir() {
            return Err(Error::Other(
                "Marble can’t find your music folder. If it’s on another drive, connect it and try again."
                    .into(),
            ));
        }
        Ok(scan(&folder))
    })
    .await
    .map_err(|_| Error::Other("Marble couldn’t read your music folder.".into()))?
}

/// The songs in the folder you picked, or nothing if there isn't one.
#[tauri::command]
pub async fn music(app: AppHandle) -> Result<Option<Music>> {
    match chosen(&choice_file(&app)?) {
        Some(folder) => read_folder(folder).await.map(Some),
        None => Ok(None),
    }
}

/// Asks for a folder and remembers it. Nothing if the window was closed.
#[tauri::command]
pub async fn choose_music(app: AppHandle) -> Result<Option<Music>> {
    let (send, picked) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Choose your music folder")
        .pick_folder(move |folder| {
            let _ = send.send(folder);
        });
    let Some(folder) = picked.await.ok().flatten() else {
        return Ok(None);
    };
    let folder = folder
        .into_path()
        .map_err(|_| Error::InvalidInput("Marble can’t use that folder."))?;
    let found = read_folder(folder.clone()).await?;
    let choice = serde_json::to_vec(&Choice { folder }).map_err(|e| Error::Other(e.to_string()))?;
    std::fs::write(choice_file(&app)?, choice)?;
    Ok(Some(found))
}

/// Forgets the folder. The files stay where they are.
#[tauri::command]
pub fn forget_music(app: AppHandle) -> Result<()> {
    *places() = None;
    match std::fs::remove_file(choice_file(&app)?) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn place(id: &str) -> Option<PathBuf> {
    places().as_ref()?.get(id).cloned()
}

/// The audio itself.
#[tauri::command]
pub async fn music_song(uri: String) -> Result<ipc::Response> {
    let gone = || Error::TrackUnavailable("That song isn’t in your music folder any more.");
    let path = uri.strip_prefix(PREFIX).and_then(place).ok_or_else(gone)?;
    let size = tokio::fs::metadata(&path).await.map_err(|_| gone())?.len();
    if size > MOST_BYTES {
        return Err(Error::TrackUnavailable(
            "That file is too big for Marble to play.",
        ));
    }
    Ok(ipc::Response::new(
        tokio::fs::read(&path).await.map_err(|_| gone())?,
    ))
}

fn picture(path: &Path) -> Option<(String, Vec<u8>)> {
    let inside = Probe::open(path)
        .ok()
        .and_then(|probe| probe.guess_file_type().ok())
        .and_then(|probe| {
            probe
                .options(ParseOptions::new().read_properties(false))
                .read()
                .ok()
        })
        .and_then(|file| {
            let pictures = || file.tags().iter().flat_map(|tag| tag.pictures());
            let front = pictures().find(|one| one.pic_type() == PictureType::CoverFront);
            front
                .or_else(|| pictures().next())
                .map(|one| one.data().to_vec())
        });
    let data = inside.or_else(|| std::fs::read(beside(path)?).ok())?;
    // What the file says it is can be wrong, and only pictures should get through.
    let mime = match data.as_slice() {
        [0xff, 0xd8, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'G', b'I', b'F', ..] => "image/gif",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        _ => return None,
    };
    Some((mime.into(), data))
}

/// Answers `marble://localhost/<id>` with a song's cover, for Marble's own windows only.
pub fn cover(
    context: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let path = matches!(context.webview_label(), "main" | "lyrics")
        .then(|| place(request.uri().path().trim_start_matches('/')))
        .flatten();
    tauri::async_runtime::spawn_blocking(move || {
        let found = path.and_then(|path| picture(&path));
        let response = http::Response::builder()
            // Lets Marble read the cover's main colour.
            .header(http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
        let response = match found {
            Some((mime, data)) => response
                .header(http::header::CONTENT_TYPE, mime)
                .header(http::header::CACHE_CONTROL, "max-age=3600")
                .body(data),
            None => response.status(404).body(Vec::new()),
        };
        if let Ok(response) = response {
            responder.respond(response);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::{
        config::WriteOptions,
        picture::{MimeType, Picture},
        tag::{Tag, TagExt, TagType},
    };

    /// One second of silence.
    fn wav() -> Vec<u8> {
        let data = vec![0u8; 16_000];
        let mut file = b"RIFF".to_vec();
        file.extend((36 + data.len() as u32).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        for part in [1u16, 1] {
            file.extend(part.to_le_bytes());
        }
        file.extend(8000u32.to_le_bytes());
        file.extend(16_000u32.to_le_bytes());
        file.extend(2u16.to_le_bytes());
        file.extend(16u16.to_le_bytes());
        file.extend(b"data");
        file.extend((data.len() as u32).to_le_bytes());
        file.extend(data);
        file
    }

    #[test]
    fn reads_the_songs_in_a_folder_and_only_there() {
        let base = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let folder = base.join("My Music");
        std::fs::create_dir_all(folder.join("Album")).unwrap();
        for name in ["Album/two.wav", "Album/one.WAV", "plain.wav", ".hidden.wav"] {
            std::fs::write(folder.join(name), wav()).unwrap();
        }
        std::fs::write(folder.join("notes.txt"), "no").unwrap();
        std::fs::write(folder.join("broken.mp3"), "not music").unwrap();
        std::fs::write(base.join("outside.wav"), wav()).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&base, folder.join("way out")).unwrap();
        for (name, title, number) in [
            ("Album/two.wav", "Second", 2),
            ("Album/one.WAV", "First", 1),
        ] {
            let mut tag = Tag::new(TagType::Id3v2);
            tag.set_title(title.into());
            tag.set_artist("A Band".into());
            tag.set_album("An Album".into());
            tag.set_track(number);
            if number == 1 {
                let data = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
                tag.push_picture(
                    Picture::unchecked(data)
                        .pic_type(PictureType::CoverFront)
                        .mime_type(MimeType::Png)
                        .build(),
                );
            }
            tag.save_to_path(folder.join(name), WriteOptions::default())
                .unwrap();
        }

        let music = scan(&folder);
        assert_eq!(music.folder, "My Music");
        let titles: Vec<_> = music.songs.iter().map(|song| song.title.as_str()).collect();
        assert_eq!(titles, ["First", "Second", "broken", "plain"]);
        let first = &music.songs[0];
        assert_eq!(
            (first.artist.as_str(), first.album.as_str()),
            ("A Band", "An Album")
        );
        assert_eq!(first.duration_ms, 1000);
        assert!(first.cover && !music.songs[1].cover);
        assert_eq!(music.songs[3].artist, "Unknown artist");

        // Found again under the same name, and nothing else can be asked for.
        assert_eq!(scan(&folder).songs, music.songs);
        let id = first.uri.strip_prefix(PREFIX).unwrap();
        assert!(id.ends_with(".wav"));
        assert_eq!(picture(&place(id).unwrap()).unwrap().0, "image/png");
        assert!(place("../outside.wav").is_none());
        tauri::async_runtime::block_on(async {
            assert!(music_song(first.uri.clone()).await.is_ok());
            assert!(music_song(format!("{PREFIX}../outside.wav")).await.is_err());
            std::fs::remove_file(folder.join("plain.wav")).unwrap();
            assert!(music_song(music.songs[3].uri.clone()).await.is_err());
        });

        // A picture beside the songs counts for all of them, but only if it really is one.
        std::fs::write(folder.join("Album/cover.jpg"), "<html>").unwrap();
        let second = place(music.songs[1].uri.strip_prefix(PREFIX).unwrap()).unwrap();
        assert!(picture(&second).is_none());
        std::fs::write(folder.join("Album/cover.jpg"), [0xff, 0xd8, 0xff]).unwrap();
        assert_eq!(picture(&second).unwrap().0, "image/jpeg");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn remembers_the_folder() {
        let file = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        assert!(chosen(&file).is_none());
        let folder = PathBuf::from("/Music/Mine");
        let choice = Choice {
            folder: folder.clone(),
        };
        std::fs::write(&file, serde_json::to_vec(&choice).unwrap()).unwrap();
        assert_eq!(chosen(&file), Some(folder));
        std::fs::write(&file, "broken").unwrap();
        assert!(chosen(&file).is_none());
        std::fs::remove_file(file).unwrap();
    }
}
