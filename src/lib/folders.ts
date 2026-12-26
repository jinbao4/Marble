import type { Link, Playlist } from "./types";

const OPEN = "ssc:open-folders";

export type LibraryRow =
	| { kind: "playlist"; uri: string; depth: number; playlist: Playlist }
	| { kind: "folder"; uri: string; depth: number; name: string; open: boolean; playlists: Playlist[] };

/** The library as a list of rows, with each folder where its first playlist would be. */
export function libraryRows(library: Playlist[], open: ReadonlySet<string>): LibraryRow[] {
	type Folder = Link & { children: (Folder | Playlist)[]; playlists: Playlist[] };
	const top: (Folder | Playlist)[] = [];
	const folders = new Map<string, Folder>();
	for (const playlist of library) {
		let level = top;
		for (const { uri, name } of playlist.folders ?? []) {
			let folder = folders.get(uri);
			if (!folder) {
				folder = { uri, name, children: [], playlists: [] };
				folders.set(uri, folder);
				level.push(folder);
			}
			folder.playlists.push(playlist);
			level = folder.children;
		}
		level.push(playlist);
	}
	const rows: LibraryRow[] = [];
	const show = (items: (Folder | Playlist)[], depth: number) => {
		for (const item of items) {
			if ("children" in item) {
				const isOpen = open.has(item.uri);
				rows.push({ kind: "folder", uri: item.uri, depth, name: item.name, open: isOpen, playlists: item.playlists });
				if (isOpen) show(item.children, depth + 1);
			} else rows.push({ kind: "playlist", uri: item.uri, depth, playlist: item });
		}
	};
	show(top, 0);
	return rows;
}

export function savedOpenFolders(): Set<string> {
	try {
		const saved = JSON.parse(localStorage.getItem(OPEN) ?? "[]");
		return new Set(Array.isArray(saved) ? saved.filter((uri) => typeof uri === "string") : []);
	} catch {
		return new Set();
	}
}

export function toggleFolder(open: ReadonlySet<string>, uri: string): Set<string> {
	const next = new Set(open);
	if (!next.delete(uri)) next.add(uri);
	try { localStorage.setItem(OPEN, JSON.stringify([...next])); } catch { /* Folders start closed next time. */ }
	return next;
}
