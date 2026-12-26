<script lang="ts">
	import ArrowLeft from "@lucide/svelte/icons/arrow-left";
	import ArrowRight from "@lucide/svelte/icons/arrow-right";
	import Clock from "@lucide/svelte/icons/clock";
	import Copy from "@lucide/svelte/icons/copy";
	import ExternalLink from "@lucide/svelte/icons/arrow-up-right";
	import Link from "@lucide/svelte/icons/link";
	import Maximize2 from "@lucide/svelte/icons/maximize-2";
	import Minimize2 from "@lucide/svelte/icons/minimize-2";
	import Settings from "@lucide/svelte/icons/settings";
	import Type from "@lucide/svelte/icons/type";
	import { goto } from "$app/navigation";
	import SongItems from "$lib/components/SongItems.svelte";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { player } from "$lib/player.svelte";
	import { choices, preferences, type Choice } from "$lib/preferences.svelte";
	import { clicked, type Clicked } from "$lib/rightClick";
	import { copyLink, copyText } from "$lib/share";
	import { ui } from "$lib/ui.svelte";

	/** Marble's own right-click menu, in place of the web view's. */
	let point = $state({ x: 0, y: 0 });
	let what = $state.raw<Clicked | null>(null);
	let selected = $state("");
	const place = $derived(what && "uri" in what ? what : null);
	const anchor = $derived({ getBoundingClientRect: () => new DOMRect(point.x, point.y, 0, 0) });

	function show(event: MouseEvent) {
		let target = event.target instanceof Element ? event.target : null;
		// An open menu blocks the page behind it, so look through that for what's really there.
		if (target === document.documentElement || target === document.body) {
			const { style } = document.body;
			const before = style.pointerEvents;
			style.pointerEvents = "auto";
			target = document.elementFromPoint(event.clientX, event.clientY);
			style.pointerEvents = before;
		}
		// Typing keeps the system's menu, which can paste and fix spelling.
		if (target?.closest("input, textarea, [contenteditable]")) return;
		event.preventDefault();
		// Not on top of a dialog or another menu.
		if (target?.closest("[role=menu], [role=listbox], [role=dialog]:not([aria-label='Full screen'])")) return;
		// The keyboard's menu key has no position, so use what's focused.
		const box = event.clientX || event.clientY ? null : target?.getBoundingClientRect();
		point = box ? { x: box.left + 12, y: box.bottom } : { x: event.clientX, y: event.clientY };
		selected = String(getSelection() ?? "").trim();
		what = ui.stage ? null : clicked(target, location.href);
		ui.menu = true;
	}
</script>

{#snippet picks(choice: Choice)}
	<Menu.RadioGroup value={preferences.values[choice]} onValueChange={(value) => preferences.choose(choice, value)}>
		{#each choices[choice] as value (value)}<Menu.RadioItem {value}>{value}</Menu.RadioItem>{/each}
	</Menu.RadioGroup>
{/snippet}

<svelte:window oncontextmenu={show} />

<Menu.Root bind:open={ui.menu}>
	<Menu.Content customAnchor={anchor} side="bottom" align="start" sideOffset={2} class="min-w-52" aria-label="Menu">
		{#if selected}
			<Menu.Item onSelect={() => void copyText(selected)}><Copy />Copy</Menu.Item>
			<Menu.Separator />
		{/if}
		{#if ui.stage}
			<Menu.Sub>
				<Menu.SubTrigger><Clock />Clock</Menu.SubTrigger>
				<Menu.SubContent class="min-w-36">{@render picks("clock")}</Menu.SubContent>
			</Menu.Sub>
			{#if preferences.values.clock !== "Off"}
				<Menu.Sub>
					<Menu.SubTrigger><Type />Clock style</Menu.SubTrigger>
					<Menu.SubContent class="min-w-36">
						{@render picks("clockStyle")}
						<Menu.Separator />
						{@render picks("clockShows")}
					</Menu.SubContent>
				</Menu.Sub>
			{/if}
			<Menu.Separator />
			<Menu.Item onSelect={() => (ui.stage = null)}><Minimize2 />Leave full screen</Menu.Item>
		{:else if what && "track" in what}
			<SongItems track={what.track} at={what.at} full />
		{:else if place}
			{#if place?.href}<Menu.Item onSelect={() => place?.href && void goto(place.href)}><ExternalLink />Open</Menu.Item>{/if}
			{#if place.uri}<Menu.Item onSelect={() => place?.uri && void copyLink(place.uri)}><Link />Copy link</Menu.Item>{/if}
		{:else}
			<Menu.Item onSelect={() => history.back()}><ArrowLeft />Back</Menu.Item>
			<Menu.Item onSelect={() => history.forward()}><ArrowRight />Forward</Menu.Item>
			<Menu.Separator />
			<Menu.Item disabled={!player.now} onSelect={() => (ui.stage = "open")}><Maximize2 />Full screen</Menu.Item>
			<Menu.Item onSelect={() => void goto("/settings?tab=ssc")}><Settings />Settings</Menu.Item>
		{/if}
	</Menu.Content>
</Menu.Root>
