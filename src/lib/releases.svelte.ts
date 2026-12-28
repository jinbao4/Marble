import { newReleases } from "./api";
import { spotifyData } from "./spotifyData.svelte";
import type { Album } from "./types";

const HOURS = 3 * 60 * 60 * 1000;

/** New music from artists you follow. Asked for a few times a day at most. */
class Releases {
	list = $state.raw<Album[]>([]);
	#account = "";
	#at = 0;

	async load() {
		const account = spotifyData.profile?.account ?? "";
		if (account !== this.#account) {
			this.list = [];
			this.#at = 0;
		}
		if (Date.now() - this.#at < HOURS) return;
		this.#account = account;
		this.#at = Date.now();
		const found = await newReleases().catch(() => null);
		if (account !== this.#account) return;
		if (found) this.list = found.map(({ album }) => album);
		// Home is fine without it, so a failure stays quiet and is tried again in a while.
		else this.#at = Date.now() - HOURS + 5 * 60 * 1000;
	}
}

export const releases = new Releases();
