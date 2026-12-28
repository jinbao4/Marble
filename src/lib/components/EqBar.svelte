<script lang="ts">
	import { Slider } from "bits-ui";
	import { levelName } from "$lib/equalizer";

	let { value, min, max, name, label, onchange }: { value: number; min: number; max: number; name: string; label: string; onchange: (value: number) => void } = $props();

	const at = (level: number) => ((level - min) / (max - min)) * 100;
</script>

<div class="flex min-w-0 flex-1 flex-col items-center gap-2">
	<span class="text-xs font-medium tabular-nums {value ? '' : 'text-muted-foreground'}">{levelName(value)}</span>
	<!-- Double-click puts a bar back to the middle. -->
	<Slider.Root
		type="single" orientation="vertical" thumbPositioning="exact" {min} {max} step={1} {value}
		onValueChange={onchange} ondblclick={() => onchange(0)}
		class="relative flex h-44 w-full cursor-pointer touch-none justify-center select-none short:h-22"
	>
		<span class="bg-foreground/10 relative h-full w-2.5 overflow-hidden rounded-full">
			<span class="bg-primary absolute inset-x-0" style:bottom="{Math.min(at(0), at(value))}%" style:height="{Math.abs(at(value) - at(0))}%"></span>
		</span>
		<Slider.Thumb index={0} aria-label={label} aria-valuetext="{levelName(value)} decibels"
			class="bg-foreground ring-ring/50 block h-2.5 w-6 rounded-full shadow-md shadow-black/30 outline-none transition-shadow hover:ring-3 focus-visible:ring-3 data-active:ring-3" />
	</Slider.Root>
	<span class="text-muted-foreground text-xs whitespace-nowrap">{name}</span>
</div>
