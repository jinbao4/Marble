<script lang="ts">
	import { toast } from "svelte-sonner";
	import { errorText, following, setFollowing } from "$lib/api";
	import { Button } from "$lib/components/ui/button";

	let { uri, name }: { uri: string; name: string } = $props();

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
		busy = true;
		try {
			await setFollowing(artist, follow);
			if (artist === uri) on = follow;
			toast.success(follow ? `Following ${name}` : `Unfollowed ${name}`, { id: "marble-follow", duration: 2200 });
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			busy = false;
		}
	}
</script>

{#if on !== null}
	<Button variant={on ? "secondary" : "outline"} class="mr-1 h-9 min-w-24 px-4" disabled={busy} aria-pressed={on} onclick={change}>
		{on ? "Following" : "Follow"}
	</Button>
{/if}
