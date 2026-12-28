use std::{collections::HashSet, time::Duration};

use serde::Deserialize;
use tauri::State;

use crate::{
    error::{Error, Result},
    models::Lyrics,
    state::AppState,
};

const API: &str = "https://lrclib.net/api";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Entry {
    track_name: String,
    artist_name: String,
    /// Seconds.
    duration: f64,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

impl Entry {
    fn synced(&self) -> bool {
        self.synced_lyrics
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty())
    }

    /// Some copies have notes such as "Chorus:" between the words.
    fn labelled(&self) -> bool {
        let text = self.synced_lyrics.as_ref().or(self.plain_lyrics.as_ref());
        text.is_some_and(|text| text.lines().any(|line| is_label(split_time(line).1)))
    }

    fn lyrics(self) -> Option<Lyrics> {
        let text = |value: Option<String>| {
            value
                .map(|text| without_labels(&text))
                .filter(|text| !text.trim().is_empty())
        };
        let (synced, plain) = (text(self.synced_lyrics), text(self.plain_lyrics));
        (synced.is_some() || plain.is_some()).then_some(Lyrics { synced, plain })
    }
}

#[tauri::command]
pub async fn get_lyrics(
    state: State<'_, AppState>,
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
) -> Result<Option<Lyrics>> {
    find(&state.http()?, &title, &artist, &album, duration_ms).await
}

const COMPARE_WAIT: Duration = Duration::from_millis(1500);

/// Prefers the exact song. If that has no timed lyrics, or an untidy copy, uses the same
/// recording listed under a slightly different title or artist. Other copies also show
/// whether the timing can be trusted.
async fn find(
    http: &reqwest::Client,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
) -> Result<Option<Lyrics>> {
    if title.trim().is_empty() || artist.trim().is_empty() {
        return Ok(None);
    }
    let seconds = (duration_ms as f64 / 1000.0).round();
    let length = seconds.to_string();
    let (base, main) = (base_title(title), main_artist(artist));
    let search = tauri::async_runtime::spawn({
        let http = http.clone();
        let query = [("track_name", base), ("artist_name", main)].map(|(k, v)| (k, v.to_owned()));
        async move {
            let query = query.each_ref().map(|(k, v)| (*k, v.as_str()));
            request::<Vec<serde_json::Value>>(&http, "search", &query).await
        }
    });
    let exact: Option<Entry> = request(
        http,
        "get",
        &[
            ("track_name", title),
            ("artist_name", artist),
            ("album_name", album),
            ("duration", &length),
        ],
    )
    .await?;
    let good = exact
        .as_ref()
        .is_some_and(|entry| entry.synced() && !entry.labelled());
    let wait = if good {
        COMPARE_WAIT
    } else {
        Duration::from_secs(15)
    };
    let found = match tokio::time::timeout(wait, search).await {
        Ok(Ok(Ok(found))) => usable(found.unwrap_or_default()),
        _ if exact.is_some() => Vec::new(),
        Ok(Ok(Err(error))) => return Err(error),
        _ => return Err(Error::Network("Couldn’t reach the lyrics service.".into())),
    };
    let copies = same_recording(found, base, main, seconds);
    let entry = if good {
        exact
    } else {
        let other = best(copies.clone(), seconds);
        match (exact, other) {
            (Some(exact), Some(other))
                if !other.synced() || (exact.synced() && other.labelled()) =>
            {
                Some(exact)
            }
            (exact, other) => other.or(exact),
        }
    };
    Ok(entry
        .map(|entry| right_words(entry, &copies, base))
        .map(|entry| well_timed(entry, copies))
        .and_then(Entry::lyrics))
}

async fn request<T: serde::de::DeserializeOwned>(
    http: &reqwest::Client,
    path: &str,
    query: &[(&str, &str)],
) -> Result<Option<T>> {
    let response = http
        .get(format!("{API}/{path}"))
        .query(query)
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|_| Error::Network("Couldn’t reach the lyrics service.".into()))?;
    match response.status() {
        reqwest::StatusCode::NOT_FOUND => Ok(None),
        status if status.is_success() => Ok(Some(response.json().await?)),
        status => Err(Error::Network(format!(
            "The lyrics service returned {status}."
        ))),
    }
}

