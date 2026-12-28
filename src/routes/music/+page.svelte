<script lang="ts">
	import { toast } from "svelte-sonner";
	import FolderOpen from "@lucide/svelte/icons/folder-open";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import RefreshCw from "@lucide/svelte/icons/refresh-cw";
	import Volume2 from "@lucide/svelte/icons/volume-2";
	import { errorText } from "$lib/api";
	import Artwork from "$lib/components/Artwork.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import LongList from "$lib/components/LongList.svelte";
	import PlayAll from "$lib/components/PlayAll.svelte";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { formatTime } from "$lib/lrc";
	import { filterSongs, MUSIC_URI, myMusic } from "$lib/music.svelte";
	import { player } from "$lib/player.svelte";
	import { songFacts } from "$lib/songFacts";
	import { TrackSet } from "$lib/trackSet.svelte";
	import type { Track } from "$lib/types";

	let wanted = $state("");
	const shown = $derived(filterSongs(myMusic.songs, wanted));
	const set = new TrackSet(() => ({ uri: MUSIC_URI, tracks: shown }));
	const current = (track: Track) => set.current && player.now?.track.uri === track.uri;
	const playing = (track: Track) => current(track) && set.playing;

	const run = (work: Promise<unknown>) => void work.catch((error) => toast.error(errorText(error)));
	const play = (track: Track, i: number) =>
		current(track) ? player.send({ action: "toggle" }) : void player.playList(MUSIC_URI, shown, i);
</script>

<h1 class="text-2xl font-bold tracking-tight @sm:text-3xl">Your music</h1>
{#if myMusic.folder !== null}
	<p class="text-muted-foreground mt-1 text-sm">{[myMusic.folder, ...songFacts(myMusic.songs)].join(" · ")}</p>
	{#if myMusic.songs.length}
		<PlayAll {set} name="your music">
			<Input type="search" bind:value={wanted} placeholder="Find a song" aria-label="Find a song in your music" class="w-44" />
			<IconButton label="Look for new songs" disabled={myMusic.loading} onclick={() => run(myMusic.load())}><RefreshCw class={myMusic.loading ? "animate-spin" : ""} /></IconButton>
			<IconButton label="Choose another folder" disabled={myMusic.loading} onclick={() => run(myMusic.choose())}><FolderOpen /></IconButton>
		</PlayAll>
		<LongList items={shown} height={56}>
			{#snippet row(track, i)}
				<li class="group hover:bg-accent focus-within:bg-accent relative flex h-14 items-center gap-3 rounded-lg p-2 text-sm transition-colors duration-200">
					<button class="focus-visible:ring-ring/50 absolute inset-0 rounded-lg outline-none focus-visible:ring-3"
						aria-current={current(track) ? "true" : undefined}
						aria-label="{playing(track) ? 'Pause' : 'Play'} {track.title} by {track.artist}"
						onclick={() => play(track, i)}></button>
					<span class="text-muted-foreground pointer-events-none relative hidden w-8 shrink-0 place-items-center tabular-nums @sm:grid">
						{#if playing(track)}<Volume2 class="text-primary size-4 group-hover:hidden" /><Pause class="hidden size-4 group-hover:block" />
						{:else}<span class="group-hover:hidden">{i + 1}</span><Play class="hidden size-4 group-hover:block" />{/if}
					</span>
					<Artwork small src={track.artwork} class="pointer-events-none size-10" />
					<span class="pointer-events-none relative min-w-0 flex-1">
						<span class="block truncate font-medium {current(track) ? 'text-primary' : ''}">{track.title}</span>
						<span class="text-muted-foreground block truncate">{track.artist}</span>
					</span>
					<span class="text-muted-foreground pointer-events-none relative hidden w-1/4 truncate @xl:block @3xl:w-1/3">{track.album}</span>
					<span class="text-muted-foreground pointer-events-none relative hidden w-10 shrink-0 text-right tabular-nums @xs:block">{track.durationMs ? formatTime(track.durationMs) : ""}</span>
					<span class="relative"><QueueActions {track} /></span>
				</li>
			{/snippet}
		</LongList>
		{#if !shown.length}<p class="text-muted-foreground text-sm">Nothing here matches “{wanted}”.</p>{/if}
	{:else}
		<p class="text-muted-foreground mt-6 max-w-md text-sm text-pretty">There are no songs in this folder yet. Put some in, then press Look again. MP3, M4A, FLAC, WAV and AIFF all work.</p>
		<div class="mt-4 flex flex-wrap gap-2">
			<Button disabled={myMusic.loading} onclick={() => run(myMusic.load())}>Look again</Button>
			<Button variant="secondary" disabled={myMusic.loading} onclick={() => run(myMusic.choose())}>Choose another folder</Button>
		</div>
	{/if}
{:else}
	<p class="text-muted-foreground mt-3 max-w-md text-sm text-pretty">Pick the folder where you keep songs you’ve bought or downloaded. They play without internet and never use a Spotify unlock, and the equalizer works on them.</p>
	<Button class="mt-5 gap-2 px-4" disabled={myMusic.loading} onclick={() => run(myMusic.choose())}><FolderOpen class="size-4" />Choose a folder</Button>
{/if}
