use super::liked;
use serde_json::{Value, json};
use tauri::State;

use crate::{
    error::{Error, Result},
    models::{Link, Playlist, Track},
    state::AppState,
};

// Far more than anyone needs. Keeps a broken answer from asking forever.
const MAX_FOLDERS: usize = 100;

#[tauri::command]
pub async fn library(state: State<'_, AppState>) -> Result<Vec<Playlist>> {
    let mut entries = folder_entries(&state, &[]).await?;
    // Swap each folder for what's inside it, which can include more folders.
    let mut opened = std::collections::HashSet::new();
    while let Some(at) = entries
        .iter()
        .position(|entry| matches!(entry, Entry::Folder(_)))
    {
        let Entry::Folder(path) = entries.remove(at) else {
            continue;
        };
        let new = path
            .last()
            .is_some_and(|folder| opened.insert(folder.uri.clone()));
        if new && opened.len() <= MAX_FOLDERS {
            let inside = folder_entries(&state, &path).await?;
            entries.splice(at..at, inside);
        }
    }
    // Collection URIs are excluded by playlist(), so this card appears exactly once.
    let mut playlists = vec![liked::playlist()];
    let mut seen = std::collections::HashSet::new();
    playlists.extend(entries.into_iter().filter_map(|entry| match entry {
        Entry::Playlist(pl) if seen.insert(pl.uri.clone()) => Some(pl),
        _ => None,
    }));
    crate::debug::log(&format!(
        "Saved playlists loaded: {} (folders: {})",
        playlists.len(),
        opened.len()
    ));
    Ok(playlists)
}

enum Entry {
    Playlist(Playlist),
    /// Where the folder is, ending with the folder itself.
    Folder(Vec<Link>),
}

/// Everything directly inside a folder, or the top of the library when `path` is empty.
async fn folder_entries(state: &AppState, path: &[Link]) -> Result<Vec<Entry>> {
    let folder = path.last().map(|folder| folder.uri.as_str());
    let mut entries = Vec::new();
    let mut offset = 0;
    loop {
        let response = state
            .pathfinder(
                "libraryV3",
                "390c78e5b951029bad359785e69b07b536a509c581cbcd0aded5e5067f187455",
                json!({
                    "filters": [], "order": null, "textFilter": "", "features": ["LIKED_SONGS"],
                    "limit": 50, "offset": offset, "flatten": false, "expandedFolders": [],
                    "folderUri": folder, "includeFoldersWhenFlattening": false
                }),
            )
            .await?;
        let (items, next) = page_items(&response["data"]["me"]["libraryV3"], offset)?;
        entries.extend(items.iter().filter_map(|item| entry(item, path)));
        let Some(next) = next else { break };
        offset = next;
    }
    Ok(entries)
}

fn entry(item: &Value, path: &[Link]) -> Option<Entry> {
    let data = &item["item"]["data"];
    if data["__typename"] == "Folder" {
        let uri = data["uri"].as_str().filter(|uri| !uri.is_empty())?;
        let name = data["name"].as_str().unwrap_or_default().trim();
        let mut path = path.to_vec();
        path.push(Link {
            uri: uri.to_owned(),
            name: if name.is_empty() { "Folder" } else { name }.to_owned(),
        });
        return Some(Entry::Folder(path));
    }
    let mut playlist = playlist(data)?;
    playlist.folders = path.to_vec();
    Some(Entry::Playlist(playlist))
}

// Advance by source positions, including unavailable songs and non-track items.
fn page_items(page: &Value, offset: usize) -> Result<(&[Value], Option<usize>)> {
    let items = page["items"]
        .as_array()
        .ok_or_else(|| Error::Other("Spotify did not return the playlist data.".into()))?;
    let end = offset + items.len();
    let total = page["totalCount"].as_u64().unwrap_or(end as u64);
    Ok((
        items,
        (!items.is_empty() && (end as u64) < total).then_some(end),
    ))
}

#[derive(serde::Serialize)]
pub struct PlaylistDetail {
    pub(super) playlist: Playlist,
    pub(super) tracks: Vec<Track>,
}