fn usable(found: Vec<serde_json::Value>) -> Vec<Entry> {
    found
        .into_iter()
        .filter_map(|entry| serde_json::from_value(entry).ok())
        .collect()
}

/// The same title and artist at nearly the same length. The length matters: lyrics timed for
/// another version would run out of step.
fn same_recording(entries: Vec<Entry>, title: &str, artist: &str, seconds: f64) -> Vec<Entry> {
    let (title, artist) = (plain_text(title), plain_text(artist));
    entries
        .into_iter()
        .filter(|entry| {
            (entry.duration - seconds).abs() <= 3.0
                && plain_text(base_title(&entry.track_name)) == title
                && plain_text(&entry.artist_name).contains(&artist)
        })
        .collect()
}

fn best(copies: Vec<Entry>, seconds: f64) -> Option<Entry> {
    let off = |entry: &Entry| (entry.duration - seconds).abs();
    copies.into_iter().min_by(|a, b| {
        b.synced()
            .cmp(&a.synced())
            .then(a.labelled().cmp(&b.labelled()))
            .then(off(a).total_cmp(&off(b)))
    })
}

/// Anyone can upload to LRCLIB, and some copies are jokes or another song's words. Swaps
/// `chosen` when it never says the title and more people wrote down other words that do.
fn right_words(chosen: Entry, copies: &[Entry], title: &str) -> Entry {
    let title = plain_text(title);
    let own = words(&chosen);
    // In another alphabet the title may be there, only spelled differently.
    if title.is_empty() || own.is_empty() || own.concat().contains(&title) || !latin(&own) {
        return chosen;
    }
    let mut texts = vec![(own, &chosen)];
    for copy in copies {
        let words = words(copy);
        // The same words with the same timing are one upload copied, so still one opinion.
        let copied = |(other, entry): &(Vec<String>, &Entry)| {
            *other == words && starts(entry) == starts(copy)
        };
        if !words.is_empty() && !texts.iter().any(copied) {
            texts.push((words, copy));
        }
    }
    let agreeing = |of: usize| {
        let alike = |(words, _): &&(Vec<String>, &Entry)| same_words(words, &texts[of].0);
        texts.iter().filter(alike).count()
    };
    let votes = agreeing(0).max(1);
    let better = (1..texts.len())
        .filter(|&other| {
            texts[other].0.concat().contains(&title)
                && !same_words(&texts[0].0, &texts[other].0)
                && (texts[other].1.synced() || !chosen.synced())
        })
        .map(|other| (other, agreeing(other)))
        .filter(|&(_, count)| count > votes)
        // The first of the most agreed on, since LRCLIB lists the best match first.
        .rev()
        .max_by_key(|&(_, count)| count);
    match better {
        Some((other, _)) => texts[other].1.clone(),
        None => chosen,
    }
}

fn words(entry: &Entry) -> Vec<String> {
    let text = entry.synced_lyrics.as_ref().or(entry.plain_lyrics.as_ref());
    text.map_or("", String::as_str)
        .lines()
        .flat_map(|line| split_time(line).1.split_whitespace())
        .map(plain_text)
        .filter(|word| !word.is_empty())
        .collect()
}

/// Whether two copies share at least half of their different words.
fn same_words(a: &[String], b: &[String]) -> bool {
    let (a, b): (HashSet<_>, HashSet<_>) = (a.iter().collect(), b.iter().collect());
    a.intersection(&b).count() * 2 >= a.len().min(b.len())
}

fn latin(words: &[String]) -> bool {
    let letters = || words.iter().flat_map(|word| word.chars());
    let known = letters().filter(|c| matches!(c, '\0'..='\u{24f}' | '\u{1e00}'..='\u{1eff}'));
    known.count() * 2 > letters().count()
}

const AGREE_MS: i64 = 700;

