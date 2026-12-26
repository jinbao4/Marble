import { expect, test } from "bun:test";
import { mainColour, readable } from "../src/lib/accent.ts";
import { contrast } from "../src/lib/theme.ts";

const cover = (...parts) => parts.flatMap(([rgb, count]) => Array.from({ length: count }, () => [...rgb, 255]).flat());

test("picks the colour that stands out, not the one that covers the most", () => {
	const [r, g, b] = mainColour(cover([[18, 18, 40], 900], [[220, 40, 50], 124])).match(/\w\w/g).map((hex) => parseInt(hex, 16));
	expect(r).toBeGreaterThan(180);
	expect(Math.max(g, b)).toBeLessThan(80);
	// Reds sit on both ends of the colour wheel.
	expect(mainColour(cover([[220, 20, 40], 500], [[220, 40, 20], 500]))).toMatch(/^#dc/);
});

test("a grey cover has no colour of its own", () => {
	expect(mainColour(cover([[0, 0, 0], 500], [[200, 200, 200], 500]))).toBeNull();
	expect(mainColour(cover([[90, 90, 90], 1022], [[255, 0, 0], 2]))).toBeNull();
});

test("the colour is always easy to see on the theme behind it", () => {
	for (const background of ["#121212", "#ffffff", "#eff1f5", "#282a36"])
		for (const colour of ["#000080", "#ffff00", "#dc2832", "#101010", "#fefefe"])
			expect(contrast(readable(colour, background), background)).toBeGreaterThanOrEqual(5);
	expect(readable("#1ed760", "#121212")).toBe("#1ed760");
});
