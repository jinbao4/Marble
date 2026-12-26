import { expect, test } from "bun:test";
import { spotifyLink } from "../src/lib/spotifyLink.ts";

test("makes links for things that have a page on Spotify", () => {
	expect(spotifyLink("spotify:track:4uLU6hMCjMI75M1A2tKUQC")).toBe("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC");
	expect(spotifyLink("spotify:playlist:abc")).toBe("https://open.spotify.com/playlist/abc");
	for (const uri of ["", "blob:abc", "spotify:collection:tracks", "spotify:track:", "spotify:track:a/../b"]) expect(spotifyLink(uri)).toBeNull();
});
