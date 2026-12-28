<script lang="ts">
	import { Dialog } from "bits-ui";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { untrack, type Component } from "svelte";
	import { toast } from "svelte-sonner";
	import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
	import Compass from "@lucide/svelte/icons/compass";
	import Dices from "@lucide/svelte/icons/dices";
	import EyeOff from "@lucide/svelte/icons/eye-off";
	import House from "@lucide/svelte/icons/house";
	import FolderOpen from "@lucide/svelte/icons/folder-open";
	import ListMusic from "@lucide/svelte/icons/list-music";
	import MicVocal from "@lucide/svelte/icons/mic-vocal";
	import MonitorUp from "@lucide/svelte/icons/monitor-up";
	import Moon from "@lucide/svelte/icons/moon";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import Repeat from "@lucide/svelte/icons/repeat";
	import Search from "@lucide/svelte/icons/search";
	import SlidersVertical from "@lucide/svelte/icons/sliders-vertical";
	import Settings2 from "@lucide/svelte/icons/settings-2";
	import Shuffle from "@lucide/svelte/icons/shuffle";
	import SkipBack from "@lucide/svelte/icons/skip-back";
	import SkipForward from "@lucide/svelte/icons/skip-forward";
	import { errorText, mac } from "$lib/api";
	import Artwork from "$lib/components/Artwork.svelte";
	import SongBadges from "$lib/components/SongBadges.svelte";
	import { collectSongs, findNamed, findSongs, placeNames, shuffled, type Found, type Song } from "$lib/finder";
	import { downloads } from "$lib/downloads.svelte";
	import { MUSIC_URI, myMusic } from "$lib/music.svelte";
	import { player } from "$lib/player.svelte";
	import { playlistPlays } from "$lib/playlistPlays";
	import { preferences } from "$lib/preferences.svelte";
	import { ready } from "$lib/ready";
	import { screen } from "$lib/screen.svelte";
	import { sleepTimer } from "$lib/sleepTimer.svelte";
	import { songIndex } from "$lib/songIndex.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { builtIn, spicetify, themes } from "$lib/themes.svelte";
	import type { Theme } from "$lib/theme";
	import type { Playlist } from "$lib/types";
	import { ui } from "$lib/ui.svelte";

	type Action = { name: string; icon: Component; run: () => unknown };
	type Row = { id: string; group: string } & (
		| { kind: "song"; song: Song }
		| { kind: "playlist"; playlist: Playlist }
		| { kind: "theme"; theme: Theme }
		| { kind: "action"; action: Action }
	);

	const MIX = 500;
	const SONGS = 30;

	let query = $state("");
	let selected = $state(0);
	let list = $state<HTMLElement>();
	const wanted = $derived(query.trim());

	const songs = $derived(collectSongs(songIndex.lists));
	const actions = $derived.by((): Action[] => [
		...(player.now ? [
			{ name: player.now.playing ? "Pause" : "Play", icon: player.now.playing ? Pause : Play, run: () => player.send({ action: "toggle" }) },
		] : []),
		...(player.canSkip ? [{ name: "Next song", icon: SkipForward, run: () => player.skip() }] : []),
		...(player.canGoBack ? [{ name: "Previous song", icon: SkipBack, run: () => player.step(-1) }] : []),
		...(songs.length ? [{ name: "Shuffle all my playlists", icon: Dices, run: () => player.playList("", shuffled(songs, MIX)) }] : []),
		...(player.queue.items.length > 1 ? [{ name: `Turn shuffle ${player.shuffle ? "off" : "on"}`, icon: Shuffle, run: () => player.toggleShuffle() }] : []),
		...(player.queue.current ? [{ name: `Turn repeat ${player.repeat ? "off" : "on"}`, icon: Repeat, run: () => player.toggleRepeat() }] : []),
		...(page.url.pathname !== "/lyrics" && player.now ? [{ name: "Show lyrics", icon: MicVocal, run: () => goto("/lyrics") }] : []),
		...(sleepTimer.on ? [{ name: "Turn off the sleep timer", icon: Moon, run: () => sleepTimer.stop() }] : [
			{ name: "Sleep timer: 30 minutes", icon: Moon, run: () => sleepTimer.set(30) },
			...(player.now ? [{ name: "Sleep timer: end of this song", icon: Moon, run: () => sleepTimer.setAfterSong() }] : []),
		]),
		{ name: screen.open ? "Close lyrics window" : "Open lyrics window", icon: MonitorUp, run: () => screen.toggle().catch((error) => toast.error(errorText(error))) },
		...(ready("previews") ? [{ name: "Discover", icon: Compass, run: () => goto("/discover") }] : []),
		{ name: ui.panel === "queue" ? "Hide queue" : "Show queue", icon: ListMusic, run: () => (ui.queueOpen = ui.panel !== "queue") },
		{ name: `Turn private session ${preferences.privateSession ? "off" : "on"}`, icon: EyeOff, run: () => (preferences.privateSession = !preferences.privateSession) },
		...(downloads.saved.length ? [{ name: "Downloads", icon: ArrowDownToLine, run: () => goto("/downloads") }] : []),
		{ name: "Your music", icon: FolderOpen, run: () => goto("/music") },
		...(myMusic.songs.length ? [{ name: "Play your music", icon: Play, run: () => void player.playList(MUSIC_URI, myMusic.songs) }] : []),
		{ name: "Go home", icon: House, run: () => goto("/") },
		{ name: "Equalizer", icon: SlidersVertical, run: () => (ui.equalizer = true) },
		{ name: "Marble settings", icon: Settings2, run: () => goto("/settings?tab=ssc") },
	]);

	const rows = $derived.by((): Row[] => {
		if (!ui.finder) return [];
		if (!wanted) {
			return [
				...playlistPlays.ranking()(spotifyData.library).slice(0, 4).map((playlist): Row => ({ kind: "playlist", id: playlist.uri, group: "Playlists", playlist })),
				...actions.map((action): Row => ({ kind: "action", id: action.name, group: "Do something", action })),
			];
		}
		const groups: Found<Row>[][] = [
			findNamed(spotifyData.library, wanted, 4).map(({ item, score }) => ({ score, item: { kind: "playlist", id: item.uri, group: "Playlists", playlist: item } })),
			findSongs(songs, wanted, SONGS).map(({ item, score }) => ({ score, item: { kind: "song", id: item.track.uri, group: "Songs in your playlists", song: item } })),
			findNamed(actions, wanted, 4).map(({ item, score }) => ({ score, item: { kind: "action", id: item.name, group: "Do something", action: item } })),
			findNamed([...builtIn, ...spicetify, ...themes.imported], wanted, 5).map(({ item, score }) => ({ score, item: { kind: "theme", id: `theme ${item.name}`, group: "Themes", theme: item } })),
		];
		const found = groups.filter((group) => group.length).sort((a, b) => Math.floor(b[0].score) - Math.floor(a[0].score)).flat().map(({ item }) => item);
		return [...found, { kind: "action", id: "search spotify", group: "Spotify", action: { name: `Search Spotify for “${wanted}”`, icon: Search, run: () => {
			ui.podcastSearch = false;
			ui.query = wanted;
			void goto("/search");
		} } }];
	});
	const current = $derived(rows[Math.min(selected, rows.length - 1)]);

	$effect(() => {
		const account = spotifyData.profile?.account;
		const library = spotifyData.library;
		// Reading the playlists changes its own progress, which must not start it again.
		if (ui.finder && player.signedIn && account) untrack(() => void songIndex.open(account, library));
	});

	function setOpen(open: boolean) {
		if (open) {
			query = "";
			selected = 0;
		}
		ui.finder = open;
	}

	function run(row: Row | undefined, how: "play" | "queue" | "place" = "play") {
		if (!row) return;
		if (row.kind === "theme") {
			themes.select(row.theme.name);
			return;
		}
		if (row.kind === "song") {
			const { list, row: at } = row.song.places[0];
			if (how === "queue") {
				player.enqueue(row.song.track);
				toast.success("Added to queue", { id: "ssc-enqueued", description: row.song.track.title, duration: 2800 });
				return;
			}
			setOpen(false);
			if (how === "place") void goto(`/playlist?uri=${encodeURIComponent(list.playlist.uri)}`);
			else void player.playList(list.playlist.uri, list.tracks, at, list.playlist);
			return;
		}
		setOpen(false);
		if (row.kind === "playlist") void goto(`/playlist?uri=${encodeURIComponent(row.playlist.uri)}`);
		else void row.action.run();
	}

	function move(to: number) {
		if (!rows.length) return;
		selected = (to + rows.length) % rows.length;
		requestAnimationFrame(() => list?.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "nearest" }));
	}

	function key(event: KeyboardEvent) {
		// Enter also finishes a word in Japanese, Chinese and Korean keyboards.
		if (event.isComposing) return;
		const at = Math.min(selected, rows.length - 1);
		if (event.key === "ArrowDown") move(at + 1);
		else if (event.key === "ArrowUp") move(at - 1);
		else if (event.key === "Enter") run(current, event.shiftKey ? "queue" : event.metaKey || event.ctrlKey ? "place" : "play");
		else return;
		event.preventDefault();
	}

	function shortcut(event: KeyboardEvent) {
		if (event.key.toLowerCase() !== "k" || event.shiftKey || event.altKey || event.repeat) return;
		if (mac ? !event.metaKey || event.ctrlKey : !event.ctrlKey) return;
		event.preventDefault();
		setOpen(!ui.finder);
	}
