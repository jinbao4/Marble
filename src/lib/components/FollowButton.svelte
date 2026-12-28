<script lang="ts">
	import { toast } from "svelte-sonner";
	import { errorText, following, setFollowing } from "$lib/api";
	import { Button } from "$lib/components/ui/button";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import type { Album, Artist } from "$lib/types";

	/** Follows an artist or podcast, or saves an album. `item` puts it in the library list right away. */
	let { uri, name, item }: { uri: string; name: string; item?: Album | Artist } = $props();
	const album = $derived(uri.startsWith("spotify:album:"));

	// Unknown until Spotify answers, so it never offers to follow someone twice.
	let on = $state<boolean | null>(null);
	let busy = $state(false);

	$effect(() => {
		on = null;
		let current = true;
		following(uri).then((value) => { if (current) on = value; }, () => { /* The button stays away. */ });
		return () => (current = false);
	});

	async function change() {
		const artist = uri;
		const follow = !on;
		const kept = item;
		const isAlbum = album;
		busy = true;
		try {
			await setFollowing(artist, follow);
			if (artist === uri) on = follow;
			if (kept) spotifyData.keep(kept, follow);
			const did = isAlbum ? (follow ? "Saved" : "Removed") : follow ? "Following" : "Unfollowed";
			toast.success(`${did} ${name}`, { id: "marble-follow", duration: 2200 });
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			busy = false;
		}
	}
</script>

{#if on !== null}
	<Button variant={on ? "secondary" : "outline"} class="mr-1 h-9 min-w-24 px-4" disabled={busy} aria-pressed={on} onclick={change}>
		{album ? (on ? "Saved" : "Save") : on ? "Following" : "Follow"}
	</Button>
{/if}
