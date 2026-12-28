<script lang="ts">
	import { MediaQuery } from "svelte/reactivity";
	import LikeButton from "$lib/components/LikeButton.svelte";
	import SongBadges from "$lib/components/SongBadges.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import LoaderCircle from "@lucide/svelte/icons/loader-circle";
	import ListMusic from "@lucide/svelte/icons/list-music";
	import Maximize2 from "@lucide/svelte/icons/maximize-2";
	import MicVocal from "@lucide/svelte/icons/mic-vocal";
	import PanelRight from "@lucide/svelte/icons/panel-right";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import Repeat from "@lucide/svelte/icons/repeat";
	import Shuffle from "@lucide/svelte/icons/shuffle";
	import SkipBack from "@lucide/svelte/icons/skip-back";
	import SkipForward from "@lucide/svelte/icons/skip-forward";
	import Volume2 from "@lucide/svelte/icons/volume-2";
	import VolumeX from "@lucide/svelte/icons/volume-x";
	import { prepareTrack } from "$lib/actions";
	import Ambience from "$lib/components/Ambience.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import DeviceMenu from "$lib/components/DeviceMenu.svelte";
	import MoreMenu from "$lib/components/MoreMenu.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { Slider } from "$lib/components/ui/slider";
	import { formatTime } from "$lib/lrc";
	import { player } from "$lib/player.svelte";
	import { songMenu } from "$lib/rightClick";
	import { ready } from "$lib/ready";
	import { ui } from "$lib/ui.svelte";

	const now = $derived(player.now);
	const off = $derived(!now);
	const next = $derived(player.adjacent(1));
	const retry = $derived(player.retrySeconds ? formatTime(player.retrySeconds * 1000) : "");
	const playLabel = $derived(
		player.autoResume ? `Cancel automatic resume in ${retry}`
			: retry ? `Resume automatically in ${retry}`
			: player.readyToTry ? "Ready to play. Spotify may still be limiting playback."
			: player.buffering ? "Pause while buffering" : now?.playing ? "Pause" : "Play",
	);

	// The slider builds one entry per step, so it works in whole seconds.
	// While dragging it follows the pointer, and seeks on release.
	let dragging = $state<number | null>(null);
	const length = $derived(Math.max(1, Math.floor((now?.track.durationMs ?? 0) / 1000)));
	const seconds = $derived(dragging ?? Math.min(length, Math.floor(player.positionMs / 1000)));

	function seek(value: number) {
		dragging = null;
		player.positionMs = value * 1000;
		player.send({ action: "seek", value: value * 1000 });
	}

	const volume = $derived(Math.round(now?.volume ?? player.volume));
	let unmuted = 50;

	const setVolume = (value: number) => player.send({ action: "volume", value });

	function toggleMute() {
		if (volume) unmuted = volume;
		setVolume(volume ? 0 : unmuted);
	}

	const onLyrics = $derived(page.url.pathname === "/lyrics");
	const noLyrics = $derived(!onLyrics && now?.track.uri.startsWith("spotify:episode:"));
	const toggleLyrics = () => (onLyrics ? history.back() : goto("/lyrics"));
	const toggleQueue = () => (ui.queueOpen = ui.panel !== "queue");

	// From what window width each control has a place in the bar. Below it, it's in the More menu.
	const wide = (px: number) => new MediaQuery(`width >= ${px}px`);
	const fits = { stage: wide(1140), lyrics: wide(960), volume: wide(840), panel: wide(720), queue: wide(560) };
</script>

