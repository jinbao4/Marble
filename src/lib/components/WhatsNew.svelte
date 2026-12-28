<script lang="ts">
	import { Dialog } from "bits-ui";
	import type { Component } from "svelte";
	import ArrowDownUp from "@lucide/svelte/icons/arrow-down-up";
	import Ban from "@lucide/svelte/icons/ban";
	import Clock from "@lucide/svelte/icons/clock";
	import Compass from "@lucide/svelte/icons/compass";
	import Feather from "@lucide/svelte/icons/feather";
	import Keyboard from "@lucide/svelte/icons/keyboard";
	import ListMusic from "@lucide/svelte/icons/list-music";
	import Maximize from "@lucide/svelte/icons/maximize";
	import MonitorUp from "@lucide/svelte/icons/monitor-up";
	import Moon from "@lucide/svelte/icons/moon";
	import MousePointerClick from "@lucide/svelte/icons/mouse-pointer-click";
	import MoonStar from "@lucide/svelte/icons/moon-star";
	import SkipForward from "@lucide/svelte/icons/skip-forward";
	import Radio from "@lucide/svelte/icons/radio";
	import Sparkles from "@lucide/svelte/icons/sparkles";
	import Video from "@lucide/svelte/icons/video";
	import { Button } from "$lib/components/ui/button";
	import { ui } from "$lib/ui.svelte";
	import { updates } from "$lib/updates.svelte";
	import type { News } from "$lib/whatsNew";

	const icons: Record<News["points"][number]["icon"], Component> = {
		ban: Ban, compass: Compass, radio: Radio, video: Video, sparkles: Sparkles, moon: Moon, monitor: MonitorUp, sort: ArrowDownUp, clock: Clock, click: MousePointerClick, keyboard: Keyboard, next: SkipForward, screen: Maximize, saver: MoonStar, light: Feather, list: ListMusic,
	};
	const news = $derived(updates.news.map(({ version, points }) => ({ version, points: points.map((point) => ({ ...point, Icon: icons[point.icon] })) })));
	let done = $state<HTMLElement | null>(null);
	const setOpen = (open: boolean) => { if (!open) updates.closeNews(); };
</script>

<Dialog.Root bind:open={() => ui.news, setOpen}>
	<Dialog.Portal>
		<Dialog.Overlay class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 fixed inset-0 z-50 bg-black/50 duration-150" />
		<Dialog.Content
			onOpenAutoFocus={(event) => { event.preventDefault(); done?.focus({ preventScroll: true }); }}
			class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 data-open:zoom-in-95 data-closed:zoom-out-95 bg-popover text-popover-foreground ring-foreground/10 fixed top-1/2 left-1/2 z-50 flex max-h-[90vh] w-[min(27rem,calc(100vw-2rem))] -translate-1/2 flex-col overflow-hidden rounded-2xl shadow-2xl ring-1 shadow-black/50 duration-150 outline-none"
		>
			<div class="px-6 pt-6 pb-4">
				<Dialog.Title class="text-2xl font-bold tracking-tight">What’s new</Dialog.Title>
				<Dialog.Description class="text-muted-foreground mt-1 text-sm">Marble {updates.current}</Dialog.Description>
			</div>
			<div class="min-h-0 flex-1 space-y-6 overflow-y-auto px-6">
				{#each news as release, i (release.version)}
					<section>
						{#if i}<h3 class="text-muted-foreground mb-3 text-sm font-medium">{release.version}</h3>{/if}
						<ul class="space-y-4">
							{#each release.points as point (point.name)}
								<li class="flex gap-3.5">
									<span class="bg-foreground/10 grid size-10 shrink-0 place-items-center rounded-lg"><point.Icon class="size-5" /></span>
									<span class="min-w-0 text-sm leading-5">
										<span class="block font-semibold">{point.name}</span>
										<span class="text-muted-foreground block text-pretty">{point.text}</span>
									</span>
								</li>
							{/each}
						</ul>
					</section>
				{/each}
			</div>
			<div class="px-6 pt-4 pb-6">
				<Button bind:ref={done} class="w-full" size="lg" onclick={() => updates.closeNews()}>Got it</Button>
			</div>
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>
