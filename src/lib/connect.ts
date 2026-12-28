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
};

export class ConnectReporter {
	#enabled = false;
	#last: Playback | null = null;
	#sequence = 0;

	constructor(private readonly send: (sequence: number, enabled: boolean, playback: Playback | null) => Promise<unknown>) {}

	update(enabled: boolean, playback: Playback | null) {
		if (!enabled || !playback || !/^spotify:track:[a-zA-Z0-9]{22}$/.test(playback.uri)
			|| !Number.isFinite(playback.positionMs) || !Number.isFinite(playback.durationMs)
			|| playback.positionMs < 0 || playback.durationMs <= 0 || playback.positionMs > playback.durationMs) {
			playback = null;
		}
		const last = this.#last;
		// Never register a parked/selected song that hasn't actually played.
		if (playback && !playback.playing && (!last || last.uri !== playback.uri || last.source !== playback.source)) playback = null;
		if (this.#enabled === enabled && (
			(!last && !playback) ||
			(last && playback && last.uri === playback.uri && last.source === playback.source
				&& last.seek === playback.seek && last.playing === playback.playing)
		)) return;
		this.#enabled = enabled;
		this.#last = playback;
		// Reporting is best effort and never participates in audio control.
		this.#sequence = Math.max(this.#sequence + 1, Date.now() * 1000);
		void this.send(this.#sequence, enabled, playback).catch(() => {});
	}
}