{#snippet upNext()}
	{#if next}
		<span class="-mx-1 flex max-w-60 items-center gap-2.5 py-0.5">
			<Artwork small src={next.artwork} class="size-10" />
			<span class="min-w-0">
				<span class="block opacity-70">Next</span>
				<span class="block truncate font-medium">{next.title}</span>
				<span class="block truncate opacity-70">{next.artist}</span>
			</span>
		</span>
	{/if}
{/snippet}

{#snippet volumeSlider(size: string)}
	<Slider
		type="single"
		aria-label="Volume"
		class="{size} py-1.5"
		disabled={off}
		max={100}
		value={volume}
		onValueChange={setVolume}
	/>
{/snippet}

<footer class="bg-player relative isolate grid grid-cols-[minmax(0,1fr)_minmax(13rem,1.2fr)_minmax(0,1fr)] items-center gap-4 px-4 py-3 short:py-2 min-[1140px]:grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)_minmax(0,1fr)] xl:gap-6">
	<Ambience shape="bar" />
	<div class="flex min-w-0 items-center gap-3" {@attach now && songMenu(() => ({ track: now.track }))}>
		{#if now}
			<Artwork src={now.track.artwork} class="size-14 max-[960px]:size-12" />
			<div class="min-w-0">
				<p class="truncate text-sm font-medium">{now.track.title}</p>
				<p class="text-muted-foreground truncate text-xs"><SongBadges track={now.track} /><ArtistLinks track={now.track} /></p>
			</div>
			<!-- With this little room the name matters more. Saving is also in the song's own menu. -->
			<span class="shrink-0 max-[640px]:hidden"><LikeButton track={now.track} /></span>
		{/if}
	</div>

	<div class="mx-auto flex w-full max-w-xl flex-col items-center gap-1">
		<div class="flex items-center gap-2">
			<IconButton
				label="Shuffle"
				disabled={player.queue.items.length < 2}
				aria-pressed={player.shuffle}
				onclick={() => player.toggleShuffle()}><Shuffle /></IconButton
			>
			<IconButton
				label="Previous"
				{@attach prepareTrack(player.adjacent(-1))}
				disabled={!player.canGoBack}
				onclick={() => player.step(-1)}><SkipBack class="size-5 fill-current" /></IconButton
			>
			<IconButton
				label={playLabel}
				variant="default"
				disabled={off}
				class="bg-foreground text-background hover:bg-foreground/85 hover:text-background mx-1 h-9 {retry || player.readyToTry ? 'w-auto min-w-14 gap-1.5 px-2.5 text-xs tabular-nums' : 'w-9'}"
				onclick={() => player.send({ action: "toggle" })}
			>
				{#if retry}
					{#if player.autoResume}<Pause class="size-4 fill-current" />
					{:else}<Play class="size-4 fill-current" />{/if}
					{retry}
				{:else if player.readyToTry}<Play class="size-4 fill-current" />Ready
				{:else if player.buffering}<LoaderCircle class="size-5 animate-spin" />
				{:else if now?.playing}<Pause class="size-5 fill-current" />
				{:else}<Play class="size-5 translate-x-px fill-current" />{/if}
			</IconButton>
			<IconButton
				label="Next"
				tip={next && upNext}
				{@attach prepareTrack(next)}
				disabled={!player.canSkip}
				onclick={() => player.skip()}><SkipForward class="size-5 fill-current" /></IconButton
			>
			<IconButton
				label="Repeat"
				disabled={!player.queue.current}
				aria-pressed={player.repeat}
				onclick={() => player.toggleRepeat()}><Repeat /></IconButton
			>
		</div>
		<div class="text-muted-foreground flex w-full items-center gap-2 text-xs tabular-nums">
			<span class="w-10 text-right">{formatTime(seconds * 1000)}</span>
			<Slider
				type="single"
				aria-label="Seek"
				aria-valuetext={formatTime(seconds * 1000)}
				class="py-1.5"
				disabled={off}
				max={length}
				value={seconds}
				onValueChange={(value: number) => (dragging = value)}
				onValueCommit={seek}
			/>
			<span class="w-10">{formatTime(now?.track.durationMs ?? 0)}</span>
		</div>
	</div>

	<div class="flex min-w-0 items-center justify-end gap-1">
		{#if fits.lyrics.current}
			<IconButton label="Lyrics" disabled={noLyrics} aria-pressed={onLyrics} onclick={toggleLyrics}><MicVocal /></IconButton>
		{/if}
		{#if fits.queue.current}
			<IconButton label="Queue" aria-pressed={ui.panel === "queue"} onclick={toggleQueue}><ListMusic /></IconButton>
		{/if}
		{#if fits.panel.current}
			<IconButton label="Now playing view" aria-pressed={ui.panel === "playing"} onclick={() => ui.toggleNowPlaying()}>
				<PanelRight />
			</IconButton>
		{/if}
		{#if fits.stage.current}
			<IconButton label="Full screen" disabled={off} onclick={() => (ui.stage = "open")}><Maximize2 /></IconButton>
		{/if}
		{#if ready("devices")}<DeviceMenu />{/if}
		<MoreMenu brief={!fits.stage.current}>
			{#if !fits.queue.current}<Menu.Item onSelect={toggleQueue}><ListMusic />Queue</Menu.Item>{/if}
			{#if !fits.panel.current}<Menu.Item onSelect={() => ui.toggleNowPlaying()}><PanelRight />Now playing view</Menu.Item>{/if}
			{#if !fits.lyrics.current}<Menu.Item disabled={noLyrics} onSelect={toggleLyrics}><MicVocal />Lyrics</Menu.Item>{/if}
			{#if !fits.stage.current}
				<Menu.Item disabled={off} onSelect={() => (ui.stage = "open")}><Maximize2 />Full screen</Menu.Item>
			{/if}
			{#if !fits.volume.current}
				<!-- The arrow keys move between menu items, so left and right change the volume from the item itself. -->
				<Menu.Item
					closeOnSelect={false}
					disabled={off}
					aria-label={`Volume ${volume}%`}
					onkeydown={(event) => {
						const step = { ArrowLeft: -5, ArrowRight: 5 }[event.key];
						if (step) setVolume(Math.max(0, Math.min(100, volume + step)));
					}}
				>
					<Volume2 />{@render volumeSlider("flex-1")}
				</Menu.Item>
			{/if}
			{#if !fits.stage.current}<Menu.Separator />{/if}
		</MoreMenu>
		<IconButton label={volume ? "Mute" : "Unmute"} disabled={off} onclick={toggleMute}>
			{#if volume}<Volume2 />{:else}<VolumeX />{/if}
		</IconButton>
		{#if fits.volume.current}{@render volumeSlider("w-16 xl:w-24")}{/if}
	</div>
</footer>
