<script lang="ts">
	import Ban from "@lucide/svelte/icons/ban";
	import Radio from "@lucide/svelte/icons/radio";
	import FollowButton from "$lib/components/FollowButton.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { blocks } from "$lib/blocks.svelte";
	import { neverPlay } from "$lib/neverPlay";
	import { ready } from "$lib/ready";

	let { uri, name }: { uri: string; name: string } = $props();
	const artist = $derived(uri.startsWith("spotify:artist:"));
	const blocked = $derived(blocks.blocked(uri));
</script>

{#if artist && ready("follow")}<FollowButton {uri} {name} />{/if}
{#if artist && ready("radio")}
	<IconButton label="Artist radio" size="icon-lg" href={`/radio?uri=${encodeURIComponent(uri)}`}><Radio class="size-5" /></IconButton>
{/if}
{#if artist}
	<IconButton label={blocked ? `Play ${name} again` : `Never play ${name}`} size="icon-lg" aria-pressed={blocked} onclick={() => neverPlay({ uri, name }, !blocked)}><Ban class="size-5" /></IconButton>
{/if}
