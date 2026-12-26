import { toast } from "svelte-sonner";
import { errorText } from "./api";
import { likedSongs } from "./likedSongs.svelte";
import type { Track } from "./types";

/** Saves a song to Liked Songs or removes it, and says so. */
export async function saveSong(track: Track, save: boolean) {
	try {
		if (await likedSongs.change(track, save)) {
			toast.success(save ? "Saved to Liked Songs" : "Removed from Liked Songs", { description: track.title });
		}
	} catch (error) {
		toast.error(errorText(error));
	}
}
