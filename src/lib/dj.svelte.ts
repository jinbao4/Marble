import { errorText } from "./api";
import { blocks as neverPlay } from "./blocks.svelte";
import { bestVoice, DJ_URI, planSet, type Block } from "./dj";
import { likedSongs } from "./likedSongs.svelte";
import { player } from "./player.svelte";
import { playlistCache } from "./playlistCache";
import { preferences } from "./preferences.svelte";
import { recents } from "./recents.svelte";
import { spotifyData } from "./spotifyData.svelte";
import type { Track } from "./types";

const MIXES = 3;
/** How loud the music is while the DJ talks. */
const UNDER = 0.25;
/** A voice that never says it's done must not leave the music quiet. */
const LONGEST_MS = 20_000;

/** Marble's own DJ: songs you like and get recommended, with a voice from your computer between them. */
class Dj {
	#set = $state.raw<Block[]>([]);
	loading = $state(false);
	#introduced = "";
	#talking?: { utterance: SpeechSynthesisUtterance; uri: string; timer: ReturnType<typeof setTimeout> };

	get on() { return player.playlistUri === DJ_URI && this.#set.length > 0; }
	get #at() {
		const uri = player.now?.track.uri;
		return this.on ? this.#set.findIndex(({ tracks }) => tracks.some((track) => track.uri === uri)) : -1;
	}
	/** What's on now, such as "From a while back". */
	get block(): Block | undefined { return this.#set[this.#at]; }
	get next(): Block | undefined { return this.#at < 0 ? undefined : this.#set[this.#at + 1]; }

	async start() {
		if (this.loading) return;
		this.loading = true;
		// The list of voices arrives after it's first asked for.
		globalThis.speechSynthesis?.getVoices();
		try {
			const nothing: Track[] = [];
			const mixes = spotifyData.dailyMixes.slice(0, MIXES);
			const [, ...lists] = await Promise.all([
				likedSongs.refresh().catch(() => {}),
				...mixes.map(({ uri }) => playlistCache.load(uri).then(({ tracks }) => tracks, () => nothing)),
			]);
			const set = planSet({
				liked: likedSongs.detail?.tracks ?? nothing,
				recent: [...spotifyData.recentlyPlayed, ...recents.items],
				mixes: mixes.map(({ name }, i) => ({ name, tracks: (lists as Track[][])[i] })),
			}, (track) => neverPlay.has(track) || (preferences.values.hideExplicitSearch && !!track.explicit));
			if (!set.length) throw new Error("The DJ needs a few liked songs or Daily Mixes to work with.");
			this.hush();
			this.#introduced = "";
			this.#set = set;
			void player.playList(DJ_URI, set.flatMap(({ tracks }) => tracks), 0);
		} catch (error) {
			throw new Error(errorText(error));
		} finally {
			this.loading = false;
		}
	}

	/** Leaves the rest of these songs and moves on to the next kind. */
	changeItUp() {
		const uri = this.next?.tracks[0].uri;
		const at = player.queue.items.findIndex(({ track }) => track.uri === uri);
		if (uri && at >= 0) return player.jumpTo(at);
		return this.start();
	}

	/** Told whenever a song starts, stops or changes. Talks over the start of each new kind. */
	hear(uri: string | undefined, playing: boolean, waiting: boolean) {
		if (this.#talking && (uri !== this.#talking.uri || (!playing && !waiting))) this.hush();
		if (!this.on || !uri || !playing || uri === this.#introduced) return;
		const block = this.#set.find(({ tracks }) => tracks[0].uri === uri);
		if (!block) return;
		this.#introduced = uri;
		if (preferences.values.djVoice) this.#say(block.line, uri);
	}

	#say(line: string, uri: string) {
		const speech = globalThis.speechSynthesis;
		if (!speech) return;
		const voice = bestVoice(speech.getVoices());
		if (!voice) return;
		const utterance = new SpeechSynthesisUtterance(line);
		utterance.voice = voice;
		utterance.lang = voice.lang;
		utterance.volume = Math.min(1, player.volume / 100 + 0.1);
		const done = () => { if (this.#talking?.utterance === utterance) this.hush(); };
		utterance.onend = utterance.onerror = done;
		this.#talking = { utterance, uri, timer: setTimeout(done, LONGEST_MS) };
		player.soften(UNDER);
		speech.speak(utterance);
	}

	hush() {
		const talking = this.#talking;
		if (!talking) return;
		this.#talking = undefined;
		clearTimeout(talking.timer);
		globalThis.speechSynthesis?.cancel();
		player.soften(1);
	}
}

export const dj = new Dj();
