<script lang="ts">
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import Artwork from "$lib/components/Artwork.svelte";
	import DownloadButton from "$lib/components/DownloadButton.svelte";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import { downloads, size } from "$lib/downloads.svelte";
	import { playEpisode } from "$lib/episodePlaces";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";

	const total = $derived(downloads.saved.reduce((sum, { bytes }) => sum + bytes, 0));
	const current = ({ uri }: Track) => player.now?.track.uri === uri;
	const playing = (episode: Track) => current(episode) && (player.now?.playing || player.buffering);
	const minutes = (ms: number) => (ms ? `${Math.ceil(ms / 60000)} min` : "");
</script>

<h1 class="text-2xl font-bold tracking-tight @sm:text-3xl">Downloads</h1>
{#if downloads.saved.length}
	<p class="text-muted-foreground mt-1 text-sm">{downloads.saved.length} {downloads.saved.length === 1 ? "episode" : "episodes"} · {size(total)}. These play without internet.</p>
	<ol class="mt-4">
		{#each downloads.saved as episode, i (episode.uri)}
			<li class="hover:bg-accent flex items-center gap-1 rounded-xl p-2">
				<button class="group flex min-w-0 flex-1 items-center gap-3 text-left" aria-label={`${playing(episode) ? "Pause" : "Play"} ${episode.title}`} onclick={() => playEpisode(player, "", downloads.saved, i)}>
					<Artwork src={episode.artwork} class="size-12 rounded-lg @sm:size-14" />
					<span class="min-w-0 flex-1">
						<span class="line-clamp-2 text-sm font-medium {current(episode) ? 'text-primary' : ''}">{episode.title}</span>
						<span class="text-muted-foreground mt-1 block truncate text-xs">{[episode.album, minutes(episode.durationMs), size(episode.bytes)].filter(Boolean).join(" · ")}</span>
					</span>
					{#if playing(episode)}<Pause class="text-primary mx-2 hidden size-4 shrink-0 fill-current @sm:block" />
					{:else}<Play class="text-muted-foreground group-hover:text-foreground mx-2 hidden size-4 shrink-0 fill-current @sm:block" />{/if}
				</button>
				<DownloadButton {episode} />
				<QueueActions track={episode} />
			</li>
		{/each}
	</ol>
{:else}
	<p class="text-muted-foreground mt-6 text-sm">Open a podcast and press the arrow next to an episode to keep it here for when you’re offline.</p>
{/if}