#[tauri::command]
pub async fn playlist_tracks(state: State<'_, AppState>, uri: String) -> Result<PlaylistDetail> {
    if uri == liked::URI {
        return liked::detail(&state).await;
    }
    if !valid_playlist(&uri) {
        return Err(Error::InvalidInput("Expected a Spotify playlist."));
    }
    let mut offset = 0;
    let mut tracks = Vec::new();
    loop {
        let response = state
            .pathfinder(
                "fetchPlaylist",
                "21ea11a6ac75a5f3e01fd365d29c18e0a4a8b7dc09f89bbb5d73910190c6acaf",
                json!({"uri": uri,"offset":offset,"limit":100,"enableWatchFeedEntrypoint":false}),
            )
            .await?;
        let data = &response["data"]["playlistV2"];
        let playlist = playlist(data)
            .filter(|pl| pl.uri == uri)
            .ok_or_else(|| Error::Other("This playlist is unavailable for your account.".into()))?;
        let (items, next) = page_items(&data["content"], offset)?;
        tracks.extend(items.iter().filter_map(playlist_track));
        match next {
            Some(next) => offset = next,
            None => {
                crate::debug::log(&format!(
                    "Playable playlist tracks loaded: {}",
                    tracks.len()
                ));
                return Ok(PlaylistDetail { playlist, tracks });
            }
        }
    }
}

fn playlist_track(item: &Value) -> Option<Track> {
    let data = &item["itemV2"]["data"];
    if data["playability"]["playable"] == false {
        return None;
    }
    crate::state::parse_track(data)
}

