<script lang="ts">
	import { untrack, type Snippet } from "svelte";
	import { toast } from "svelte-sonner";
	import ChevronRight from "@lucide/svelte/icons/chevron-right";
	import Disc3 from "@lucide/svelte/icons/disc-3";
	import LoaderCircle from "@lucide/svelte/icons/loader-circle";
	import Play from "@lucide/svelte/icons/play";
	import SkipForward from "@lucide/svelte/icons/skip-forward";
	import Artwork from "$lib/components/Artwork.svelte";
	import AlbumTile from "$lib/components/AlbumTile.svelte";
	import HomeEditor from "$lib/components/HomeEditor.svelte";
	import OneLine from "$lib/components/OneLine.svelte";
	import PlaylistCard from "$lib/components/PlaylistCard.svelte";
	import PlaylistTile from "$lib/components/PlaylistTile.svelte";
	import SongCard from "$lib/components/SongCard.svelte";
	import RecentCard from "$lib/components/RecentCard.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { errorText } from "$lib/api";
	import { dj } from "$lib/dj.svelte";
	import { nextGreeting } from "$lib/greeting";
	import { home } from "$lib/home.svelte";
	import type { HomePart } from "$lib/homeLayout";
	import { releases } from "$lib/releases.svelte";
	import { card } from "$lib/look";
	import { player } from "$lib/player.svelte";
	import { playlistPlays } from "$lib/playlistPlays";
	import { recents } from "$lib/recents.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";

	const greeting = nextGreeting();

	// Most played first. Worked out when Home opens, so nothing moves while you're looking at it.
	const mostPlayed = playlistPlays.ranking();
	const playlists = $derived(mostPlayed(spotifyData.library));

	const recent = $derived(
		spotifyData.recentlyPlayed.length ? spotifyData.recentlyPlayed : recents.entries,
	);
	const djLabel = $derived(dj.on ? (dj.next ? "Change it up" : "New set") : "Start");
	function pressDj() {
		void (dj.on ? dj.changeItUp() : dj.start())?.catch((error: unknown) => toast.error(errorText(error)));
	}
	function playSong(index: number) {
		void player.playList("", spotifyData.songs, index);
	}

	let width = $state(0);
	// The shortcuts at the top fill whole lines. The rest go under "More of your playlists".
	const shortcuts = $derived(width >= 696 ? 8 : width >= 344 ? 6 : 4);
	const rest = $derived(home.shown.includes("playlists") ? playlists.slice(shortcuts) : playlists);
	const section = "mt-8 @3xl:mt-10";
	const parts: Record<HomePart, Snippet> = { playlists: top, dj: djCard, mixes, releases: fresh, songs, recent: played, more };

	$effect(() => {
		if (player.signedIn && spotifyData.profile?.account && home.shown.includes("releases")) untrack(() => void releases.load());
	});
</script>

<div bind:clientWidth={width} class="-mx-3"></div>

<h1 class="text-2xl font-extrabold tracking-tight @sm:text-3xl @3xl:text-4xl">{greeting}</h1>

