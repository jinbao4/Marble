<script lang="ts">
	import LikeButton from "$lib/components/LikeButton.svelte";
	import AlbumLink from "$lib/components/AlbumLink.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import SongBadges from "$lib/components/SongBadges.svelte";
	import { LIKED_URI } from "$lib/collection";
	import { likedSongs } from "$lib/likedSongs.svelte";
	import { untrack } from "svelte";
	import { page } from "$app/state";
	import Clock3 from "@lucide/svelte/icons/clock-3";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import Volume2 from "@lucide/svelte/icons/volume-2";
	import { prepareTrack } from "$lib/actions";
	import { errorText } from "$lib/api";
	import DetailHeader, { PICTURE } from "$lib/components/DetailHeader.svelte";
	import SortMenu from "$lib/components/SortMenu.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import LongList from "$lib/components/LongList.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { formatTime } from "$lib/lrc";
	import { playlistEdits } from "$lib/playlistEdits.svelte";
	import { playlistCache } from "$lib/playlistCache";
	import { player } from "$lib/player.svelte";
	import PageActions from "$lib/components/PageActions.svelte";
	import { saveSort, savedSort, sortTracks, type Sort } from "$lib/sort";
	import { blocks } from "$lib/blocks.svelte";
	import InPlaylists from "$lib/components/InPlaylists.svelte";
	import { playlistFinder } from "$lib/finder";
	import { songIndex } from "$lib/songIndex.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { songFacts } from "$lib/songFacts";
	import type { Playlist, Track } from "$lib/types";

	const uri = $derived(page.url.searchParams.get("uri") ?? "");
	const collection = $derived(uri === LIKED_URI);
	let loaded = $state.raw<{ playlist: Playlist; tracks: Track[] } | undefined>();
	const detail = $derived(collection ? (likedSongs.detail ?? loaded) : loaded);
	const playlist = $derived(detail?.playlist);
	let sort = $derived(savedSort(uri));
	const tracks = $derived(sortTracks(detail?.tracks ?? [], sort));
	const likedIndex = $derived(collection ? tracks.findIndex((track) => track.uri === player.now?.track.uri) : -1);
	const current = $derived(!!uri && player.playlistUri === uri && (!collection || likedIndex >= 0));
	const playing = $derived(current && (player.now?.playing || player.buffering || player.autoResume));
	// Sorting after pressing play moves the song to another row, so look for it there.
	const selectedIndex = $derived(!current ? -1 : collection
		? likedIndex
		: rowPlaying());
	function rowPlaying() {
		const { index, queue, now } = player;
		// A song added to the queue by hand isn't one of these rows.
		if (index < 0 || !now) return -1;
		// The very same entry first, in case the playlist has the song twice.
		const same = queue.current ? tracks.indexOf(queue.current.track) : -1;
		if (same >= 0) return same;
		return tracks[index]?.uri === now.track.uri ? index : tracks.findIndex((track) => track.uri === now.track.uri);
	}
	let error = $state("");
	let attempt = $state(0);

	$effect(() => {
		// Only another page, a retry or signing in should load again. Loading fills the lists
		// it reads, so following those would load forever.
		void [uri, attempt, player.signedIn];
		return untrack(load);
	});

	function load() {
		const known = player.signedIn && !collection ? playlistCache.get(uri) : undefined;
		loaded = known;
		error = "";
		if (!player.signedIn) return;
		const list = uri;
		let active = true;
		const mine = spotifyData.library.some((playlist) => playlist.uri === list) ? spotifyData.profile?.account ?? "" : "";
		if (!known) void songIndex.saved(list, mine).then((copy) => { if (active && copy) loaded ??= copy; });
		if (collection) {
			likedSongs.refresh().then(() => {
				if (active && likedSongs.detail && mine) songIndex.learn(list, likedSongs.detail, mine);
			}).catch((e) => { if (active && !detail) error = errorText(e); });
			return () => { active = false; };
		}
		playlistCache.load(list).then((result) => {
			if (!active) return;
			if (mine) songIndex.learn(list, result, mine);
			loaded = result;
		}).catch((e) => {
			if (active && !loaded) error = errorText(e);
		});
		return () => { active = false; };
	}

	// Songs were added, moved or taken out, here or from a menu.
	$effect(() => {
		if (playlistEdits.version) untrack(() => { loaded = playlistCache.get(uri) ?? loaded; });
	});

	const ROW = 56;
	const movable = $derived(!!playlist?.editable && sort.by === "Playlist order" && !sort.reversed && !collection);
	let drag = $state.raw<{ from: number; to: number } | null>(null);

	/** Drags a row by its number. Without moving, it's a click that plays the song. */
	function grab(event: PointerEvent, from: number) {
		const row = (event.currentTarget as HTMLElement).closest("li");
		const page = row?.closest("main");
		if (event.button || !row || !page) return;
		event.preventDefault();
		const track = tracks[from];
		const list = uri;
		const top = row.getBoundingClientRect().top - from * ROW + page.scrollTop;
		let y = event.clientY;
		const aim = () => {
			if (!drag && Math.abs(y - event.clientY) < 5) return;
			const to = Math.floor((y - top + page.scrollTop) / ROW);
			drag = { from, to: Math.max(0, Math.min(tracks.length - 1, to)) };
		};
		// Near the top or bottom, the page comes along.
		const scroll = setInterval(() => {
			const { top, bottom } = page.getBoundingClientRect();
			const by = y < top + 60 ? -12 : y > bottom - 60 ? 12 : 0;
			if (drag && by) { page.scrollBy(0, by); aim(); }
		}, 16);
		const listening = new AbortController();
		const { signal } = listening;
		const stop = () => { listening.abort(); clearInterval(scroll); drag = null; };
		window.addEventListener("pointermove", (moved) => { y = moved.clientY; aim(); }, { signal });
		window.addEventListener("pointerup", () => {
			const to = drag?.to;
			stop();
			if (to === undefined) select(from);
			else if (list === uri && to !== from) void playlistEdits.move(list, track, to);
		}, { signal });
		window.addEventListener("pointercancel", stop, { signal });
		window.addEventListener("keydown", (pressed) => { if (pressed.key === "Escape") stop(); }, { signal });
	}

	function arrange(next: Sort) {
		sort = next;
		saveSort(uri, next);
	}

	// A wide list has room to show where else each song is.
	const ROOMY = 768;
	let width = $state(0);
	const roomy = $derived(width >= ROOMY);
	const placesOf = $derived(roomy ? playlistFinder(songIndex.lists) : null);
	const elsewhere = (track: Track) => placesOf?.(track).filter((other) => other.uri !== uri) ?? [];
	// The same slow read that Quick Find does. Playlists read in the last few hours aren't asked for again.
	$effect(() => {
		const account = spotifyData.profile?.account;
		const library = spotifyData.library;
		if (roomy && account && player.signedIn) untrack(() => void songIndex.open(account, library));
	});

	function select(index?: number) {
		if (current && (index === undefined || selectedIndex === index)) {
			player.send({ action: "toggle" });
		} else {
			void player.playList(uri, tracks, index, playlist ?? null);
		}
	}
