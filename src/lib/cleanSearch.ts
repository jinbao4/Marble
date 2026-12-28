import { plain } from "./finder";
import type { Playlist, SearchResults, Track } from "./types";

// Words people add around a song's name to make their playlist come up for it.
const FILLER = new Set("a an and the by with feat ft featuring song songs track music audio official lyrics lyric video playlist radio mix remix version slowed reverb sped up nightcore clean explicit tiktok viral hit hits loop hour hours 1 10".split(" "));

/** The picture itself, whatever size it's asked for in. Album covers and their sizes share an ending. */
const picture = (address: string | null) => address?.match(/\/image\/ab67616d[0-9a-f]{8}([0-9a-f]+)$/i)?.[1] ?? null;

/** "Song (feat. Someone) - Remastered" is "song". */
const bare = (title: string) => plain(title.replace(/\s*[([].*$/, "").replace(/\s+-\s.*$/, "")) || plain(title);

/** A playlist that's only there to look like one of the songs: its name, or its cover. */
export function copies(playlist: Playlist, songs: readonly Track[]): boolean {
	const cover = picture(playlist.image);
	if (cover && songs.some((song) => picture(song.artwork) === cover)) return true;
	const name = plain(playlist.name).split(" ");
	return songs.some((song) => {
		const title = bare(song.title).split(" ");
		const at = name.findIndex((_, i) => title.every((word, j) => name[i + j] === word));
		if (at < 0) return false;
		const singers = new Set(plain(song.artist).split(" "));
		return [...name.slice(0, at), ...name.slice(at + title.length)].every((word) => FILLER.has(word) || singers.has(word));
	});
}

/** Spotify's answer without the clutter. Your own playlists and Spotify's always stay. */
export function tidy(found: SearchResults, mine: ReadonlySet<string>, hideExplicit: boolean): SearchResults {
	return {
		...found,
		songs: hideExplicit ? found.songs.filter((track) => !track.explicit) : found.songs,
		playlists: found.playlists.filter((playlist) => mine.has(playlist.uri) || playlist.owner === "Spotify" || !copies(playlist, found.songs)),
	};
}

/** Whether they typed an artist's name, so the artist goes above the songs. */
export const namesArtist = (query: string, found: SearchResults) => !!found.artists[0] && plain(found.artists[0].name) === plain(query);
