import { expect, test } from "bun:test";
import { clicked, placeIn, songMenu } from "../src/lib/rightClick.ts";

const base = "http://tauri.localhost";
const album = "/album?uri=spotify%3Aalbum%3A4uLU6hMCjMI75M1A2tKUQC";

test("only addresses of pages with a Spotify link can be copied", () => {
	expect(placeIn(album, base)).toBe("spotify:album:4uLU6hMCjMI75M1A2tKUQC");
	expect(placeIn("/playlist?uri=spotify%3Acollection", base)).toBeNull();
	expect(placeIn("/radio?uri=spotify%3Atrack%3Aabc", base)).toBeNull();
	expect(placeIn("https://example.com" + album, base)).toBeNull();
});

test("a song's row wins over the links in it, then links, then the page", () => {
	const page = { parentElement: null };
	const element = (parentElement, link, main = true) => ({
		parentElement,
		closest: (what) => (what === "main" ? main : what === "a[href]" && link ? { getAttribute: () => link } : null),
	});
	const row = element(page), name = element(row, album), other = element(page, album), blank = element(page), outside = element(page, null, false);
	const forget = songMenu(() => ({ track: { uri: "one" }, at: 2 }))(row);
	expect(clicked(name, base)).toEqual({ track: { uri: "one" }, at: 2 });
	expect(clicked(other, base)).toEqual({ uri: "spotify:album:4uLU6hMCjMI75M1A2tKUQC", href: album });
	expect(clicked(element(page, "/playlist?uri=spotify%3Acollection"), base)).toEqual({ uri: null, href: "/playlist?uri=spotify%3Acollection" });
	expect(clicked(element(page, "https://example.com"), base)).toBeNull();
	expect(clicked(blank, base + album)).toEqual({ uri: "spotify:album:4uLU6hMCjMI75M1A2tKUQC" });
	expect(clicked(blank, base)).toBeNull();
	expect(clicked(outside, base + album)).toBeNull();
	forget();
	expect(clicked(name, base)).toEqual({ uri: "spotify:album:4uLU6hMCjMI75M1A2tKUQC", href: album });
});

test("folders and recently played things are recognised", () => {
	const marked = (marks) => ({ parentElement: null, closest: (what) => (marks[what] ? { getAttribute: () => marks[what] } : null) });
	expect(clicked(marked({ "[data-folder]": "spotify:user:me:folder:1" }), base)).toEqual({ folder: "spotify:user:me:folder:1" });
	expect(clicked(marked({ "a[href]": album, "[data-recent]": "one" }), base)).toEqual({ uri: "spotify:album:4uLU6hMCjMI75M1A2tKUQC", href: album, recent: "one" });
});
