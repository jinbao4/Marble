import { expect, test } from "bun:test";
import { mixed } from "../src/lib/mixed.ts";

test("a folder's playlists are mixed into one, with every song once", () => {
	const song = (uri) => ({ uri });
	const all = mixed([[song("a"), song("b")], [song("b"), song("c")], []]);
	expect(all.map(({ uri }) => uri).sort()).toEqual(["a", "b", "c"]);
	expect(mixed([[song("a"), song("b"), song("c")]], () => 0).map(({ uri }) => uri)).toEqual(["b", "c", "a"]);
});
