import { expect, test } from "bun:test";
import { bands, needsLimit, presetNames, presets, RANGE, readSound, softClip } from "../src/lib/equalizer.ts";

test("every preset has a level for each bar, inside the range", () => {
	for (const sound of Object.values(presets)) {
		expect(sound.bands).toHaveLength(bands.length);
		expect(readSound(sound)).toEqual(sound);
	}
	expect(presetNames.at(-1)).toBe("Custom");
	expect(needsLimit(presets.Off)).toBe(false);
	expect(needsLimit(presets["Super loud bass"])).toBe(true);
	expect(needsLimit({ bands: bands.map(() => -3), boost: 0 })).toBe(false);
});

test("broken saved bars go back to the middle", () => {
	const flat = { bands: bands.map(() => 0), boost: 0 };
	for (const saved of [null, undefined, "loud", {}, { bands: "x", boost: "9" }, { bands: [NaN, null, "5"], boost: Infinity }]) expect(readSound(saved)).toEqual(flat);
	expect(readSound({ bands: [99, -99, 3.4], boost: -5 })).toEqual({ bands: [RANGE, -RANGE, 3, 0, 0, 0, 0], boost: 0 });
});

test("rounding off peaks leaves the rest of the song alone", () => {
	const curve = softClip(201);
	expect(curve[100]).toBeCloseTo(0);
	expect(curve[150]).toBeCloseTo(0.5);
	expect(curve[200]).toBeLessThan(1);
	expect(curve[0]).toBeCloseTo(-curve[200]);
	for (let i = 1; i < curve.length; i++) expect(curve[i]).toBeGreaterThan(curve[i - 1]);
});
