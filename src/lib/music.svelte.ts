import { chooseMusic, forgetMusic, music as savedMusic } from "./api";
import { plain } from "./finder";
import type { Music, Track } from "./types";

/** The list these songs play from. */
export const MUSIC_URI = "marble:music";

/** Your own songs, in a folder you picked. */
class MyMusic {
	folder = $state<string | null>(null);
	songs = $state.raw<Track[]>([]);
	loading = $state(false);

	#show(found: Music | null) {
		this.folder = found?.folder ?? null;
		this.songs = found?.songs ?? [];
	}

	async #wait<T>(work: () => Promise<T>): Promise<T | undefined> {
		if (this.loading) return;
		this.loading = true;
		try { return await work(); } finally { this.loading = false; }
	}

	/** Reads the folder, which also finds songs added since. */
	load() {
		return this.#wait(async () => this.#show(await savedMusic()));
	}

	/** Answers whether a folder was picked. */
	async choose() {
		return !!(await this.#wait(async () => {
			const found = await chooseMusic();
			if (found) this.#show(found);
			return !!found;
		}));
	}

	async forget() {
		await this.#wait(forgetMusic);
		this.#show(null);
	}
}

export const myMusic = new MyMusic();

/** Songs with every word in their title, artist or album. */
export function filterSongs(songs: Track[], wanted: string): Track[] {
	const words = plain(wanted).split(/\s+/).filter(Boolean);
	if (!words.length) return songs;
	return songs.filter(({ title, artist, album }) => {
		const text = plain(`${title} ${artist} ${album}`);
		return words.every((word) => text.includes(word));
	});
}
