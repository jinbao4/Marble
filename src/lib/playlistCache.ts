import { playlistTracks } from "./api";
import type { Playlist, Track } from "./types";

type Loaded = { playlist: Playlist; tracks: Track[] };

const KEEP = 10;
/** Going back to a playlist this soon doesn't ask Spotify again. */
const FRESH_MS = 2 * 60 * 1000;
const loaded = new Map<string, Loaded & { at: number }>();
const loading = new Map<string, Promise<Loaded>>();

export const playlistCache = {
	get(uri: string): Loaded | undefined {
		return loaded.get(uri);
	},
	/** The playlist as it is now. Asking twice at once is still one request. */
	load(uri: string): Promise<Loaded> {
		const known = loaded.get(uri);
		if (known && Date.now() - known.at < FRESH_MS) return Promise.resolve(known);
		const waiting = loading.get(uri);
		if (waiting) return waiting;
		const request: Promise<Loaded> = playlistTracks(uri).then((found) => {
			// Signing out empties the list, and a late answer must not fill it again.
			if (loading.get(uri) === request) playlistCache.set(uri, found);
			return found;
		}).finally(() => {
			if (loading.get(uri) === request) loading.delete(uri);
		});
		loading.set(uri, request);
		return request;
	},
	/** Reads it from Spotify even if it was read a moment ago. */
	reload(uri: string): Promise<Loaded> {
		loading.delete(uri);
		const known = loaded.get(uri);
		if (known) known.at = 0;
		return playlistCache.load(uri);
	},
	set(uri: string, value: Loaded) {
		loaded.delete(uri);
		loaded.set(uri, { ...value, at: Date.now() });
		if (loaded.size > KEEP) loaded.delete(loaded.keys().next().value!);
	},
	clear() {
		loaded.clear();
		loading.clear();
	},
};
