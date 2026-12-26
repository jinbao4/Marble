import type { Track } from "./types";

export const orders = ["Playlist order", "Title", "Artist", "Album", "Length"] as const;
export type Order = (typeof orders)[number];
export type Sort = { by: Order; reversed: boolean };

const KEY = "ssc:sort";
const KEEP = 60;
const words = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
const compare: Record<Exclude<Order, "Playlist order">, (a: Track, b: Track) => number> = {
	Title: (a, b) => words.compare(a.title, b.title),
	Artist: (a, b) => words.compare(a.artist, b.artist),
	Album: (a, b) => words.compare(a.album, b.album),
	Length: (a, b) => a.durationMs - b.durationMs,
};

/** The songs in the chosen order. Equal ones keep the playlist's own order. */
export function sortTracks(tracks: Track[], { by, reversed }: Sort): Track[] {
	if (by === "Playlist order") return reversed ? tracks.toReversed() : tracks;
	const sorted = tracks.toSorted(compare[by]);
	return reversed ? sorted.reverse() : sorted;
}

type Saved = [uri: string, by: Order, reversed: boolean][];

function load(): Saved {
	try {
		const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
		if (Array.isArray(saved)) return saved.filter((entry) => Array.isArray(entry) && orders.includes(entry[1]));
	} catch { /* Unreadable or unavailable storage just means the usual order. */ }
	return [];
}

/** How a playlist was last sorted. */
export function savedSort(uri: string): Sort {
	const found = load().find(([saved]) => saved === uri);
	return { by: found?.[1] ?? "Playlist order", reversed: !!found?.[2] };
}

export function saveSort(uri: string, { by, reversed }: Sort) {
	const rest = load().filter(([saved]) => saved !== uri);
	if (by !== "Playlist order" || reversed) rest.unshift([uri, by, reversed]);
	try { localStorage.setItem(KEY, JSON.stringify(rest.slice(0, KEEP))); } catch { /* This visit only. */ }
}
