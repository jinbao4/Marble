// Only snapshots from the audio element are accepted, never the queue or
// Spotify's remote now-playing metadata. Position ticks are not report events.
export type Playback = {
	uri: string;
	source: number;
	seek: number;
	positionMs: number;
	durationMs: number;
	timestampMs: number;
	playing: boolean;
	/** The playlist, album or artist it's from, or empty. */
	context?: string;
	shuffle?: boolean;
	repeat?: boolean;
	/** Another app picked Marble while this song was paused. */
	invited?: boolean;
};

const RETRY_SECONDS = [5, 15, 60, 300];

export class ConnectReporter {
	#enabled = false;
	#last: Playback | null = null;
	#sequence = 0;
	#retry: ReturnType<typeof setTimeout> | undefined;
	#tries = 0;
	#connectedAt = 0;

	/** `send` answers false when Marble isn't connected to Spotify. */
	constructor(private readonly send: (sequence: number, enabled: boolean, reconnect: boolean, playback: Playback | null) => Promise<unknown>) {}

	/** Whether other apps have a song from Marble, playing or paused. */
	get showing() { return this.#last !== null; }

	/** The connection dropped, for example while the computer slept. */
	lost() {
		this.#later();
	}

	#later() {
		if (!this.#enabled || this.#retry) return;
		if (Date.now() - this.#connectedAt > 600_000 && this.#connectedAt) this.#tries = 0;
		this.#connectedAt = 0;
		const seconds = RETRY_SECONDS[Math.min(this.#tries++, RETRY_SECONDS.length - 1)];
		this.#retry = setTimeout(() => {
			this.#retry = undefined;
			if (this.#enabled) this.#report(true);
		}, seconds * 1000);
	}

	#report(reconnect: boolean) {
		// Reporting is best effort and never participates in audio control.
		this.#sequence = Math.max(this.#sequence + 1, Date.now() * 1000);
		const last = this.#last && { ...this.#last };
		// A song that kept playing meanwhile has moved on.
		if (reconnect && last?.playing) {
			const now = Date.now();
			last.positionMs = Math.min(last.durationMs, last.positionMs + Math.max(0, now - last.timestampMs));
			last.timestampMs = now;
		}
		void this.send(this.#sequence, this.#enabled, reconnect, last).then((connected) => {
			if (connected === false) this.#later();
			else this.#connectedAt ||= Date.now();
		}, () => {});
	}

	update(enabled: boolean, playback: Playback | null) {
		if (!enabled || !playback || !/^spotify:track:[a-zA-Z0-9]{22}$/.test(playback.uri)
			|| !Number.isFinite(playback.positionMs) || !Number.isFinite(playback.durationMs)
			|| playback.positionMs < 0 || playback.durationMs <= 0 || playback.positionMs > playback.durationMs) {
			playback = null;
		}
		const last = this.#last;
		// Never register a parked/selected song that hasn't actually played.
		if (playback && !playback.playing && !playback.invited && (!last || last.uri !== playback.uri || last.source !== playback.source)) playback = null;
		if (this.#enabled === enabled && (
			(!last && !playback) ||
			(last && playback && last.uri === playback.uri && last.source === playback.source
				&& last.seek === playback.seek && last.playing === playback.playing
				&& last.shuffle === playback.shuffle && last.repeat === playback.repeat
				&& !last.invited === !playback.invited)
		)) return;
		this.#enabled = enabled;
		this.#last = playback;
		if (!enabled) {
			clearTimeout(this.#retry);
			this.#retry = undefined;
			this.#tries = 0;
		}
		this.#report(false);
	}
}
