<script lang="ts">
	import { Dialog } from "bits-ui";
	import EqBar from "$lib/components/EqBar.svelte";
	import { Button } from "$lib/components/ui/button";
	import { bandName, bands, presetNames, RANGE } from "$lib/equalizer";
	import { isLocal } from "$lib/localFiles.svelte";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";
	import { ui } from "$lib/ui.svelte";
	import { shapesStreams } from "$lib/widevine";

	const chosen = $derived(preferences.values.equalizer);
	const sound = $derived(preferences.sound);
	const everything = shapesStreams();
	// On a Mac, Spotify songs and podcasts never reach the bars, so moving one would seem broken.
	const unchanged = $derived(!everything && player.now !== null && !isLocal(player.now.track.uri));
	// A smooth line through the bars. Each bar sits in the middle of its column.
	const line = $derived.by(() => {
		const x = (i: number) => ((i + 0.5) / bands.length) * 100;
		const y = (level: number) => 50 - (level / RANGE) * 50;
		return sound.bands.slice(1).reduce((path, level, i) => {
			const middle = (x(i) + x(i + 1)) / 2;
			return `${path} C${middle} ${y(sound.bands[i])} ${middle} ${y(level)} ${x(i + 1)} ${y(level)}`;
		}, `M${x(0)} ${y(sound.bands[0])}`);
	});

	function move(i: number, level: number) {
		if (level !== sound.bands[i]) preferences.tune({ bands: sound.bands.with(i, level) });
	}
</script>

<Dialog.Root bind:open={ui.equalizer}>
	<Dialog.Portal>
		<Dialog.Overlay class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 fixed inset-0 z-50 bg-black/50 duration-150" />
		<Dialog.Content class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 data-open:zoom-in-95 data-closed:zoom-out-95 bg-popover text-popover-foreground ring-foreground/10 fixed top-1/2 left-1/2 z-50 flex max-h-[90vh] w-[min(37rem,calc(100vw-2rem))] -translate-1/2 flex-col overflow-hidden rounded-2xl shadow-2xl ring-1 shadow-black/50 duration-150 outline-none">
			<div class="min-h-0 flex-1 overflow-y-auto px-6 pt-6 short:pt-4">
				<Dialog.Title class="text-xl font-bold tracking-tight">Equalizer</Dialog.Title>
				<Dialog.Description class="text-muted-foreground mt-1 text-sm text-pretty">{everything ? "Changes Spotify songs, podcasts and your local files." : "For your local files. Spotify songs use a protected player that Marble can’t change."}</Dialog.Description>
				<div class="mt-4 flex flex-wrap gap-1.5" role="group" aria-label="Presets">
					{#each presetNames as name (name)}
						<button aria-pressed={chosen === name} onclick={() => preferences.choose("equalizer", name)}
							class="bg-foreground/[0.07] hover:bg-foreground/[0.12] aria-pressed:bg-foreground aria-pressed:text-background focus-visible:ring-ring/50 rounded-lg px-2.5 py-1.5 text-sm font-medium transition-colors outline-none focus-visible:ring-3">{name}</button>
					{/each}
				</div>
				<div class="mt-6 flex gap-3 short:mt-4">
					<div class="relative flex flex-7">
						<svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" class="text-primary pointer-events-none absolute inset-x-0 top-6 h-44 w-full overflow-visible short:h-22">
							<path d="M0 50H100" class="stroke-foreground/10" fill="none" vector-effect="non-scaling-stroke" />
							<path d={line} fill="none" stroke="currentColor" stroke-opacity="0.45" stroke-width="2" stroke-linecap="round" vector-effect="non-scaling-stroke" />
						</svg>
						{#each bands as hz, i (hz)}
							<EqBar value={sound.bands[i]} min={-RANGE} max={RANGE} name={bandName(hz)} label="{bandName(hz)} hertz" onchange={(level) => move(i, level)} />
						{/each}
					</div>
					<div class="border-border flex flex-1 border-l pl-3">
						<EqBar value={sound.boost} min={0} max={RANGE} name="Loud" label="Loudness" onchange={(boost) => { if (boost !== sound.boost) preferences.tune({ boost }); }} />
					</div>
				</div>
				<p class="text-muted-foreground mt-4 min-h-5 text-sm short:mt-2" aria-live="polite">{unchanged ? "What’s playing now isn’t one of your own files, so the bars don’t change it." : sound.boost > 6 ? "This is very loud. Turn your volume down first." : ""}</p>
			</div>
			<div class="flex justify-between gap-2 p-5 pt-3 short:py-3">
				<Button variant="ghost" class="px-4" onclick={() => preferences.choose("equalizer", "Off")}>Reset</Button>
				<Button class="px-5" onclick={() => (ui.equalizer = false)}>Done</Button>
			</div>
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>
