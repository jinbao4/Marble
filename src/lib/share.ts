import { toast } from "svelte-sonner";
import { spotifyLink } from "./spotifyLink";

export async function copyText(text: string, done = "Copied", description?: string) {
	try {
		await navigator.clipboard.writeText(text);
		toast.success(done, { id: "marble-copy", description, duration: 2200 });
	} catch {
		toast.error("Marble couldn’t copy that.", { id: "marble-copy" });
	}
}

export async function copyLink(uri: string, name?: string) {
	const link = spotifyLink(uri);
	if (link) await copyText(link, "Link copied", name);
}
