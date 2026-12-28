import { expect, test } from "bun:test";
import { homeParts, readLayout } from "../src/lib/homeLayout.ts";

const usual = homeParts.map(({ id }) => id);

test("Home starts in its usual order, and keeps the old Daily Mix choice", () => {
	expect(readLayout(null)).toEqual({ order: usual, hidden: [] });
	expect(readLayout(null, false).hidden).toEqual(["mixes", "songs"]);
});

test("a saved layout keeps its order, and new parts find their place", () => {
	const { order, hidden } = readLayout({ order: ["recent", "playlists", "recent", "gone"], hidden: ["more", "x"] }, false);
	expect(order.filter((id) => id === "recent" || id === "playlists")).toEqual(["recent", "playlists"]);
	expect([...order].sort()).toEqual([...usual].sort());
	expect(order.indexOf("dj")).toBe(order.indexOf("playlists") + 1);
	expect(order.indexOf("mixes")).toBe(order.indexOf("dj") + 1);
	expect(hidden).toEqual(["more"]);
	expect(readLayout("broken").order).toEqual(usual);
});
