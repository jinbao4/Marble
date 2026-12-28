<script lang="ts">
	import { preferences } from "$lib/preferences.svelte";

	/** The time and date at the top of full screen. Its height is `--clock`, set by whatever contains it. */
	let { class: className }: { class?: string } = $props();

	const styles = {
		Rounded: "[font-family:ui-rounded,var(--font-sans)] font-bold",
		Bold: "font-extrabold tracking-tighter",
		Thin: "font-extralight tracking-tight",
		Serif: "[font-family:ui-serif,Georgia,serif] font-semibold tracking-tight",
	};

	let now = $state(new Date());
	const hour12 = $derived({ Automatic: undefined, "12 hours": true, "24 hours": false }[preferences.values.clockHours]);
	const clock = $derived(new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit", hour12 }));
	const day = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long" });
	const time = $derived(
		clock.formatToParts(now).filter(({ type }) => type === "hour" || type === "minute").map(({ value }) => value).join(":"),
	);
	const date = $derived(day.format(now));

	$effect(() => {
		let timer: ReturnType<typeof setTimeout>;
		function tick() {
			// Reading `now` here would make this effect start itself again and again.
			const current = new Date();
			now = current;
			// Never waits long, because timers stand still while the computer sleeps.
			timer = setTimeout(tick, Math.min(60_000 - (current.getTime() % 60_000), 10_000));
		}
		tick();
		return () => clearTimeout(timer);
	});
</script>

<div class={["pointer-events-none text-center", styles[preferences.values.clockStyle], className]}>
	{#if preferences.values.clockShows === "Time and date"}
		<p class="text-muted-foreground mb-[1vh] text-[max(2vh,0.8rem)] leading-none font-medium tracking-normal">{date}</p>
	{/if}
	<time class="block text-(length:--clock) leading-[0.9] tabular-nums">{time}</time>
</div>
