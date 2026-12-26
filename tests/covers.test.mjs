import { expect, test } from "bun:test";
import { smallCover } from "../src/lib/covers.ts";

test("lists use Spotify's smallest cover, and leave other pictures alone", () => {
	expect(smallCover("https://i.scdn.co/image/ab67616d00001e02abc")).toBe("https://i.scdn.co/image/ab67616d00004851abc");
	// The covers inside a playlist's collage keep their names. Only the collage's size changes.
	expect(smallCover("https://mosaic.scdn.co/300/ab67616d00001e02aab67616d00001e02b")).toBe("https://mosaic.scdn.co/60/ab67616d00001e02aab67616d00001e02b");
	for (const other of ["https://image-cdn-fa.spotifycdn.com/image/ab67706c0000d72c1", "/liked-songs.svg"]) expect(smallCover(other)).toBe(other);
});
