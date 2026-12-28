import type { Playlist, Track } from "./types";

const KEY = "ssc:recents";
const ENTRIES = "ssc:recent-entries";
const MAX = 16;

function load<T>(key: string): T[] | null {
	if (typeof localStorage === "undefined") return null;
	try {
		const saved = JSON.parse(localStorage.getItem(key) ?? "null");
		return Array.isArray(saved) ? saved : null;
	} catch {
		return null;
	}
}

class Recents {
	items = $state<Track[]>(load<Track>(KEY) ?? []);
	/** The same, but songs played from a playlist are shown as that playlist. */
	entries = $state<(Track | Playlist)[]>(load<Track | Playlist>(ENTRIES) ?? this.items);

	add(track: Track, source: Playlist | null = null) {
		this.items = [track, ...this.items.filter((t) => t.uri !== track.uri)].slice(0, MAX);
		const entry = source ?? track;
		this.entries = [entry, ...this.entries.filter((e) => e.uri !== entry.uri)].slice(0, MAX);
		this.#save();
	}

	/** Takes one thing off the list, wherever it shows. */
	remove(uri: string) {
		this.items = this.items.filter((track) => track.uri !== uri);
		this.entries = this.entries.filter((entry) => entry.uri !== uri);
		this.#save();
	}

	clear() {
		this.items = [];
		this.entries = [];
		this.#save();
	}

	#save() {
		try {
			localStorage.setItem(KEY, JSON.stringify(this.items));
			localStorage.setItem(ENTRIES, JSON.stringify(this.entries));
		} catch {
		}
	}
}

export const recents = new Recents();
