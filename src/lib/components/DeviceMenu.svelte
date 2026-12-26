<script lang="ts">
	import Laptop from "@lucide/svelte/icons/laptop";
	import MonitorSpeaker from "@lucide/svelte/icons/monitor-speaker";
	import Smartphone from "@lucide/svelte/icons/smartphone";
	import Speaker from "@lucide/svelte/icons/speaker";
	import Tv from "@lucide/svelte/icons/tv";
	import { toast } from "svelte-sonner";
	import { devices, errorText, playOn } from "$lib/api";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { player } from "$lib/player.svelte";
	import type { Device } from "$lib/types";

	/** Where the music plays: this computer or another device on the same account. */
	const icons = { Computer: Laptop, Phone: Smartphone, Speaker, TV: Tv };
	let open = $state(false);
	let list = $state.raw<Device[] | null>(null);
	let error = $state("");
	let moving = $state("");
	const rows = $derived((list ?? []).map((device) => ({ device, Icon: icons[device.kind] ?? Speaker })));
	const elsewhere = $derived(list?.find((device) => device.active && !device.here));

	// Asked each time it opens, since devices come and go.
	$effect(() => {
		if (!open) return;
		error = "";
		let current = true;
		devices().then((found) => { if (current) list = found; }, (e) => { if (current) error = errorText(e); });
		return () => (current = false);
	});

	async function pick(device: Device) {
		if (device.active) return;
		moving = device.id;
		try {
			await playOn(device.id);
			if (!device.here) player.pause();
			list = list?.map((other) => ({ ...other, active: other.id === device.id })) ?? null;
			toast.success(`Playing on ${device.name}`, { id: "marble-device", duration: 2200 });
		} catch (e) {
			toast.error(errorText(e));
		} finally {
			moving = "";
		}
	}
</script>

<Menu.Root bind:open>
	<Menu.Trigger
		title={elsewhere ? `Playing on ${elsewhere.name}` : "Devices"}
		aria-label={elsewhere ? `Devices, playing on ${elsewhere.name}` : "Devices"}
		class="hover:bg-foreground/10 hover:text-foreground focus-visible:ring-ring/50 data-[state=open]:bg-foreground/10 grid size-8 shrink-0 place-items-center rounded-lg outline-none focus-visible:ring-3 {elsewhere ? 'text-primary' : 'text-muted-foreground'}"
	>
		<MonitorSpeaker class="size-4" />
	</Menu.Trigger>
	<Menu.Content align="end" side="top" class="w-64">
		<Menu.Label>Play on</Menu.Label>
		{#if error}
			<p role="alert" class="px-2.5 py-2 text-sm">{error}</p>
		{:else if !list}
			<p role="status" class="text-muted-foreground px-2.5 py-2 text-sm">Looking for devices…</p>
		{:else}
			{#each rows as { device, Icon } (device.id)}
				<Menu.Item closeOnSelect={false} disabled={!!moving} class={device.active ? "text-primary!" : ""} onSelect={() => void pick(device)}>
					<Icon class={device.active ? "text-primary!" : ""} />
					<span class="min-w-0">
						<span class="block truncate">{device.here ? "This computer" : device.name}</span>
						{#if device.active}<span class="block text-xs opacity-80">Playing here</span>{/if}
					</span>
				</Menu.Item>
			{:else}
				<p class="text-muted-foreground px-2.5 py-2 text-sm">Open Spotify on another device to see it here.</p>
			{/each}
		{/if}
	</Menu.Content>
</Menu.Root>
