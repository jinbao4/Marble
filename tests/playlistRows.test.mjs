import { expect, test } from "bun:test";
import { choices, missingFrom, moved } from "../src/lib/playlistRows.ts";

test("a moved row lands exactly where it was dropped", () => {
	expect(moved(["a", "b", "c", "d"], 0, 2)).toEqual(["b", "c", "a", "d"]);
	expect(moved(["a", "b", "c", "d"], 3, 0)).toEqual(["d", "a", "b", "c"]);
	expect(moved(["a", "b", "c", "d"], 1, 3)).toEqual(["a", "c", "d", "b"]);
});

test("songs already in a playlist are noticed, and an unread playlist claims nothing", () => {
	const song = (uri) => ({ uri });
	expect(missingFrom([song("a")], [song("a"), song("b")])).toEqual([song("b")]);
	expect(missingFrom(undefined, [song("a")])).toEqual([song("a")]);
});

test("only your own playlists are offered, the last used first", () => {
	const library = [{ uri: "liked" }, { uri: "a", editable: true }, { uri: "theirs", editable: false }, { uri: "b", editable: true }, { uri: "c", editable: true }];
	expect(choices(library, ["c", "theirs"]).map(({ uri }) => uri)).toEqual(["c", "a", "b"]);
	expect(choices(library, []).map(({ uri }) => uri)).toEqual(["a", "b", "c"]);
});
