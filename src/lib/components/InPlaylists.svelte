<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import type { Playlist } from "$lib/types";

	/** Small covers of the playlists a song is in, for a row in a list. */
	let { playlists }: { playlists: Playlist[] } = $props();

	const SHOWN = 4;
</script>

<span class="flex items-center -space-x-1.5">
	{#each playlists.slice(0, SHOWN) as playlist (playlist.uri)}
		<Tooltip.Root>
			<Tooltip.Trigger>
				{#snippet child({ props })}
					<a {...props} href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`} aria-label={`Also in ${playlist.name}`}
						class="focus-visible:ring-ring/50 pointer-events-auto relative block rounded-md shadow-md transition-transform duration-200 outline-none hover:z-10 hover:-translate-y-0.5 focus-visible:ring-3">
						<Artwork small src={playlist.image} class="size-7" />
					</a>
				{/snippet}
			</Tooltip.Trigger>
			<Tooltip.Content sideOffset={6}>{playlist.name}</Tooltip.Content>
		</Tooltip.Root>
	{/each}
	{#if playlists.length > SHOWN}<span class="pl-3 text-xs tabular-nums">+{playlists.length - SHOWN}</span>{/if}
</span>