{#snippet heading(title: string)}<h2 class="mb-3 text-xl font-bold tracking-tight">{title}</h2>{/snippet}

{#snippet top()}
	{#if playlists.length}
		<div class="mt-5 grid grid-cols-1 gap-2 @xs:grid-cols-2 @lg:grid-cols-3 @2xl:grid-cols-4">
			{#each playlists.slice(0, shortcuts) as playlist (playlist.uri)}
				<a
					href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`}
					data-card
					class="{card} focus-visible:ring-ring/50 flex min-w-0 items-center gap-3 overflow-hidden rounded-lg pr-3 outline-none focus-visible:ring-3"
				>
					<Artwork src={playlist.image} class="size-14 rounded-none" />
					<span class="line-clamp-2 text-sm leading-tight font-medium wrap-anywhere {player.playlistUri === playlist.uri ? 'text-primary' : ''}">{playlist.name}</span>
				</a>
			{/each}
		</div>
	{/if}
{/snippet}

{#snippet djCard()}
	{#if player.signedIn}
		<section class={section} aria-label="DJ">
			<div data-card class="from-primary/25 to-foreground/[0.07] flex items-center gap-3 rounded-xl bg-gradient-to-r p-3 @lg:gap-4 @lg:p-4">
				<span class="bg-primary text-primary-foreground grid size-11 shrink-0 place-items-center rounded-full @lg:size-14"><Disc3 class="size-6 @lg:size-7 {dj.on && player.now?.playing ? 'motion-safe:animate-[spin_4s_linear_infinite]' : ''}" /></span>
				<div class="min-w-0 flex-1">
					<h2 class="truncate text-lg leading-tight font-bold tracking-tight">{dj.block?.name ?? "DJ"}</h2>
					<p class="text-muted-foreground mt-0.5 line-clamp-2 text-sm">{dj.on ? (dj.next ? `Next: ${dj.next.name}` : "Last songs of this set") : "Your likes and mixes, with a voice in between."}</p>
				</div>
				<Button class="shrink-0 gap-2 px-3 @lg:px-4" aria-label={djLabel} title={djLabel} disabled={dj.loading} onclick={pressDj}>
					{#if dj.loading}<LoaderCircle class="size-4 animate-spin" />{:else if dj.on}<SkipForward class="size-4 fill-current" />{:else}<Play class="size-4 fill-current" />{/if}
					<span class="hidden @lg:inline">{djLabel}</span>
				</Button>
			</div>
		</section>
	{/if}
{/snippet}

{#snippet mixes()}
	{#if spotifyData.mixesError}
		<div class="text-muted-foreground mt-8 flex items-center gap-4 text-sm">
			<p role="status">Couldn’t load Daily Mixes. {spotifyData.mixesError}</p>
			<Button variant="secondary" onclick={() => spotifyData.refresh()}>Retry</Button>
		</div>
	{/if}
	{#if spotifyData.dailyMixes.length || spotifyData.loading}
		<section class={section}>
			{@render heading("Made for you")}
			<div class="grid grid-cols-3 gap-3 @2xl:grid-cols-6 @3xl:gap-4">
				{#each spotifyData.dailyMixes as playlist (playlist.uri)}
					<PlaylistCard {playlist} />
				{:else}
					{#each { length: 6 }, i (i)}<Skeleton class="aspect-square rounded-lg" />{/each}
				{/each}
			</div>
		</section>
	{/if}
{/snippet}

{#snippet fresh()}
	{#if releases.list.length}
		<section class={section}>
			<h2 class="mb-1 text-xl font-bold tracking-tight">New from artists you follow</h2>
			<OneLine items={releases.list}>{#snippet tile(album)}<AlbumTile {album} by />{/snippet}</OneLine>
		</section>
	{/if}
{/snippet}

{#snippet songs()}
	{#if spotifyData.songs.length}
		<section class={section}>
			{@render heading("Songs for you")}
			<div class="grid grid-cols-1 gap-2 @lg:grid-cols-2 @3xl:grid-cols-3 @6xl:grid-cols-4">
				{#each spotifyData.songs as track, i (track.uri)}
					<SongCard {track} onclick={() => playSong(i)} />
				{/each}
			</div>
		</section>
	{/if}
{/snippet}

{#snippet played()}
	<section class={section}>
		{#if recent.length}
			<h2 class="mb-1 text-xl font-bold tracking-tight">
				<a href="/recent" class="group focus-visible:ring-ring/50 inline-flex items-center gap-1 rounded-md outline-none focus-visible:ring-3">
					Recently played
					<ChevronRight class="text-muted-foreground group-hover:text-foreground size-5 transition duration-200 group-hover:translate-x-0.5" />
				</a>
			</h2>
			<OneLine items={recent}>{#snippet tile(entry)}<RecentCard {entry} />{/snippet}</OneLine>
		{:else}
			{@render heading("Recently played")}
			<p class="text-muted-foreground text-sm">
				{#if player.signedIn}
					Search for a song and play it. It’ll show up here.
				{:else}
					Sign in to Spotify at the top right to get started.
				{/if}
			</p>
		{/if}
	</section>
{/snippet}

{#snippet more()}
	{#if rest.length}
		<section class={section}>
			<h2 class="mb-1 text-xl font-bold tracking-tight">More of your playlists</h2>
			<OneLine items={rest} lines={2}>{#snippet tile(playlist)}<PlaylistTile {playlist} />{/snippet}</OneLine>
		</section>
	{/if}
{/snippet}

{#each home.shown as id (id)}{@render parts[id]()}{/each}

<div class="mt-8 flex justify-center">
	<Button variant="ghost" class="text-muted-foreground" onclick={() => (home.editing = true)}>Edit Home</Button>
</div>
<HomeEditor />
