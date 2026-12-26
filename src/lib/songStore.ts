import type { SongList } from "./finder";

// The songs in your playlists, kept on this device so Quick Find is instant next time.
// It's only a copy, so any problem with it just means reading from Spotify again.
const NAME = "marble-songs";
const STORE = "lists";
export type SavedList = SongList & { account: string; uri: string; at: number };

function run<T>(mode: IDBTransactionMode, work: (store: IDBObjectStore) => IDBRequest<T>): Promise<T | undefined> {
	return new Promise((done) => {
		try {
			const opening = indexedDB.open(NAME, 1);
			opening.onupgradeneeded = () => opening.result.createObjectStore(STORE, { keyPath: "uri" });
			opening.onerror = () => done(undefined);
			opening.onsuccess = () => {
				const db = opening.result;
				const finish = (value?: T) => {
					db.close();
					done(value);
				};
				try {
					const transaction = db.transaction(STORE, mode);
					const request = work(transaction.objectStore(STORE));
					transaction.oncomplete = () => finish(request.result);
					transaction.onerror = transaction.onabort = () => finish();
				} catch {
					finish();
				}
			};
		} catch {
			done(undefined);
		}
	});
}

export const songStore = {
	async load(account: string): Promise<SavedList[]> {
		const saved = await run<SavedList[]>("readonly", (store) => store.getAll());
		return (saved ?? []).filter((list) => list?.account === account && Array.isArray(list.tracks) && !!list.playlist);
	},
	get: (uri: string) => run<SavedList | undefined>("readonly", (store) => store.get(uri)),
	save: (list: SavedList) => run("readwrite", (store) => store.put(list)),
	clear: () => run("readwrite", (store) => store.clear()),
};