</script>

<svelte:window onkeydown={shortcut} />

{#snippet hint(keys: string, text: string)}
	<span class="flex items-center gap-1.5"><kbd class="bg-foreground/10 rounded-md px-1.5 py-0.5 font-sans">{keys}</kbd>{text}</span>
{/snippet}

<Dialog.Root bind:open={() => ui.finder, setOpen}>
	<Dialog.Portal>
		<Dialog.Overlay class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 fixed inset-0 z-50 bg-black/50 duration-150" />
		<Dialog.Content
			class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 data-open:zoom-in-95 data-closed:zoom-out-95 bg-popover/90 text-popover-foreground ring-foreground/10 fixed top-[14vh] left-1/2 z-50 flex max-h-[max(68vh,min(80vh,30rem))] w-[min(40rem,calc(100vw-2rem))] -translate-x-1/2 flex-col overflow-hidden rounded-2xl shadow-2xl ring-1 shadow-black/50 backdrop-blur-2xl duration-150 outline-none"
		>
			<Dialog.Title class="sr-only">Quick Find</Dialog.Title>
			<Dialog.Description class="sr-only">Find songs in your playlists, open playlists, change theme or control the player.</Dialog.Description>
			<div class="flex h-14 shrink-0 items-center gap-3 border-b px-4">
				<Search class="text-muted-foreground size-5 shrink-0" />
				<input
					bind:value={query}
					oninput={() => { selected = 0; list?.scrollTo(0, 0); }}
					onkeydown={key}
					role="combobox"
					aria-expanded="true"
					aria-controls="quick-find-list"
					aria-activedescendant={current ? `quick-find-${rows.indexOf(current)}` : undefined}
					aria-label="Quick Find"
					placeholder="Find any song in your playlists"
					autocomplete="off"
					spellcheck="false"
					class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent outline-none"
				/>
				{#if songIndex.progress?.total}
					<span role="status" class="text-muted-foreground shrink-0 text-xs tabular-nums">Reading playlists {songIndex.progress.done + 1} of {songIndex.progress.total}</span>
				{/if}
			</div>
			<div bind:this={list} id="quick-find-list" role="listbox" aria-label="Results" class="min-h-0 flex-1 overflow-y-auto p-2">
				{#each rows as row, i (row.id)}
					{#if row.group !== rows[i - 1]?.group}
						<p class="text-muted-foreground px-2 pt-2 pb-1 text-xs font-medium">{row.group}</p>
					{/if}
					<!-- The keyboard works from the search box, so rows only need the mouse. A row that appears under a resting mouse isn't picked. -->
					<!-- svelte-ignore a11y_click_events_have_key_events -->
					<div
						id={`quick-find-${i}`}
						role="option"
						tabindex="-1"
						aria-selected={row === current}
						class="aria-selected:bg-foreground/10 flex cursor-default items-center gap-3 rounded-lg p-2 text-sm select-none"
						onmousemove={(event) => { if (event.movementX || event.movementY) selected = i; }}
						onclick={(event) => run(row, event.shiftKey ? "queue" : event.metaKey || event.ctrlKey ? "place" : "play")}
					>
						{#if row.kind === "song"}
							{@render cover(row.song.track.artwork)}
							<span class="min-w-0 flex-1">
								<span class="block truncate font-medium {player.now?.track.uri === row.song.track.uri ? 'text-primary' : ''}">{row.song.track.title}</span>
								<span class="text-muted-foreground block truncate text-xs"><SongBadges track={row.song.track} />{row.song.track.artist}</span>
							</span>
							<span class="text-muted-foreground max-w-[45%] truncate text-xs" title={row.song.places.map(({ list }) => list.playlist.name).join(", ")}>{placeNames(row.song)}</span>
						{:else if row.kind === "playlist"}
							{@render cover(row.playlist.image)}
							<span class="min-w-0 flex-1 truncate font-medium">{row.playlist.name}</span>
							<span class="text-muted-foreground max-w-[45%] truncate text-xs">{row.playlist.folders?.at(-1)?.name ?? ""}</span>
						{:else if row.kind === "theme"}
							<span class="border-foreground/20 grid size-10 shrink-0 place-items-center rounded-md border" style:background={row.theme.colors.main ?? "#121212"} aria-hidden="true">
								<span class="size-4 rounded-md" style:background={row.theme.colors.button ?? row.theme.colors.accent ?? row.theme.colors.text ?? "#1ed760"}></span>
							</span>
							<span class="min-w-0 flex-1 truncate font-medium">{row.theme.name}</span>
							{#if themes.current === row.theme.name}<span class="text-muted-foreground text-xs">On now</span>{/if}
						{:else}
							<span class="bg-foreground/10 text-muted-foreground grid size-10 shrink-0 place-items-center rounded-md"><row.action.icon class="size-4.5" /></span>
							<span class="min-w-0 flex-1 truncate font-medium">{row.action.name}</span>
						{/if}
					</div>
				{/each}
				{#if wanted && !songIndex.progress && songIndex.missing}
					<p class="text-muted-foreground px-2 pt-2 text-xs">{songIndex.missing} {songIndex.missing === 1 ? "playlist" : "playlists"} couldn’t be read. Marble tries again next time you open this.</p>
				{/if}
			</div>
			<div class="text-muted-foreground flex h-10 shrink-0 items-center gap-4 border-t px-4 text-xs">
				{#if current?.kind === "song"}
					{@render hint("↵", "Play")}
					{@render hint("⇧ ↵", "Add to queue")}
					{@render hint(mac ? "⌘ ↵" : "Ctrl ↵", "Open playlist")}
				{:else if current?.kind === "theme"}{@render hint("↵", "Try it")}
				{:else}{@render hint("↵", "Open")}{/if}
				<span class="ml-auto">{#if songs.length}{songs.length.toLocaleString()} songs{/if}</span>
			</div>
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>

{#snippet cover(image: string | null)}<Artwork small src={image} class="size-10" />{/snippet}
