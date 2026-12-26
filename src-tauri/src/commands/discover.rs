//! Endpoints for screens that are already built. Each is empty for you to fill in.
//! When one works, turn its screen on in src/lib/ready.ts.
use crate::{
    error::{Error, Result},
    models::{Credits, Device, Genre, GenrePage, Preview},
};

/// Songs that go with a song or an artist, as a playlist. `uri` is `spotify:track:…` or `spotify:artist:…`.
#[tauri::command]
pub async fn radio(uri: String) -> Result<super::library::PlaylistDetail> {
    let _ = uri;
    Err(Error::NotImplemented("radio"))
}

/// Who wrote, performed and produced a song.
#[tauri::command]
pub async fn credits(uri: String) -> Result<Credits> {
    let _ = uri;
    Err(Error::NotImplemented("credits"))
}

/// Whether the account follows an artist.
#[tauri::command]
pub async fn following(uri: String) -> Result<bool> {
    let _ = uri;
    Err(Error::NotImplemented("following"))
}

#[tauri::command]
pub async fn set_following(uri: String, following: bool) -> Result<()> {
    let _ = (uri, following);
    Err(Error::NotImplemented("set_following"))
}

/// The address of a song's looping video, on scdn.co. `None` when it has none.
#[tauri::command]
pub async fn cover_video(uri: String) -> Result<Option<String>> {
    let _ = uri;
    Err(Error::NotImplemented("cover_video"))
}

/// Songs for Discover, each with a clip of about 30 seconds.
#[tauri::command]
pub async fn previews() -> Result<Vec<Preview>> {
    Err(Error::NotImplemented("previews"))
}

/// The tiles in Browse.
#[tauri::command]
pub async fn genres() -> Result<Vec<Genre>> {
    Err(Error::NotImplemented("genres"))
}

/// One tile's page.
#[tauri::command]
pub async fn genre(uri: String) -> Result<GenrePage> {
    let _ = uri;
    Err(Error::NotImplemented("genre"))
}

/// Where the account can play music, including this copy of Marble.
#[tauri::command]
pub async fn devices() -> Result<Vec<Device>> {
    Err(Error::NotImplemented("devices"))
}

/// Moves the music to one of those devices.
#[tauri::command]
pub async fn play_on(id: String) -> Result<()> {
    let _ = id;
    Err(Error::NotImplemented("play_on"))
}
