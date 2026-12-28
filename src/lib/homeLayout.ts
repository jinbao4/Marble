/** The parts of Home below the greeting, in their usual order. */
export const homeParts = [
	{ id: "playlists", name: "Your top playlists" },
	{ id: "dj", name: "DJ" },
	{ id: "mixes", name: "Made for you" },
	{ id: "releases", name: "New from artists you follow" },
	{ id: "songs", name: "Songs for you" },
	{ id: "recent", name: "Recently played" },
	{ id: "more", name: "More of your playlists" },
] as const;

export type HomePart = (typeof homeParts)[number]["id"];
export type HomeLayout = { order: HomePart[]; hidden: HomePart[] };

const all = homeParts.map(({ id }) => id);

/** A saved layout, made whole: parts it doesn't know yet go where they usually are. */
export function readLayout(saved: unknown, showMixes = true): HomeLayout {
	const { order, hidden } = (saved ?? {}) as { order?: unknown; hidden?: unknown };
	const known = (list: unknown): HomePart[] => Array.isArray(list) ? [...new Set(list)].filter((id): id is HomePart => all.includes(id)) : [];
	const next = known(order);
	all.forEach((id, i) => {
		if (next.includes(id)) return;
		const before = all.slice(0, i).findLast((other) => next.includes(other));
		next.splice(before ? next.indexOf(before) + 1 : 0, 0, id);
	});
	return { order: next, hidden: saved ? known(hidden) : showMixes ? [] : ["mixes", "songs"] };
}
