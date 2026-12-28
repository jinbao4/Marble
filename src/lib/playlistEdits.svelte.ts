import { toast } from "svelte-sonner";
import { addToPlaylist, createPlaylist, errorText, moveInPlaylist, removeFromPlaylist, renamePlaylist } from "./api";
import { playlistCache } from "./playlistCache";
import { songIndex } from "./songIndex.svelte";
import { spotifyData } from "./spotifyData.svelte";
import type { Playlist, Track } from "./types";
import { moved } from "./playlistRows";

const TOAST = "marble-playlist";

/** Changes to your own playlists. An open playlist page follows `version`. */
class PlaylistEdits {
	version = $state(0);
	busy = $state(false);

	#show(uri: string, tracks: Track[]) {
		const known = playlistCache.get(uri);
		if (!known) return;
		playlistCache.set(uri, { playlist: known.playlist, tracks });
		this.version++;
	}

	/** Reads the playlist again, since only Spotify knows the names of its new rows. */
	async #reread(uri: string) {
		try {
			const list = await playlistCache.reload(uri);
			if (spotifyData.profile?.account) songIndex.learn(uri, list, spotifyData.profile.account);
			this.version++;
		} catch { /* It's read again the next time it's opened. */ }
	}

	/** One change at a time, so two quick ones can't land in the wrong order. */
	async #run(change: () => Promise<void>): Promise<boolean> {
		if (this.busy) return false;
		this.busy = true;
		try {
			await change();
			return true;
		} catch (error) {
			toast.error(errorText(error), { id: TOAST });
			return false;
		} finally {
			this.busy = false;
		}
	}

	add(playlist: Playlist, tracks: Track[]) {
		return this.#run(async () => {
			await addToPlaylist(playlist.uri, tracks.map((track) => track.uri));
			toast.success(`Added to ${playlist.name}`, { id: TOAST, description: tracks.length === 1 ? tracks[0].title : `${tracks.length} songs` });
			void this.#reread(playlist.uri);
		});
	}

	create(name: string, tracks: Track[]) {
		return this.#run(async () => {
			try {
				const made = await createPlaylist(name, tracks.map((track) => track.uri));
				const [liked, ...rest] = spotifyData.library;
				spotifyData.library = liked ? [liked, made, ...rest] : [made];
				toast.success(`Made ${made.name}`, { id: TOAST, description: tracks.length === 1 ? tracks[0].title : undefined });
			} catch (error) {
				// It may exist without its songs.
				void spotifyData.refresh();
				throw error;
			}
		});
	}

	rename(playlist: Playlist, name: string) {
		return this.#run(async () => {
			await renamePlaylist(playlist.uri, name);
			spotifyData.library = spotifyData.library.map((one) => (one.uri === playlist.uri ? { ...one, name } : one));
			const known = playlistCache.get(playlist.uri);
			if (known) playlistCache.set(playlist.uri, { ...known, playlist: { ...known.playlist, name } });
			this.version++;
		});
	}

	remove(uri: string, track: Track) {
		const before = playlistCache.get(uri)?.tracks;
		if (!before || !track.uid) return Promise.resolve(false);
		return this.#optimistic(uri, before, before.filter((one) => one.uid !== track.uid), async () => {
			await removeFromPlaylist(uri, [track.uid!]);
			toast.success("Removed from the playlist", { id: TOAST, description: track.title });
		});
	}

	/** Puts a row at another place, counted in the playlist's own order. */
	move(uri: string, track: Track, to: number) {
		const before = playlistCache.get(uri)?.tracks;
		const from = before?.findIndex((one) => one.uid === track.uid) ?? -1;
		if (!before || !track.uid || from < 0 || to === from || to < 0 || to >= before.length) return Promise.resolve(false);
		const after = moved(before, from, to);
		const above = to ? after[to - 1].uid : null;
		// A song added a moment ago has no row name yet, so there's nothing to put this one after.
		if (above === undefined) return Promise.resolve(false);
		return this.#optimistic(uri, before, after, () => moveInPlaylist(uri, track.uid!, above));
	}

	#optimistic(uri: string, before: Track[], after: Track[], change: () => Promise<void>) {
		return this.#run(async () => {
			this.#show(uri, after);
			try {
				await change();
				const list = playlistCache.get(uri);
				if (list && spotifyData.profile?.account) songIndex.learn(uri, list, spotifyData.profile.account);
			} catch (error) {
				this.#show(uri, before);
				throw error;
			}
		});
	}
}

export const playlistEdits = new PlaylistEdits();
