import { player } from "./player.svelte";
import type { Track } from "./types";

export function playTrack(track: Track) {
	void player.play(track);
}

// Look a song up when the mouse rests on it, or on a primary press, so it starts
// sooner. Moving across a list and keyboard focus make no media requests.
const REST_MS = 150;
const HOVER_GAP_MS = 5000;
let lastHover = -Infinity;

export function prepareTrack(track?: Track) {
	return (node: HTMLElement) => {
		if (!track) return;
		const ready = () => {
			player.prepare(track);
			// The player bar shows a bigger cover than the list does.
			if (track.artwork) new Image().src = track.artwork;
		};
		let resting: ReturnType<typeof setTimeout> | undefined;
		const leave = () => clearTimeout(resting);
		const enter = (event: PointerEvent) => {
			leave();
			if (event.pointerType !== "mouse") return;
			resting = setTimeout(() => {
				// One speculative lookup across the list. A press always wins.
				const now = performance.now();
				if (now - lastHover < HOVER_GAP_MS) return;
				lastHover = now;
				ready();
			}, REST_MS);
		};
		const press = (event: PointerEvent) => {
			leave();
			if (event.button === 0 && event.isPrimary) ready();
		};
		node.addEventListener("pointerenter", enter);
		node.addEventListener("pointerleave", leave);
		node.addEventListener("pointerdown", press);
		return () => {
			leave();
			node.removeEventListener("pointerenter", enter);
			node.removeEventListener("pointerleave", leave);
			node.removeEventListener("pointerdown", press);
		};
	};
}
