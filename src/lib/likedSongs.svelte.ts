import { playlistTracks, setTrackLiked } from "./api";
import { LIKED_URI } from "./collection";
import type { Track } from "./types";

/** Changes made in Marble show at once, so the whole list is only read again after a while. */
const FRESH_MS = 5 * 60 * 1000;

type Detail = Awaited<ReturnType<typeof playlistTracks>>;

function edit(tracks: Track[], track: Track, liked: boolean) {
	const rest = tracks.filter((other) => other.uri !== track.uri);
	return liked ? [track, ...rest] : rest;
}

// The full collection is only fetched when opened. Until then an unknown song
// can be saved, but never silently toggled off.
class LikedSongs {
	detail = $state.raw<Detail | null>(null);
	#saved = $state.raw(new Set<string>());
	#pending = $state.raw(new Set<string>());
	#session = 0;
	#at = 0;
	#loading?: Promise<void>;
	#refresh?: Map<string, { track: Track; liked: boolean }>;

	clear() {
		this.#session++;
		this.#refresh = undefined;
		this.#loading = undefined;
		this.#saved = new Set();
		this.#pending = new Set();
		this.detail = null;
	}

	has(uri: string) { return this.#saved.has(uri); }
	pending(uri: string) { return this.#pending.has(uri); }

	refresh(): Promise<void> {
		if (this.detail && Date.now() - this.#at < FRESH_MS) return Promise.resolve();
		const loading = this.#loading ??= this.#load().finally(() => {
			if (loading === this.#loading) this.#loading = undefined;
		});
		return loading;
	}

	async #load() {
		// Replay confirmed changes made while the pages were loading.
		const edits = this.#refresh = new Map<string, { track: Track; liked: boolean }>();
		try {
			const result = await playlistTracks(LIKED_URI);
			if (edits !== this.#refresh) return;
			let tracks = result.tracks;
			for (const { track, liked } of edits.values()) tracks = edit(tracks, track, liked);
			this.detail = { playlist: result.playlist, tracks };
			this.#at = Date.now();
			this.#saved = new Set(tracks.map((track) => track.uri));
		} finally {
			if (edits === this.#refresh) this.#refresh = undefined;
		}
	}

	async change(track: Track, liked: boolean) {
		const { uri } = track;
		if (!/^spotify:track:[a-zA-Z0-9]{1,64}$/.test(uri) || this.pending(uri) || (!liked && !this.has(uri))) return false;
		const session = this.#session;
		this.#pending = new Set(this.#pending).add(uri);
		try {
			await setTrackLiked(uri, liked);
			if (session !== this.#session) return false;
			const saved = new Set(this.#saved);
			if (liked) saved.add(uri);
			else saved.delete(uri);
			this.#saved = saved;
			if (this.detail) this.detail = { ...this.detail, tracks: edit(this.detail.tracks, track, liked) };
			this.#refresh?.delete(uri);
			this.#refresh?.set(uri, { track, liked });
			return true;
		} finally {
			if (session === this.#session) {
				const pending = new Set(this.#pending);
				pending.delete(uri);
				this.#pending = pending;
			}
		}
	}
}

export const likedSongs = new LikedSongs();
