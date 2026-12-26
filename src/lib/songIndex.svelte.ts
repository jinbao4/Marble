import { playlistTracks } from "./api";
import { LIKED_URI } from "./collection";
import type { SongList } from "./finder";
import { likedSongs } from "./likedSongs.svelte";
import { songStore } from "./songStore";
import type { Playlist } from "./types";

// Playlists are read again once their copy is this old.
const FRESH_MS = 6 * 60 * 60 * 1000;
// One at a time with a short rest between, so opening Quick Find never floods Spotify.
const REST_MS = 200;
const GIVE_UP = 2;

/** Every song in the library's playlists, for Quick Find. Read the first time it's opened. */
class SongIndex {
	#lists = $state.raw(new Map<string, SongList & { at: number }>());
	#library = $state.raw<Playlist[]>([]);
	/** How far reading the playlists has got, or null when it isn't. */
	progress = $state.raw<{ done: number; total: number } | null>(null);
	/** Playlists that couldn't be read. */
	missing = $state(0);
	#account = "";
	#session = 0;

	/** The playlists read so far, in library order. */
	get lists(): SongList[] {
		return this.#library.flatMap(({ uri }) => {
			const list = uri === LIKED_URI && likedSongs.detail ? likedSongs.detail : this.#lists.get(uri);
			return list ? [list] : [];
		});
	}

	clear() {
		this.#session++;
		this.#account = "";
		this.#lists = new Map();
		this.#library = [];
		this.progress = null;
		this.missing = 0;
	}

	/** Also removes the copy on this device. For signing out. */
	forget() {
		this.clear();
		void songStore.clear();
	}

	/** Keeps a playlist that was just loaded, for Quick Find and for opening it at once next time. */
	learn(uri: string, { playlist, tracks }: SongList, account = this.#account) {
		if (!account) return;
		const list = { playlist, tracks, at: Date.now() };
		if (account === this.#account) this.#lists = new Map(this.#lists).set(uri, list);
		void songStore.save({ ...list, uri, account });
	}

	/** The copy of a playlist on this device, to show while Spotify answers. */
	async saved(uri: string, account: string): Promise<SongList | undefined> {
		if (!account) return;
		const list = (account === this.#account && this.#lists.get(uri)) || await songStore.get(uri);
		if (!list || ("account" in list && list.account !== account)) return;
		return Array.isArray(list.tracks) && list.playlist ? { playlist: list.playlist, tracks: list.tracks } : undefined;
	}

	async open(account: string, library: Playlist[]) {
		if (!account || !library.length) return;
		if (account !== this.#account) {
			this.clear();
			this.#account = account;
		}
		this.#library = library;
		if (this.progress) return;
		const session = this.#session;
		this.progress = { done: 0, total: 0 };
		if (!this.#lists.size) {
			const saved = await songStore.load(account);
			if (session !== this.#session) return;
			this.#lists = new Map([...saved.map((list) => [list.uri, list] as const), ...this.#lists]);
		}
		const old = Date.now() - FRESH_MS;
		const due = library.filter(({ uri }) => !((this.#lists.get(uri)?.at ?? 0) > old));
		let failed = 0;
		let inARow = 0;
		for (const [done, { uri }] of due.entries()) {
			this.progress = { done, total: due.length };
			try {
				const list = await playlistTracks(uri);
				if (session !== this.#session) return;
				this.learn(uri, list);
				inARow = 0;
			} catch {
				if (session !== this.#session) return;
				failed++;
				// Spotify or the network is having trouble. The rest can wait until next time.
				if (++inARow >= GIVE_UP) {
					failed += due.length - done - 1;
					break;
				}
			}
			await new Promise((rest) => setTimeout(rest, REST_MS));
			if (session !== this.#session) return;
		}
		this.missing = failed;
		this.progress = null;
	}
}

export const songIndex = new SongIndex();
