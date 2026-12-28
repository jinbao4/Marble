import { mixed } from "./mixed";
import type { Track } from "./types";

/** Marks the DJ's queue, so Marble knows when its set is on. */
export const DJ_URI = "marble:dj";
/** Songs in a row before the DJ changes direction. */
const LONG = 4;
const MOST = 6;

/** A few songs that belong together, and what the DJ says before them. */
export type Block = { name: string; line: string; tracks: Track[] };
export type Sources = {
	/** Newest first */
	liked: Track[];
	recent: Track[];
	mixes: { name: string; tracks: Track[] }[];
};

type Crate = { name: string; says: string[]; tracks: Track[] };

const artistOf = (track: Track) => track.artist.split(", ")[0].trim();

/** A title as you'd say it, without "(feat. …)" or "- 2011 Remaster". */
export function spoken(title: string): string {
	const short = title.replace(/\s*[([].*?[)\]]/g, "").replace(/\s+-\s+.*$/, "").trim();
	return short || title;
}

/** Up to four songs nobody has heard in this set yet, with no artist more than twice. */
function pick(tracks: Track[], used: Set<string>, random: () => number) {
	const artists = new Map<string, number>();
	const picked: Track[] = [];
	for (const track of mixed([tracks], random)) {
		const times = artists.get(artistOf(track)) ?? 0;
		if (used.has(track.uri) || times > 1) continue;
		artists.set(artistOf(track), times + 1);
		picked.push(track);
		if (picked.length === LONG) break;
	}
	return picked;
}

/** Plans about an hour of music from what you already listen to. */
export function planSet({ liked, recent, mixes }: Sources, skip: (track: Track) => boolean = () => false, random = Math.random): Block[] {
	const half = Math.floor(liked.length / 2);
	// With only a few liked songs, new and old ones are the same songs.
	const many = liked.length >= 40;
	const likes: Crate[] = many
		? [
			{ name: "New in your likes", says: ["Here’s something you liked not long ago.", "These are fresh in your likes."], tracks: liked.slice(0, 30) },
			{ name: "From a while back", says: ["Let’s go back a bit. You liked these a while ago.", "Remember these? They’re from further back in your likes."], tracks: liked.slice(half) },
		]
		: [{ name: "From your likes", says: ["These are from your likes."], tracks: liked }];
	const fromMixes = mixes.map(({ name, tracks }): Crate => ({ name, says: [`Time for something from ${name}.`, `Switching it up with ${name}.`], tracks }));
	const lately: Crate = { name: "On lately", says: ["You’ve had these on lately, so let’s keep them going."], tracks: recent };
	const crates = [likes[0], fromMixes[0], likes[1], fromMixes[1], lately, ...fromMixes.slice(2)].filter((crate) => !!crate);

	const used = new Set<string>();
	const blocks: Block[] = [];
	for (const { name, says, tracks } of crates) {
		if (blocks.length === MOST) break;
		const picked = pick(tracks.filter((track) => track.uri.startsWith("spotify:track:") && !skip(track)), used, random);
		if (picked.length < 2) continue;
		for (const track of picked) used.add(track.uri);
		const why = says[Math.floor(random() * says.length)];
		const first = `First up, ${spoken(picked[0].title)} by ${artistOf(picked[0])}.`;
		blocks.push({ name, tracks: picked, line: `${blocks.length ? "" : "Hey, it’s your Marble DJ. "}${why} ${first}` });
	}
	return blocks;
}

type Voice = Pick<SpeechSynthesisVoice, "name" | "lang" | "localService" | "default">;

/** The nicest English voice on this computer. macOS names its better ones Premium and Enhanced. */
export function bestVoice<T extends Voice>(voices: readonly T[]): T | undefined {
	const score = ({ name, lang, default: usual }: Voice) =>
		(/premium/i.test(name) ? 8 : /enhanced/i.test(name) ? 4 : 0) + (/^(ava|zoe|samantha|daniel|serena|karen)\b/i.test(name) ? 2 : 0) + (usual ? 1 : 0) + (/^en[-_](us|gb)/i.test(lang) ? 0.5 : 0);
	// Only voices that work here. The others would send what's said to a server.
	return voices.filter(({ lang, localService }) => localService && /^en/i.test(lang)).sort((a, b) => score(b) - score(a))[0];
}
