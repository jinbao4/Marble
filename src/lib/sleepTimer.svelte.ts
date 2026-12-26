import { player } from "./player.svelte";

/** Minutes to pick from. */
export const SLEEP_MINUTES = [15, 30, 45, 60, 90];
const FADE_MS = 12_000;
// Timers stand still while the computer sleeps, so look at the clock now and then.
const CHECK_MS = 15_000;

/** Pauses the music later: after some minutes, turning down gently first, or when the song ends. */
class SleepTimer {
	#endsAt = $state(0);
	#now = $state(0);
	#timer?: ReturnType<typeof setTimeout>;

	/** Whole minutes left, or null when no time is set. */
	get minutesLeft() {
		return this.#endsAt ? Math.max(1, Math.ceil((this.#endsAt - this.#now) / 60_000)) : null;
	}
	get afterSong() { return player.stopAfterSong; }
	get on() { return !!this.#endsAt || player.stopAfterSong; }

	set(minutes: number) {
		this.stop();
		this.#endsAt = Date.now() + minutes * 60_000;
		this.#tick();
	}

	setAfterSong() {
		this.stop();
		player.stopAfterSong = true;
	}

	stop() {
		clearTimeout(this.#timer);
		this.#endsAt = 0;
		player.stopAfterSong = false;
		player.soften(1);
	}

	// The clock decides, not the count of ticks, so it's still right after the computer has slept.
	#tick = () => {
		this.#now = Date.now();
		const left = this.#endsAt - this.#now;
		if (left <= 0) {
			// Long past, so the computer slept through it. Don't cut off what's played since.
			if (left > -60_000) player.pause();
			this.stop();
			return;
		}
		if (left < FADE_MS) player.soften(left / FADE_MS);
		const untilMinute = left % 60_000 || 60_000;
		this.#timer = setTimeout(this.#tick, left <= FADE_MS ? 200 : Math.min(untilMinute, left - FADE_MS, CHECK_MS));
	};
}

export const sleepTimer = new SleepTimer();
