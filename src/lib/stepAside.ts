/** Checks are a second apart. Short sounds, such as a notification, don't count. */
const STARTED = 2;
/** A pause in a video shouldn't bring the music back straight away. */
const STOPPED = 5;

/** Works out when to pause for a video in another app, and when to carry on after it. */
export class StepAside {
	/** Apps that were already playing when you pressed play, so you wanted both. */
	#allowed = new Set<number>();
	#heard = new Map<number, number>();
	#quiet = 0;
	#paused = false;
	#playing = false;

	/** Whether Marble paused the music itself and hasn't been told otherwise. */
	get waiting() { return this.#paused; }

	reset() {
		this.#allowed.clear();
		this.#heard.clear();
		this.#quiet = 0;
		this.#paused = false;
		this.#playing = false;
	}

	/** `apps` are the ones making sound right now, and `playing` is whether Marble is too. */
	check(apps: number[], playing: boolean): "pause" | "resume" | null {
		const started = playing && !this.#playing;
		this.#playing = playing;
		if (playing) {
			this.#paused = false;
			if (started) this.#allowed = new Set(apps);
			for (const app of this.#allowed) if (!apps.includes(app)) this.#allowed.delete(app);
			this.#heard = new Map(apps.filter((app) => !this.#allowed.has(app)).map((app) => [app, (this.#heard.get(app) ?? 0) + 1]));
			if (![...this.#heard.values()].some((count) => count >= STARTED)) return null;
			this.#heard.clear();
			this.#quiet = 0;
			this.#paused = true;
			this.#playing = false;
			return "pause";
		}
		this.#heard.clear();
		if (!this.#paused) return null;
		this.#quiet = apps.length ? 0 : this.#quiet + 1;
		if (this.#quiet < STOPPED) return null;
		this.#paused = false;
		return "resume";
	}
}
