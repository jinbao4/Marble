/** Keeps the last few answers, and asks once when the same thing is wanted twice. Failures aren't kept. */
export function remember<T>(keep: number) {
	const found = new Map<string, Promise<T>>();
	return (key: string, load: () => Promise<T>): Promise<T> => {
		const known = found.get(key);
		if (known) return known;
		const request = load();
		found.set(key, request);
		if (found.size > keep) found.delete(found.keys().next().value!);
		request.catch(() => {
			if (found.get(key) === request) found.delete(key);
		});
		return request;
	};
}
