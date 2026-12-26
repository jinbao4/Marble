import { expect, test } from "bun:test";
import { libraryRows, toggleFolder } from "../src/lib/folders.ts";

const folder = (id) => ({ uri: `folder:${id}`, name: id });
const list = (id, ...folders) => ({ uri: `list:${id}`, name: id, folders: folders.map(folder) });
const show = (library, ...open) => libraryRows(library, new Set(open.map((id) => `folder:${id}`)))
	.map((row) => "  ".repeat(row.depth) + row.uri);

const library = [list("liked"), list("a", "gym"), list("b", "gym", "leg day"), { uri: "list:c", name: "c" }, list("d", "gym")];

test("folders stay closed until opened, and folders can hold folders", () => {
	expect(show(library)).toEqual(["list:liked", "folder:gym", "list:c"]);
	expect(show(library, "gym")).toEqual(["list:liked", "folder:gym", "  list:a", "  folder:leg day", "  list:d", "list:c"]);
	expect(show(library, "gym", "leg day")).toContain("    list:b");
	// An open folder inside a closed one stays out of sight.
	expect(show(library, "leg day")).toEqual(show(library));
});

test("a folder knows every playlist inside it", () => {
	const row = libraryRows(library, new Set()).find((row) => row.kind === "folder");
	expect(row.playlists.map((p) => p.name)).toEqual(["a", "b", "d"]);
	expect(row.open).toBe(false);
});

test("opening and closing a folder leaves the old set alone", () => {
	const before = new Set(["x"]);
	const opened = toggleFolder(before, "y");
	expect([...opened]).toEqual(["x", "y"]);
	expect([...toggleFolder(opened, "x")]).toEqual(["y"]);
	expect([...before]).toEqual(["x"]);
});
