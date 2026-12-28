<script lang="ts">
	import Ban from "@lucide/svelte/icons/ban";
	import Pencil from "@lucide/svelte/icons/pencil";
	import Radio from "@lucide/svelte/icons/radio";
	import FollowButton from "$lib/components/FollowButton.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { blocks } from "$lib/blocks.svelte";
	import { neverPlay } from "$lib/neverPlay";
	import { ready } from "$lib/ready";

	import { ui } from "$lib/ui.svelte";
	import type { Album, Artist, Playlist } from "$lib/types";

	let { uri, name, item, playlist }: { uri: string; name: string; item?: Album | Artist; playlist?: Playlist } = $props();
	const savable = $derived(/^spotify:(artist|album|show):/.test(uri));
	const artist = $derived(uri.startsWith("spotify:artist:"));
	const blocked = $derived(blocks.blocked(uri));
</script>

{#if savable && ready("follow")}<FollowButton {uri} {name} {item} />{/if}
{#if playlist?.editable}
	<IconButton label="Rename playlist" size="icon-lg" onclick={() => (ui.playlistDialog = { rename: playlist })}><Pencil class="size-4.5" /></IconButton>
{/if}
{#if artist && ready("radio")}
	<IconButton label="Artist radio" size="icon-lg" href={`/radio?uri=${encodeURIComponent(uri)}`}><Radio class="size-5" /></IconButton>
{/if}
{#if artist}
	<IconButton label={blocked ? `Play ${name} again` : `Never play ${name}`} size="icon-lg" aria-pressed={blocked} onclick={() => neverPlay({ uri, name }, !blocked)}><Ban class="size-5" /></IconButton>
{/if}
