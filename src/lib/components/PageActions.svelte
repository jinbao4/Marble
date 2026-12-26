<script lang="ts">
	import Link from "@lucide/svelte/icons/link";
	import Radio from "@lucide/svelte/icons/radio";
	import FollowButton from "$lib/components/FollowButton.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { ready } from "$lib/ready";
	import { copyLink } from "$lib/share";
	import { spotifyLink } from "$lib/spotifyLink";

	/** The small buttons beside a page's play button. */
	let { uri, name }: { uri: string; name: string } = $props();
	const artist = $derived(uri.startsWith("spotify:artist:"));
</script>

{#if artist && ready("follow")}<FollowButton {uri} {name} />{/if}
{#if artist && ready("radio")}
	<IconButton label="Artist radio" size="icon-lg" href={`/radio?uri=${encodeURIComponent(uri)}`}><Radio class="size-5" /></IconButton>
{/if}
{#if spotifyLink(uri)}
	<IconButton label="Copy link" size="icon-lg" onclick={() => void copyLink(uri, name)}><Link class="size-5" /></IconButton>
{/if}
