<script lang="ts">
	import { untrack } from "svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import { playlistsWith } from "$lib/finder";
	import { player } from "$lib/player.svelte";
	import { songIndex } from "$lib/songIndex.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import type { Track } from "$lib/types";

	/** The covers of your playlists that have this song. */
	let { track }: { track: Track } = $props();

	const SHOWN = 6;
	const found = $derived(playlistsWith(songIndex.lists, track));

	// The same slow read that Quick Find does. Playlists read in the last few hours aren't asked for again.
	$effect(() => {
		const account = spotifyData.profile?.account;
		const library = spotifyData.library;
		if (account && player.signedIn) untrack(() => void songIndex.open(account, library));
	});
</script>

{#if found.length}
	<div class="mt-4 flex items-center gap-3">
		<ul class="flex -space-x-2" aria-label="Playlists with this song">
			{#each found.slice(0, SHOWN) as playlist (playlist.uri)}
				<li class="transition-transform duration-200 hover:z-10 hover:-translate-y-0.5">
					<Tooltip.Root>
						<Tooltip.Trigger>
							{#snippet child({ props })}
								<a {...props} href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`} aria-label={playlist.name}
									class="focus-visible:ring-ring/50 block rounded-md shadow-md outline-none focus-visible:ring-3">
									<Artwork small src={playlist.image} class="size-8" />
								</a>
							{/snippet}
						</Tooltip.Trigger>
						<Tooltip.Content sideOffset={6}>{playlist.name}</Tooltip.Content>
					</Tooltip.Root>
				</li>
			{/each}
		</ul>
		<p class="text-muted-foreground min-w-0 truncate text-xs">In {found.length} {found.length === 1 ? "playlist" : "playlists"}</p>
	</div>
{/if}
