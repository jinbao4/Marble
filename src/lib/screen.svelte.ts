import { emitTo, listen } from "@tauri-apps/api/event";
import { desktop, lyricsScreen } from "./api";
import { player, type PlayerAction } from "./player.svelte";
import type { NowPlaying } from "./types";

type Showing = { now: NowPlaying | null; positionMs: number; buffering: boolean };

/** The lyrics window, as the main window sees it. The music stays in the main window. */
class Screen {
	open = $state(false);

	async toggle() {
		const on = !this.open;
		await lyricsScreen(on);
		// It may already have said it closed while this was on its way.
		this.open = on;
	}

	/** Keeps the lyrics window up to date. Runs in the main window. */
	bind() {
		if (!desktop()) return;
		const stops = [
			listen("lyrics-screen-ready", () => this.send()),
			listen("lyrics-screen-closed", () => (this.open = false)),
			listen<PlayerAction>("lyrics-screen-action", ({ payload }) => player.send(payload)),
		];
		return () => stops.forEach((stop) => void stop.then((off) => off(), () => {}));
	}

	send() {
		const showing: Showing = {
			now: $state.snapshot(player.now),
			positionMs: player.playheadMs() ?? player.positionMs,
			buffering: player.buffering,
		};
		void emitTo("lyrics", "lyrics-screen", showing).catch(() => { /* It's closing. */ });
	}
}

export const screen = new Screen();

/** Makes this window follow the main one. Runs in the lyrics window. */
export function followMain() {
	player.remote = (action) => void emitTo("main", "lyrics-screen-action", action).catch(() => {});
	const stop = listen<Showing>("lyrics-screen", ({ payload }) => {
		player.now = payload.now;
		player.positionMs = payload.positionMs;
		player.buffering = payload.buffering;
	});
	void stop.then(() => emitTo("main", "lyrics-screen-ready"));
	return () => void stop.then((off) => off(), () => {});
}