</script>

{#if !player.signedIn}
	<p class="text-muted-foreground">Sign in to Spotify to open this playlist.</p>
{:else if error}
	<p role="alert">{error}</p>
	<Button variant="secondary" class="mt-4 px-4" onclick={() => attempt++}>Retry</Button>
{:else if !playlist}
	<div role="status" aria-label="Loading playlist">
		<div class="flex items-end gap-4 @lg:gap-6 @lg:pt-6 short:pt-0">
			<Skeleton class="{PICTURE} shrink-0 rounded-xl" />
			<div class="flex-1 space-y-3"><Skeleton class="h-10 w-1/2" /><Skeleton class="h-4 w-1/3" /></div>
		</div>
		<div class="mt-10">
			{#each { length: 7 }, i (i)}
				<div class="flex items-center gap-3 p-2">
					<Skeleton class="size-10" />
					<div class="flex-1 space-y-2"><Skeleton class="h-3 w-1/3" /><Skeleton class="h-2.5 w-1/5" /></div>
				</div>
			{/each}
		</div>
	</div>
{:else}
	<div class="@container" bind:clientWidth={width}>
		<DetailHeader image={playlist.image} kind="Playlist" title={playlist.name}>
			{#if playlist.description}<p class="line-clamp-2 text-foreground/75 mb-2 text-sm">{playlist.description}</p>{/if}
			<p class="text-sm font-medium">{songFacts(tracks).join(" · ")}</p>
		</DetailHeader>
		{#if tracks.length}
			<div class="my-5 flex flex-wrap items-center gap-2 short:my-4">
				<button class="bg-primary text-primary-foreground hover:bg-primary-active focus-visible:ring-ring/50 mr-2 grid size-13 shrink-0 place-items-center rounded-xl transition duration-200 outline-none focus-visible:ring-3 active:scale-95"
					{@attach prepareTrack(current ? undefined : tracks[0])}
					aria-label={playing ? "Pause playlist" : "Play playlist"} onclick={() => select()}>
					{#if playing}<Pause fill="currentColor" />{:else}<Play fill="currentColor" />{/if}
				</button>
				<PageActions {uri} name={playlist.name} {playlist} />
				<SortMenu {sort} onchange={arrange} />
			</div>
			<!-- Built like the rows, with room for their two buttons at the end, so the columns line up. -->
			<div class="text-muted-foreground mb-2 flex border-b pr-17 pb-2 text-sm">
				<div class="flex min-w-0 flex-1 items-center gap-3 px-2">
					<span class="hidden w-6 text-center @sm:block">#</span><span class="min-w-0 flex-1">Title</span>
					<span class="hidden w-1/4 @xl:block @5xl:w-1/3">Album</span>{#if roomy}<span class="w-32">Also in</span>{/if}
					<span class="hidden w-10 @xs:block"><Clock3 class="ml-auto size-4" aria-label="Duration" /></span>
				</div>
			</div>
			<LongList items={tracks} height={ROW}>
				{#snippet row(track, i)}
					<li aria-setsize={tracks.length} aria-posinset={i + 1} class="hover:bg-accent flex h-14 items-center relative rounded-lg pr-1 {blocks.has(track) || drag?.from === i ? 'opacity-45' : ''}">
						{#if drag && drag.to === i && drag.to !== drag.from}<span class="bg-primary pointer-events-none absolute inset-x-2 z-10 h-0.5 rounded-full {drag.to > drag.from ? '-bottom-px' : '-top-px'}"></span>{/if}
						<div class="group relative flex min-w-0 flex-1 items-center gap-3 rounded-lg p-2 text-left text-sm">
							<button class="focus-visible:ring-ring/50 absolute inset-0 rounded-lg outline-none focus-visible:ring-3"
								aria-current={selectedIndex === i ? "true" : undefined}
								aria-label={`${selectedIndex === i && playing ? "Pause" : "Play"} ${track.title} by ${track.artist}${track.explicit ? ", explicit" : ""}`}
								{@attach prepareTrack(selectedIndex === i ? undefined : track)}
								onclick={() => select(i)}></button>
							<span class="text-muted-foreground pointer-events-none relative hidden w-6 shrink-0 place-items-center tabular-nums group-hover:hidden @sm:grid">
								{#if selectedIndex === i && playing}<Volume2 class="text-primary size-4" />{:else}{i + 1}{/if}
							</span>
							<span class="pointer-events-none relative hidden w-6 shrink-0 place-items-center @sm:group-hover:grid">
								{#if selectedIndex === i && playing}<Pause class="size-4" />{:else}<Play class="size-4" />{/if}
							</span>
							{#if movable && track.uid}
								<!-- Moving is in the song's menu too, for the keyboard. -->
								<span aria-hidden="true" title="Drag to move" class="absolute inset-y-0 left-0 z-10 hidden w-10 touch-none @sm:block {drag ? 'cursor-grabbing' : 'cursor-grab'}" onpointerdown={(event) => grab(event, i)}></span>
							{/if}
							<Artwork small src={track.artwork} class="pointer-events-none size-10" />
							<span class="pointer-events-none relative min-w-0 flex-1">
								<span class="block truncate font-medium {selectedIndex === i ? 'text-primary' : ''}">{track.title}</span>
								<span class="text-muted-foreground block truncate"><SongBadges {track} /><ArtistLinks {track} /></span>
							</span>
							<span class="text-muted-foreground pointer-events-none relative hidden w-1/4 truncate @xl:block @5xl:w-1/3"><AlbumLink {track} text={track.album} /></span>
							{#if roomy}<span class="text-muted-foreground pointer-events-none relative w-32"><InPlaylists playlists={elsewhere(track)} /></span>{/if}
							<span class="text-muted-foreground pointer-events-none relative hidden w-10 shrink-0 text-right tabular-nums @xs:block">{formatTime(track.durationMs)}</span>
						</div>
						<LikeButton {track} />
						<QueueActions {track} />
					</li>
				{/snippet}
			</LongList>
		{:else}
			<p class="text-muted-foreground mt-6">{collection ? "No playable likes yet. Save a song to see it here." : "No playable songs in this playlist."}</p>
		{/if}
	</div>
{/if}