fn valid_playlist(uri: &str) -> bool {
    uri.strip_prefix("spotify:playlist:")
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The user's most recently played tracks.
#[tauri::command]
pub async fn recently_played(state: State<'_, AppState>) -> Result<Vec<Track>> {
    // TODO: your code here. Fetch recently played and map them to `Track`s.
    let _ = state;
    Err(Error::NotImplemented("recently_played"))
}

/// The user's Daily Mix playlists ("Made for you").
#[tauri::command]
pub async fn daily_mixes(state: State<'_, AppState>) -> Result<Vec<Playlist>> {
    let mut mixes = Vec::new();
    let mut offset = 0;
    // Fetch the listener's Made For You page, not public playlists with similar names.
    for _ in 0..5 {
        let page = state
            .pathfinder(
                "browsePage",
                "f5c4e6d668f5716464a231c1cc8b22c1cbf6ad68b09929fd7de813a30581298b",
                json!({
                    "uri": "spotify:page:0JQ5DAt0tbjZptfcdMSKl3",
                    "pagePagination": {"offset": offset, "limit": 20},
                    "sectionPagination": {"offset": 0, "limit": 20},
                    "browseEndUserIntegration": "INTEGRATION_WEB_PLAYER"
                }),
            )
            .await?;
        let sections = &page["data"]["browse"]["sections"];
        collect_daily_mixes(sections, &mut mixes)?;
        let Some(next) = sections
            .pointer("/pagingInfo/nextOffset")
            .and_then(Value::as_u64)
        else {
            break;
        };
        if next <= offset || mixes.len() >= 6 {
            break;
        }
        offset = next;
    }
    crate::debug::log(&format!("Daily Mix playlists loaded: {}", mixes.len()));
    Ok(mixes)
}

fn collect_daily_mixes(sections: &Value, mixes: &mut Vec<Playlist>) -> Result<()> {
    let rows = sections["items"]
        .as_array()
        .ok_or_else(|| Error::Other("Spotify did not return the Made for You page.".into()))?;
    for row in rows {
        let Some(cards) = row["sectionItems"]["items"].as_array() else {
            continue;
        };
        for card in cards {
            let data = &card["content"]["data"];
            if let Some(pl) = playlist(data)
                && pl.uri.starts_with("spotify:playlist:37i9dQZF1E3")
                && !mixes.iter().any(|mix| mix.uri == pl.uri)
            {
                mixes.push(pl);
            }
        }
    }
    Ok(())
}

// Covers show at about this many pixels. Bigger ones only take more memory.
const COVER: u64 = 300;

fn playlist(data: &Value) -> Option<Playlist> {
    let uri = data["uri"].as_str().filter(|uri| valid_playlist(uri))?;
    let name = data["name"]
        .as_str()
        .filter(|name| !name.trim().is_empty())?;
    let image = data
        .pointer("/images/items/0/sources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|src| Some((src["width"].as_u64().unwrap_or(0), src["url"].as_str()?)))
        .filter(|(_, url)| url.starts_with("https://"))
        // The smallest that's big enough, or else the biggest there is.
        .min_by_key(|(width, _)| (*width < COVER, width.abs_diff(COVER)))
        .map(|(_, url)| url.to_owned());
    Some(Playlist {
        uri: uri.to_owned(),
        name: name.trim().to_owned(),
        description: data["description"].as_str().unwrap_or_default().to_owned(),
        image,
        folders: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_track_order_and_duplicates_across_unavailable_items() {
        let song = json!({"itemV2":{"data":{"uri":"spotify:track:abc","name":"Song",
            "trackDuration":{"totalMilliseconds":123000}, "artists":{"items":[{"profile":{"name":"Artist"}}]}}}});
        let mut blocked = song.clone();
        blocked["itemV2"]["data"]["playability"]["playable"] = json!(false);
        let page = json!({"totalCount":6,"items":[song, null, blocked, song]});
        let (items, next) = page_items(&page, 0).unwrap();
        let tracks: Vec<_> = items.iter().filter_map(playlist_track).collect();
        assert_eq!(next, Some(4));
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].duration_ms, 123000);
        assert_eq!(tracks[1].artist, "Artist");
        assert_eq!(page_items(&page, 4).unwrap().1, None);
        assert!(!valid_playlist("spotify:album:abc"));
        assert!(!valid_playlist("spotify:playlist:"));
    }

    #[test]
    fn maps_personalized_mixes_in_order_without_duplicates() {
        let mix = json!({"content":{"data":{
            "uri":"spotify:playlist:37i9dQZF1E3abc", "name":"Mix du jour 1", "description":"A, B",
            "images":{"items":[{"sources":[
                {"width":640,"url":"https://i.scdn.co/large"},
                {"width":64,"url":"https://i.scdn.co/small"},
                {"width":300,"url":"https://i.scdn.co/medium"}
            ]}]}
        }}});
        let rows = json!({"items":[
            {"sectionItems":{"items":[null, mix,
                {"content":{"data":{"uri":"spotify:playlist:other","name":"Daily Mix 1"}}}
            ]}},
            {"sectionItems":{"items":[mix,
                {"content":{"data":{"uri":"spotify:playlist:37i9dQZF1E3def","name":"Daily Mix 2"}}}
            ]}}
        ]});
        let mut mixes = vec![];
        collect_daily_mixes(&rows, &mut mixes).unwrap();
        assert_eq!(mixes.len(), 2);
        assert_eq!(mixes[0].name, "Mix du jour 1");
        assert_eq!(mixes[0].image.as_deref(), Some("https://i.scdn.co/medium"));
        assert_eq!(mixes[0].description, "A, B");
        assert!(mixes[1].image.is_none());
    }

    #[test]
    fn covers_are_never_smaller_than_they_need_to_be() {
        let cover = |widths: &[Option<u64>]| {
            let sources: Vec<_> = widths
                .iter()
                .enumerate()
                .map(|(i, width)| json!({"width":width,"url":format!("https://i.scdn.co/{i}")}))
                .collect();
            playlist(&json!({"uri":"spotify:playlist:abc","name":"Mix","images":{"items":[{"sources":sources}]}}))
                .unwrap()
                .image
                .unwrap()
        };
        assert!(cover(&[Some(64), Some(640)]).ends_with('1'));
        assert!(cover(&[Some(60), Some(120)]).ends_with('1'));
        assert!(cover(&[Some(1000), Some(320), Some(640)]).ends_with('1'));
        assert!(cover(&[None]).ends_with('0'));
    }

    #[test]
    fn library_entries_remember_their_folders() {
        let outer = Link {
            uri: "spotify:user:me:folder:1".into(),
            name: "Gym".into(),
        };
        let item = |data: Value| json!({"item":{"data":data}});
        let song_list =
            item(json!({"__typename":"Playlist","uri":"spotify:playlist:abc","name":"Mix"}));
        let Some(Entry::Playlist(pl)) = entry(&song_list, std::slice::from_ref(&outer)) else {
            panic!("expected a playlist")
        };
        assert_eq!(pl.folders[0].name, "Gym");
        let inner =
            item(json!({"__typename":"Folder","uri":"spotify:user:me:folder:2","name":" "}));
        let Some(Entry::Folder(path)) = entry(&inner, &[outer]) else {
            panic!("expected a folder")
        };
        assert_eq!(path.len(), 2);
        assert_eq!(path[1].name, "Folder");
        // Saved artists, albums and removed items aren't playlists.
        assert!(
            entry(
                &item(json!({"__typename":"Artist","uri":"spotify:artist:abc","name":"A"})),
                &[]
            )
            .is_none()
        );
        assert!(entry(&item(json!({"__typename":"NotFound"})), &[]).is_none());
        // Playlists outside folders look the same as before to the rest of the app.
        let Some(Entry::Playlist(top)) = entry(&song_list, &[]) else {
            panic!("expected a playlist")
        };
        assert!(serde_json::to_value(top).unwrap().get("folders").is_none());
    }

    #[test]
    fn distinguishes_empty_page_from_missing_data() {
        let mut mixes = vec![];
        collect_daily_mixes(&json!({"items":[]}), &mut mixes).unwrap();
        assert!(mixes.is_empty());
        assert!(collect_daily_mixes(&Value::Null, &mut mixes).is_err());
    }
}
