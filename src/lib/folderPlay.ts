import { toast } from "svelte-sonner";
import { blocks } from "./blocks.svelte";
import { mixed } from "./mixed";
import { player } from "./player.svelte";
import { playlistCache } from "./playlistCache";
import type { Playlist, Track } from "./types";

const TOAST = "marble-folder";

/** Shuffles all the playlists in a folder together. */
export async function shuffleFolder(name: string, playlists: Playlist[]) {
	const before = player.queue;
	toast.loading(`Shuffling ${name}…`, { id: TOAST });
	const lists: Track[][] = [];
	// One after another, so a big folder doesn't flood Spotify.
	for (const { uri } of playlists) {
		const list = await playlistCache.load(uri).catch(() => null);
		if (list) lists.push(list.tracks);
		// Something else was picked meanwhile, and that wins.
		if (player.queue !== before) return void toast.dismiss(TOAST);
	}
	const tracks = mixed(lists).filter((track) => !blocks.has(track));
	if (!tracks.length) return void toast.error(`Nothing to play in ${name}.`, { id: TOAST });
	toast.success(`Shuffling ${name}`, { id: TOAST, description: `${tracks.length.toLocaleString()} songs`, duration: 2200 });
	void player.playList("", tracks, 0);
}
