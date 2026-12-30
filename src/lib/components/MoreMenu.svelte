<script lang="ts">
	import Ellipsis from "@lucide/svelte/icons/ellipsis";
	import MonitorUp from "@lucide/svelte/icons/monitor-up";
	import Moon from "@lucide/svelte/icons/moon";
	import Music from "@lucide/svelte/icons/music";
	import type { Snippet } from "svelte";
	import Radio from "@lucide/svelte/icons/radio";
	import SlidersVertical from "@lucide/svelte/icons/sliders-vertical";
	import ScrollText from "@lucide/svelte/icons/scroll-text";
	import { goto } from "$app/navigation";
	import { toast } from "svelte-sonner";
	import { desktop, errorText } from "$lib/api";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { player } from "$lib/player.svelte";
	import { ready } from "$lib/ready";
	import { screen } from "$lib/screen.svelte";
	import { SLEEP_MINUTES, sleepTimer } from "$lib/sleepTimer.svelte";
	import { ui } from "$lib/ui.svelte";
	import { shapesStreams } from "$lib/widevine";

	/** What the player bar has no room for goes first. */
	let { children, brief = false }: { children?: Snippet; brief?: boolean } = $props();

	const track = $derived(player.now?.track);
	const song = $derived(track?.uri.startsWith("spotify:track:") ? track : undefined);
	const local = $derived(!!track && !track.uri.startsWith("spotify:"));
	const left = $derived(sleepTimer.minutesLeft);
	const sleep = $derived(left ? `${left} min` : sleepTimer.afterSong ? "This song" : "");
	const name = (minutes: number) => (minutes < 60 ? `${minutes} minutes` : minutes === 60 ? "1 hour" : `${minutes / 60} hours`);

	function set(choice: () => void, text: string) {
		choice();
		toast.success("Sleep timer on", { id: "marble-sleep", description: text, duration: 2600 });
	}
</script>

<Menu.Root>
	<Menu.Trigger
		title={sleep ? `Sleep timer: ${sleep}` : "More"}
		aria-label={sleep ? `More, sleep timer: ${sleep}` : "More"}
		class="hover:bg-foreground/10 hover:text-foreground focus-visible:ring-ring/50 data-[state=open]:bg-foreground/10 flex h-8 min-w-8 shrink-0 items-center justify-center gap-1.5 rounded-lg text-xs whitespace-nowrap tabular-nums outline-none focus-visible:ring-3 {sleep ? `text-primary ${brief ? '' : 'px-2'}` : 'text-muted-foreground'}"
	>
		{#if sleep}<Moon class="size-4" />{#if !brief}{sleep}{/if}{:else}<Ellipsis class="size-4.5" />{/if}
	</Menu.Trigger>
	<Menu.Content align="end" side="top">
		{@render children?.()}
		<Menu.Sub>
			<Menu.SubTrigger><Moon /><span class="whitespace-nowrap">Sleep timer</span>{#if sleep}<span class="text-primary text-xs whitespace-nowrap">{sleep}</span>{/if}</Menu.SubTrigger>
			<Menu.SubContent>
				{#if sleepTimer.on}
					<Menu.Item onSelect={() => sleepTimer.stop()}>Turn off</Menu.Item>
					<Menu.Separator />
				{/if}
				{#each SLEEP_MINUTES as minutes (minutes)}
					<Menu.Item onSelect={() => set(() => sleepTimer.set(minutes), `Music stops in ${name(minutes)}`)}>{name(minutes)}</Menu.Item>
				{/each}
				<Menu.Item disabled={!track} onSelect={() => set(() => sleepTimer.setAfterSong(), "Music stops when this song ends")}>End of this song</Menu.Item>
			</Menu.SubContent>
		</Menu.Sub>
		{#if local || shapesStreams()}<Menu.Item onSelect={() => (ui.equalizer = true)}><SlidersVertical />Equalizer</Menu.Item>{/if}
		<Menu.Item disabled={!desktop()} onSelect={() => void screen.toggle().catch((error) => toast.error(errorText(error)))}>
			<MonitorUp />{screen.open ? "Close lyrics window" : "Open lyrics window"}
		</Menu.Item>
		{#if song && (ready("radio") || ready("credits"))}
			<Menu.Separator />
			{#if ready("radio")}<Menu.Item onSelect={() => void goto(`/radio?uri=${encodeURIComponent(song.uri)}`)}><Radio />Song radio</Menu.Item>{/if}
			{#if ready("credits")}<Menu.Item onSelect={() => (ui.credits = song)}><ScrollText />View credits</Menu.Item>{/if}
		{:else if !track}
			<Menu.Item disabled><Music />Nothing playing</Menu.Item>
		{/if}
	</Menu.Content>
</Menu.Root>