/// People time these by hand, and some copies run seconds late. Keeps `chosen` unless more
/// copies agree on another timing, or it marks where each line ends instead of where it starts.
fn well_timed(chosen: Entry, copies: Vec<Entry>) -> Entry {
    let mut timed = vec![(starts(&chosen), chosen)];
    for copy in copies {
        let lines = starts(&copy);
        // The same timing uploaded twice is still one opinion.
        let known = timed
            .iter()
            .any(|(other, _)| other.iter().map(|l| l.0).eq(lines.iter().map(|l| l.0)));
        if !lines.is_empty() && !known && !copy.labelled() {
            timed.push((lines, copy));
        }
    }
    if timed[0].0.is_empty() {
        return timed.swap_remove(0).1;
    }
    let agreeing = |of: usize| {
        (0..timed.len())
            .filter(|&other| {
                other == of
                    || gap(&timed[of].0, &timed[other].0)
                        .is_some_and(|gap| gap.late_ms.abs() < AGREE_MS)
            })
            .count()
    };
    let own = agreeing(0);
    let better = (1..timed.len())
        .filter_map(|other| {
            let gap = gap(&timed[0].0, &timed[other].0)?;
            let votes = agreeing(other);
            let ends = gap.late_ms >= AGREE_MS && gap.marks_ends;
            (gap.late_ms.abs() >= AGREE_MS && (votes > own || (votes == own && ends)))
                .then_some((other, votes))
        })
        // The first of the most agreed on, since LRCLIB lists the best match first.
        .rev()
        .max_by_key(|&(_, votes)| votes);
    timed.swap_remove(better.map_or(0, |(other, _)| other)).1
}

fn starts(entry: &Entry) -> Vec<(i64, String)> {
    let mut lines = Vec::new();
    for line in entry.synced_lyrics.as_deref().unwrap_or_default().lines() {
        let (times, words) = split_time(line);
        let words: Vec<_> = words
            .split_whitespace()
            .map(plain_text)
            .filter(|word| !word.is_empty())
            .take(3)
            .collect();
        if words.is_empty() {
            continue;
        }
        for time in times.split(['[', ']']) {
            let time = time.split_once(':').and_then(|(minutes, seconds)| {
                Some(minutes.parse::<f64>().ok()? * 60.0 + seconds.parse::<f64>().ok()?)
            });
            if let Some(seconds) = time {
                lines.push(((seconds * 1000.0) as i64, words.join(" ")));
            }
        }
    }
    lines.sort_by_key(|line| line.0);
    lines.truncate(300);
    lines
}

struct Gap {
    /// How much later the first copy usually is.
    late_ms: i64,
    /// Most of its lines start when the other copy's next line does.
    marks_ends: bool,
}

/// Compares two timings of the same song. `None` when too few lines match to tell.
fn gap(a: &[(i64, String)], b: &[(i64, String)]) -> Option<Gap> {
    // The longest run of lines both have, in order. Copies often split a few differently.
    // A chorus repeats, so lines far apart aren't the same one.
    let same = |i: usize, j: usize| a[i].1 == b[j].1 && (a[i].0 - b[j].0).abs() <= 8000;
    let mut run = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            let both = if same(i, j) { run[i + 1][j + 1] + 1 } else { 0 };
            run[i][j] = both.max(run[i + 1][j]).max(run[i][j + 1]);
        }
    }
    let (mut i, mut j) = (0, 0);
    let (mut gaps, mut compared, mut ends) = (Vec::new(), 0, 0);
    while i < a.len() && j < b.len() {
        if same(i, j) && run[i][j] == run[i + 1][j + 1] + 1 {
            let late = a[i].0 - b[j].0;
            gaps.push(late);
            if let Some(next) = b.get(j + 1) {
                compared += 1;
                ends += usize::from((a[i].0 - next.0).abs() < late.abs());
            }
            (i, j) = (i + 1, j + 1);
        } else if run[i + 1][j] >= run[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    if gaps.len() < 8 || gaps.len() * 2 < a.len().min(b.len()) {
        return None;
    }
    gaps.sort_unstable();
    Some(Gap {
        late_ms: gaps[gaps.len() / 2],
        marks_ends: ends * 4 >= compared * 3,
    })
}

/// "[01:02.03] words" -> ("[01:02.03] ", "words").
fn split_time(line: &str) -> (&str, &str) {
    let mut rest = line.trim_start();
    while rest.starts_with('[') && rest[1..].starts_with(|c: char| c.is_ascii_digit()) {
        let Some(end) = rest.find(']') else { break };
        rest = rest[end + 1..].trim_start();
    }
    line.split_at(line.len() - rest.len())
}

/// A note about the song's structure that nobody sings: "Chorus:", "(Repeats 8X)", "One:".
fn is_label(text: &str) -> bool {
    const SECTIONS: &[&str] = &[
        "verse",
        "chorus",
        "hook",
        "bridge",
        "intro",
        "outro",
        "refrain",
        "prechorus",
        "interlude",
        "breakdown",
        "repeat",
        "repeats",
        "repeated",
        "instrumental",
    ];
    const COUNTS: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "pre",
        "post", "x", "times", "all",
    ];
    let text = text.trim().to_lowercase();
    if text.starts_with('[') && text.ends_with(']') {
        return true;
    }
    let colon = text.ends_with(':');
    let bracketed = text.starts_with('(') && text.ends_with(')');
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let number = |word: &str| word.len() <= 3 && word.starts_with(|c: char| c.is_ascii_digit());
    let section = words.iter().any(|word| SECTIONS.contains(word));
    let structural = words
        .iter()
        .all(|word| SECTIONS.contains(word) || COUNTS.contains(word) || number(word));
    // A lone word with a colon is a number or says who is singing: "One:", "Drake:".
    (colon && words.len() == 1)
        || (section && structural && (colon || bracketed || words.iter().any(|word| number(word))))
}

