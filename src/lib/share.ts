import { toast } from "svelte-sonner";
import { spotifyLink } from "./spotifyLink";

export async function copyLink(uri: string, name: string) {
	const link = spotifyLink(uri);
	if (!link) return;
	try {
		await navigator.clipboard.writeText(link);
		toast.success("Link copied", { id: "marble-link", description: name, duration: 2200 });
	} catch {
		toast.error("Marble couldn’t copy the link.", { id: "marble-link" });
	}
}
