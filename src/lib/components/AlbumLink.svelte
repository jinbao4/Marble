<script lang="ts">
	import type { Track } from "$lib/types";

	let { track, text }: { track: Track; text: string } = $props();
</script>

{#if track.albumUri}
	<a
		href={`/album?uri=${encodeURIComponent(track.albumUri)}`}
		class="pointer-events-auto relative outline-none hover:underline focus-visible:underline">{text}</a
	>
{:else}
	{text}
{/if}
