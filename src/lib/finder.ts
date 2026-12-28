import type { Playlist, Track } from "./types";

export type SongList = { playlist: Playlist; tracks: Track[] };

export interface Song {
	track: Track;
	places: { list: SongList; row: number }[];
	title: string;
	all: string;
}

/** Lower case without accents or punctuation, so "beyonce" finds "Beyoncé". */
export function plain(text: string) {
	return text.normalize("NFKD").replace(/[\p{M}'’`]/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();
}

/** How well `text` matches. 0 is no match. Both must already be plain. */
export function match(query: string, text: string): number {
	if (!query) return 0;
	if (text === query) return 4;
	if (text.startsWith(query)) return 3;
	const words = query.split(" ");
	const spaced = ` ${text}`;
	if (words.every((word) => spaced.includes(` ${word}`))) return 2;
	return words.every((word) => text.includes(word)) ? 1 : 0;
}

export function collectSongs(lists: Iterable<SongList>): Song[] {
	const songs = new Map<string, Song>();
	for (const list of lists) {
		list.tracks.forEach((track, row) => {
			const known = songs.get(track.uri);
			if (!known) {
				const title = plain(track.title);
				songs.set(track.uri, { track, places: [{ list, row }], title, all: `${title} ${plain(track.artist)} ${plain(track.album)}` });
			} else if (known.places.at(-1)!.list !== list) known.places.push({ list, row });
		});
	}
	return [...songs.values()];
}

/** Looks up the playlists a song is in. Singles and albums hold separate copies, so the same title and artist counts too. */
export function playlistFinder(lists: SongList[]): (track: Track) => Playlist[] {
	const found = new Map<string, Playlist[]>();
	const copy = ({ title, artist }: Track) => `${title}\n${artist}`;
	const add = (key: string, playlist: Playlist) => {
		const known = found.get(key);
		if (!known) found.set(key, [playlist]);
		else if (!known.some(({ uri }) => uri === playlist.uri)) known.push(playlist);
	};
	for (const { playlist, tracks } of lists) {
		for (const track of tracks) add(copy(track), playlist);
	}
	return (track) => found.get(copy(track)) ?? [];
}

export type Found<T> = { item: T; score: number };

function best<T>(found: Found<T>[], limit: number) {
	return found.filter(({ score }) => score > 0).sort((a, b) => b.score - a.score).slice(0, limit);
}

export function findSongs(songs: Song[], query: string, limit: number): Found<Song>[] {
	const wanted = plain(query);
	return best(songs.map((item) => {
		const title = match(wanted, item.title);
		return { item, score: title ? title + 0.5 : Math.min(2, match(wanted, item.all)) };
	}), limit);
}

export function findNamed<T extends { name: string }>(items: readonly T[], query: string, limit: number): Found<T>[] {
	const wanted = plain(query);
	return best(items.map((item) => ({ item, score: match(wanted, plain(item.name)) })), limit);
}

export function shuffled(songs: Song[], limit: number, random = Math.random): Track[] {
	const tracks = songs.map((song) => song.track);
	const count = Math.min(limit, tracks.length);
	for (let i = 0; i < count; i++) {
		const j = i + Math.floor(random() * (tracks.length - i));
		[tracks[i], tracks[j]] = [tracks[j], tracks[i]];
	}
	return tracks.slice(0, count);
}

/** "GP2 Engine, gym v2 and 3 more" */
export function placeNames(song: Song) {
	const names = song.places.map(({ list }) => list.playlist.name);
	return names.length > 2 ? `${names[0]}, ${names[1]} and ${names.length - 2} more` : names.join(" and ");
}
