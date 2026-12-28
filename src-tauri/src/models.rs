//! Data shared with the frontend. Keep in step with src/lib/types.ts.
#![allow(dead_code)] // remove once the commands build these

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub artwork: Option<String>,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub artists: Vec<Link>,
    #[serde(default)]
    pub album_uri: Option<String>,
    /// Its row in a playlist, which can hold the same song twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub uri: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub enum AlbumKind {
    Album,
    Single,
    #[serde(rename = "EP")]
    Ep,
    Compilation,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub uri: String,
    pub name: String,
    pub kind: AlbumKind,
    pub image: Option<String>,
    /// Empty when unknown
    pub year: String,
    pub artists: Vec<Link>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub uri: String,
    pub name: String,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResults {
    pub songs: Vec<Track>,
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub playlists: Vec<Playlist>,
}

/// Everything saved: playlists with their folders, albums, and the artists they follow.
#[derive(Debug, Clone, Serialize)]
pub struct Library {
    pub playlists: Vec<Playlist>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NewRelease {
    pub album: Album,
    /// Not seen before in Spotify either
    pub fresh: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDetail {
    pub artist: Artist,
    /// The wide picture for the top of the page. Not every artist has one
    pub banner: Option<String>,
    pub monthly_listeners: Option<u64>,
    /// Most popular first
    pub popular: Vec<Track>,
    /// Newest first
    pub albums: Vec<Album>,
    pub appears_on: Vec<Album>,
    pub related: Vec<Artist>,
    pub about: Option<String>,
    /// Spotify's own label: "confirmed" or "likely" not a real person
    pub ai: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub uri: String,
    pub name: String,
    pub description: String,
    pub image: Option<String>,
    /// The library folders it's in, outermost first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<Link>,
    /// Whether the listener may add, remove and move its songs.
    #[serde(default)]
    pub editable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub track: Track,
    pub playing: bool,
    pub position_ms: u64,
    /// 0 to 100
    pub volume: u8,
    pub shuffle: bool,
    pub repeat: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// LRC text, `[mm:ss.xx] line`. The frontend parses it.
    pub synced: Option<String>,
    pub plain: Option<String>,
}

/// Sent as `{ action: "seek", value: 1000 }` or `{ action: "next" }`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "action", content = "value", rename_all = "snake_case")]
pub enum PlayerAction {
    Toggle,
    Next,
    Previous,
    /// Milliseconds from the start
    Seek(u64),
    /// 0 to 100
    Volume(u8),
    Shuffle(bool),
    Repeat(bool),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    pub groups: Vec<CreditGroup>,
    /// Labels, such as "Columbia"
    pub sources: Vec<String>,
    /// What Spotify says about AI in this song
    pub ai: Option<AiNote>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiNote {
    pub label: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditGroup {
    /// Such as "Written by"
    pub role: String,
    pub people: Vec<Person>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub name: String,
    /// Set when they have an artist page
    pub uri: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub track: Track,
    /// An https address of an MP3 or M4A on scdn.co or spotifycdn.com
    pub clip: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Genre {
    pub uri: String,
    pub name: String,
    /// `#rrggbb`
    pub colour: String,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenrePage {
    pub genre: Genre,
    pub sections: Vec<GenreSection>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenreSection {
    pub title: String,
    pub playlists: Vec<Playlist>,
}

/// A song and how far into it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spot {
    pub uri: String,
    pub position_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub active: bool,
    pub here: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum DeviceKind {
    Computer,
    Phone,
    Speaker,
    #[serde(rename = "TV")]
    Tv,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    #[test]
    fn reads_player_actions() {
        let read = |v| from_value::<PlayerAction>(v).unwrap();
        assert_eq!(read(json!({ "action": "next" })), PlayerAction::Next);
        assert_eq!(
            read(json!({ "action": "seek", "value": 1000 })),
            PlayerAction::Seek(1000)
        );
    }
}
