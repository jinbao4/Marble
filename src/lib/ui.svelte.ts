import type { Playlist, Track } from "./types";

function initialPanel() {
	if (typeof window === "undefined" || window.innerWidth < 1100) return false;
	try { return localStorage.getItem("ssc:nowPlayingOpen") !== "false"; }
	catch { return true; }
}

class Ui {
	#queue = $state(false);
	#lyrics = $state(false);
	// The lyrics take the whole width. The panel comes back when they close.
	#hidden = $state(false);
	get queueOpen() { return this.#queue; }
	set queueOpen(open: boolean) {
		this.#queue = open;
		this.#hidden = !open && this.#lyrics;
	}
	// Start closed in a narrow window, where the panel would squeeze the page.
	#open = $state(initialPanel());
	get nowPlayingOpen() { return this.#open; }
	set nowPlayingOpen(open: boolean) {
		this.#open = open;
		try { localStorage.setItem("ssc:nowPlayingOpen", String(open)); } catch { /* Session only. */ }
	}
	get panel() {
		if (this.#hidden) return null;
		return this.#queue ? "queue" : this.#open ? "playing" : null;
	}

	toggleNowPlaying() {
		const open = this.panel !== "playing";
		this.#queue = false;
		this.#hidden = !open && this.#lyrics;
		// Closing it over the lyrics doesn't change how the other pages look.
		if (open || !this.#lyrics) this.nowPlayingOpen = open;
	}

	setLyrics(open: boolean) {
		if (open === this.#lyrics) return;
		this.#lyrics = open;
		this.#hidden = open;
	}
	query = $state("");
	podcastSearch = $state(false);
	stage = $state<"open" | "saver" | null>(null);
	/** Full screen has finished fading in, so nothing behind it needs drawing. */
	covered = $state(false);
	news = $state(false);
	credits = $state.raw<Track | null>(null);
	/** Adding songs to a playlist, making an empty one, or giving one a new name. */
	playlistDialog = $state.raw<{ tracks: Track[] } | { rename: Playlist } | null>(null);
	equalizer = $state(false);
	menu = $state(false);
	finder = $state(false);
}

export const ui = new Ui();
