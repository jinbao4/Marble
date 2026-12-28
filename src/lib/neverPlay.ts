import { toast } from "svelte-sonner";
import { blocks } from "./blocks.svelte";
import { player } from "./player.svelte";
import type { Link } from "./types";

/** Blocks or allows a song or artist, and moves on if that's what is playing. */
export function neverPlay(item: Link, blocked: boolean) {
	blocks.set(item, blocked);
	const now = player.now;
	if (blocked && now?.playing && blocks.has(now.track)) {
		if (player.canSkip) void player.skip();
		else player.pause();
	}
	toast.success(blocked ? "Marble will skip this" : "Marble can play this again", {
		id: "marble-never-play", description: item.name, duration: 4000,
		action: { label: "Undo", onClick: () => blocks.set(item, !blocked) },
	});
}
