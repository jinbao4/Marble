import { readLayout, type HomePart } from "./homeLayout";
import { moved } from "./playlistRows";
import { preferences } from "./preferences.svelte";

const KEY = "marble:home-layout";

function saved(): unknown {
	try { return JSON.parse(localStorage.getItem(KEY) ?? "null"); } catch { return null; }
}

/** What Home shows, and in which order. */
class Home {
	layout = $state.raw(readLayout(saved(), preferences.values.showMixes));
	editing = $state(false);
	readonly shown = $derived(this.layout.order.filter((id) => !this.layout.hidden.includes(id)));

	#save(layout: typeof this.layout) {
		this.layout = layout;
		try { localStorage.setItem(KEY, JSON.stringify(layout)); } catch { /* Until Marble closes. */ }
	}

	show(id: HomePart, on: boolean) {
		const hidden = this.layout.hidden.filter((other) => other !== id);
		this.#save({ ...this.layout, hidden: on ? hidden : [...hidden, id] });
	}

	move(from: number, to: number) {
		if (to >= 0 && to < this.layout.order.length) this.#save({ ...this.layout, order: moved(this.layout.order, from, to) });
	}

	reset() { this.#save(readLayout(null)); }
}

export const home = new Home();
