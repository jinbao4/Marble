use serde_json::{Value, json};
use tauri::State;

use super::{
    artists::{artist_card, release},
    library::playlist,
};
use crate::{
    error::{Error, Result},
    models::{AlbumKind, SearchResults, Track},
    spotify,
    state::{AppState, catalog_uri, parse_search_tracks, parse_track},
};

/// One request for everything, as Spotify's own search page does.
#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: String) -> Result<SearchResults> {
    let query = query.trim();
    if query.len() > 200 {
        return Err(Error::InvalidInput("search query is too long"));
    }
    if query.is_empty() {
        return Err(Error::InvalidInput("search query is empty"));
    }
    let answer = state
        .query(
            &spotify::SEARCH,
            json!({
                "searchTerm": query, "offset": 0, "limit": 20, "numberOfTopResults": 5,
                "includeAudiobooks": false, "includeArtistHasConcertsField": false,
                "includePreReleases": false, "includeAlbumPreReleases": false,
                "includeAuthors": false, "includeEpisodeContentRatingsV2": false
            }),
        )
        .await?;
    results(&answer)
}

fn results(answer: &Value) -> Result<SearchResults> {
    let found = &answer["data"]["searchV2"];
    fn cards<'a, T>(section: &'a Value, card: impl Fn(&'a Value) -> Option<T>) -> Vec<T> {
        let rows = section["items"].as_array().into_iter().flatten();
        rows.filter_map(|row| card(&row["data"])).collect()
    }
    Ok(SearchResults {
        songs: parse_search_tracks(answer)?,
        artists: cards(&found["artists"], artist_card),
        albums: cards(&found["albumsV2"], |data| {
            release(data, &AlbumKind::Album, &[])
        }),
        playlists: cards(&found["playlists"], playlist),
    })
}

/// The songs behind these links, in the same order. Any that can't be played are left out.
#[tauri::command]
pub async fn songs(state: State<'_, AppState>, uris: Vec<String>) -> Result<Vec<Track>> {
    if uris.is_empty()
        || uris.len() > 50
        || !uris.iter().all(|uri| catalog_uri(uri, "spotify:track:"))
    {
        return Err(Error::InvalidInput("Those aren’t Spotify songs."));
    }
    let answer = state
        .query(&spotify::SONGS, json!({ "uris": uris }))
        .await?;
    let found: Vec<_> = answer
        .pointer("/data/tracks")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Other("Spotify returned an unexpected answer.".into()))?
        .iter()
        .filter_map(parse_track)
        .collect();
    Ok(uris
        .iter()
        .filter_map(|uri| found.iter().find(|track| &track.uri == uri).cloned())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_sorts_every_kind_into_its_own_section() {
        let answer = json!({"data":{"searchV2":{
            "tracksV2":{"items":[{"item":{"data":{"uri":"spotify:track:a","name":"Song"}}}]},
            "artists":{"items":[{"data":{"uri":"spotify:artist:a","profile":{"name":"Singer"}}}, null]},
            "albumsV2":{"items":[{"data":{"uri":"spotify:album:a","name":"Record","type":"ALBUM"}},
                {"data":{"__typename":"PreRelease","uri":"spotify:prerelease:a","name":"Soon"}}]},
            "playlists":{"items":[{"data":{"uri":"spotify:playlist:a","name":"Mix","ownerV2":{"data":{"name":"Someone"}}}}]}
        }}});
        let found = results(&answer).unwrap();
        assert_eq!(found.songs[0].title, "Song");
        assert_eq!(found.artists.len(), 1);
        assert_eq!(found.albums.len(), 1);
        assert_eq!(found.playlists[0].owner.as_deref(), Some("Someone"));
        assert!(results(&json!({"errors":[{}]})).is_err());
    }
}