fn without_labels(text: &str) -> String {
    text.lines()
        .filter(|line| !is_label(split_time(line).1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// "Song (feat. Someone) - 2011 Remaster" -> "Song".
fn base_title(title: &str) -> &str {
    let lower = title.to_ascii_lowercase();
    let end = [" (feat", " [feat", " (with ", " (ft", " feat. ", " - "]
        .iter()
        .filter_map(|mark| lower.find(mark))
        .min()
        .unwrap_or(title.len());
    match title[..end].trim() {
        "" => title.trim(),
        base => base,
    }
}

/// Spotify joins artists with ", "; LRCLIB often lists only the first.
fn main_artist(artist: &str) -> &str {
    artist.split(", ").next().unwrap_or(artist).trim()
}

/// Letters and digits only, so "Don't" matches "Don’t".
fn plain_text(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, artist: &str, duration: f64, synced: bool) -> Entry {
        Entry {
            track_name: title.into(),
            artist_name: artist.into(),
            duration,
            synced_lyrics: synced.then(|| "[00:01.00]line".into()),
            plain_lyrics: Some("line".into()),
        }
    }

    #[test]
    fn trims_titles_to_the_song_itself() {
        assert_eq!(base_title("Song (feat. Someone)"), "Song");
        assert_eq!(base_title("Song - 2011 Remaster"), "Song");
        assert_eq!(base_title("Song (With Someone) [Live]"), "Song");
        assert_eq!(base_title("Étude (Part 2)"), "Étude (Part 2)");
        assert_eq!(base_title(" - "), "-");
        assert_eq!(main_artist("One, Two"), "One");
    }

    #[test]
    fn picks_the_same_recording_and_prefers_timed_lyrics() {
        let pick = |entries| best(same_recording(entries, "Song", "Singer", 200.0), 200.0);
        let found = pick(vec![
            entry("Song", "Singer", 200.0, false),
            entry("Song (Live)", "Singer", 200.0, true),
            entry("Song", "Somebody Else", 200.0, true),
            entry("Song", "Singer", 240.0, true),
            entry("song (feat. Guest)", "SINGER & Guest", 202.0, true),
        ])
        .unwrap();
        assert_eq!(found.duration, 202.0);
        assert!(found.synced());
        assert!(pick(vec![entry("Song", "Singer", 210.0, true)]).is_none());
    }

    #[test]
    fn hides_labels_but_keeps_sung_lines() {
        for label in [
            "One:",
            "Repeat Three:",
            "(Repeats 8X)",
            "[Chorus]",
            "[Verse 1: Someone]",
            "Chorus 2x",
            "Pre-Chorus:",
            "Someone:",
        ] {
            assert!(is_label(label), "{label}");
        }
        for sung in [
            "",
            "One",
            "One, two, three",
            "(oh yeah)",
            "She said to me:",
            "Repeat after me",
            "Bridge",
            "I'm off the hook",
            "24/7",
        ] {
            assert!(!is_label(sung), "{sung}");
        }
        assert_eq!(
            without_labels("[00:01.00] One:\n[00:02.00][00:09.00] words\n[00:03.00]"),
            "[00:02.00][00:09.00] words\n[00:03.00]"
        );
    }

    #[test]
    fn prefers_a_copy_without_labels() {
        let mut untidy = entry("Song", "Singer", 200.0, true);
        untidy.synced_lyrics = Some("[00:01.00]Chorus:\n[00:02.00]line".into());
        let tidy = entry("Song", "Singer", 201.0, true);
        let found = best(vec![untidy, tidy], 200.0).unwrap();
        assert_eq!(found.duration, 201.0);
    }

    #[test]
    fn one_broken_copy_does_not_hide_the_others() {
        let found = usable(vec![
            serde_json::json!({"trackName":"Song","artistName":"Singer","duration":null}),
            serde_json::json!({"trackName":"Song","artistName":"Singer","duration":200.0}),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].duration, 200.0);
    }

    /// Twenty different lines three seconds apart, each starting `late` ms after it's sung.
    fn copy(id: f64, late: i64) -> Entry {
        let line = |i: i64| {
            let ms = 10_000 + i * 3000 + late + i % 3 * 40;
            format!(
                "[{:02}:{:02}.{:03}] line {i}",
                ms / 60_000,
                ms / 1000 % 60,
                ms % 1000
            )
        };
        Entry {
            duration: id,
            synced_lyrics: Some((0..20).map(line).collect::<Vec<_>>().join("\n")),
            ..Entry::default()
        }
    }

    #[test]
    fn replaces_a_copy_that_marks_where_lines_end() {
        let pick = |chosen, copies| well_timed(chosen, copies).duration;
        // Only two opinions, but one is a whole line late.
        assert_eq!(pick(copy(1.0, 2800), vec![copy(2.0, 0)]), 2.0);
        assert_eq!(pick(copy(1.0, 0), vec![copy(2.0, 2800)]), 1.0);
        // Two opinions that merely differ aren't enough to tell which is right.
        assert_eq!(pick(copy(1.0, 1000), vec![copy(2.0, 0)]), 1.0);
    }

    #[test]
    fn follows_the_timing_most_copies_agree_on() {
        let pick = |chosen, copies| well_timed(chosen, copies).duration;
        assert_eq!(
            pick(copy(1.0, 1500), vec![copy(2.0, 0), copy(3.0, 90)]),
            2.0
        );
        // Small differences don't matter, and one timing uploaded again isn't another vote.
        assert_eq!(pick(copy(1.0, 300), vec![copy(2.0, 0), copy(3.0, 90)]), 1.0);
        assert_eq!(pick(copy(1.0, 1500), vec![copy(2.0, 0), copy(3.0, 0)]), 1.0);
        // Another song's words, or none, say nothing about the timing.
        let mut other = copy(2.0, 0);
        other.synced_lyrics = other.synced_lyrics.map(|text| text.replace("line", "word"));
        assert_eq!(pick(copy(1.0, 2800), vec![other]), 1.0);
        assert_eq!(pick(Entry::default(), vec![copy(2.0, 0)]), 0.0);
    }

    #[test]
    fn swaps_joke_lyrics_for_the_words_people_agree_on() {
        let copy = |id: f64, text: &str| Entry {
            duration: id,
            synced_lyrics: Some(format!("[00:01.00] {text}")),
            ..Entry::default()
        };
        let pick = |chosen: &Entry, copies: &[Entry]| {
            right_words(chosen.clone(), copies, "Snowy Day").duration
        };
        let joke = copy(1.0, "we only ever play table tennis");
        let real = copy(2.0, "walking home on a snowy day");
        let also = copy(3.0, "Walking home, on a snowy day again");
        // However often the joke was uploaded, it's one opinion.
        let all = [joke.clone(), joke.clone(), joke.clone(), real.clone(), also];
        assert_eq!(pick(&joke, &all), 2.0);
        assert_eq!(pick(&real, &all), 2.0);
        // One other copy isn't enough to tell which is right.
        assert_eq!(pick(&joke, &[real.clone(), real.clone()]), 1.0);
        // The same words timed by someone else are a second opinion.
        let mut timed = real.clone();
        timed.synced_lyrics = Some("[00:01.40] walking home on a snowy day".into());
        assert_eq!(pick(&joke, &[real.clone(), timed]), 2.0);
        // Plenty of songs never say their title.
        let untitled = copy(4.0, "we only ever play table tennis now");
        assert_eq!(pick(&joke, &[untitled]), 1.0);
        // The original isn't swapped for a version in another alphabet.
        assert_eq!(pick(&copy(5.0, "눈 오는 날 집으로"), &all), 5.0);
    }

    #[test]
    fn an_instrumental_has_no_lyrics() {
        let entry: Entry = serde_json::from_str(
            r#"{"trackName":"Song","instrumental":true,"syncedLyrics":null,"plainLyrics":""}"#,
        )
        .unwrap();
        assert!(entry.lyrics().is_none());
    }

    /// Uses the real service: `cargo test live_lyrics -- --ignored --nocapture`.
    /// Prints counts only, not the lyrics.
    #[test]
    #[ignore = "needs the internet"]
    fn live_lyrics() {
        let http = reqwest::Client::builder()
            .user_agent("ssc/test")
            .build()
            .unwrap();
        for (title, artist, album, ms, expected) in [
            (
                "Ocean Prime (feat. Boldy James)",
                "The Alchemist, Boldy James",
                "",
                99_800,
                true,
            ),
            (
                "Bohemian Rhapsody - Remastered 2011",
                "Queen",
                "A Night At The Opera (2011 Remaster)",
                354_320,
                true,
            ),
            ("EARFQUAKE", "Tyler, The Creator", "IGOR", 190_066, true),
            (
                "Blinding Lights",
                "The Weeknd",
                "After Hours",
                200_040,
                true,
            ),
            (
                "Déjà Vu (feat. JAY-Z)",
                "Beyoncé, JAY-Z",
                "B'Day",
                240_280,
                true,
            ),
            // Only the backup search can match this name.
            (
                "Blinding Lights - Some Other Edition",
                "The Weeknd, Nobody Zzqqx",
                "Zzqqx",
                200_040,
                true,
            ),
            // The exact entry is untidy and only partly timed; a cleaner one exists.
            (
                "Machine Gun Funk - 2005 Remaster",
                "The Notorious B.I.G.",
                "Ready to Die (The Remaster)",
                255_600,
                true,
            ),
            ("Not A Real Song Zzqqx", "Nobody Zzqqx", "", 100_000, false),
        ] {
            let started = std::time::Instant::now();
            let found =
                tauri::async_runtime::block_on(find(&http, title, artist, album, ms)).unwrap();
            let timed = found
                .as_ref()
                .and_then(|l| l.synced.as_ref())
                .map_or(0, |s| s.lines().count());
            println!("{title}: {timed} timed lines in {:?}", started.elapsed());
            assert_eq!(timed > 0, expected, "{title}");
            let text = found.and_then(|l| l.synced).unwrap_or_default();
            assert!(!text.lines().any(|line| is_label(split_time(line).1)));
        }
        // The exact entry, and most copies, are a joke about another subject.
        let (title, album) = ("Winter Wonderland", "A Very Laufey Holiday");
        let found =
            tauri::async_runtime::block_on(find(&http, title, "Laufey", album, 133_000)).unwrap();
        let text = found.and_then(|l| l.synced).unwrap_or_default();
        assert!(plain_text(&text).contains("winterwonderland"));
        // The exact entry marks where each line ends, about three seconds late.
        let title = "keep me going (BIRDBRAIN)";
        let found =
            tauri::async_runtime::block_on(find(&http, title, "slayr", title, 130_000)).unwrap();
        let lines = starts(&Entry {
            synced_lyrics: found.and_then(|l| l.synced),
            ..Entry::default()
        });
        assert!(lines[0].0 < 1000, "starts at {} ms", lines[0].0);
    }
}
