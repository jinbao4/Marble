<script lang="ts">
	import Check from "@lucide/svelte/icons/check";
	import Laptop from "@lucide/svelte/icons/laptop";
	import MonitorSpeaker from "@lucide/svelte/icons/monitor-speaker";
	import Smartphone from "@lucide/svelte/icons/smartphone";
	import Speaker from "@lucide/svelte/icons/speaker";
	import Tv from "@lucide/svelte/icons/tv";
	import { listen } from "@tauri-apps/api/event";
	import { onMount, untrack } from "svelte";
	import { toast } from "svelte-sonner";
	import { desktop, devices, errorText, playOn } from "$lib/api";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { player } from "$lib/player.svelte";
	import type { Device } from "$lib/types";

	const icons = { Computer: Laptop, Phone: Smartphone, Speaker, TV: Tv };
	let open = $state(false);
	let list = $state.raw<Device[] | null>(null);
	let error = $state("");
	let moving = $state("");
	const rows = $derived((list ?? []).map((device) => ({ device, Icon: icons[device.kind] ?? Speaker })));
	const elsewhere = $derived(list?.find((device) => device.active && !device.here));

	let revision = 0;
	let applied = 0;
	let retryUntil = $state(0);
	let remaining = $state(0);

	async function load(mode: "open" | "push" | "search") {
		const request = ++revision;
		if (mode === "search") list = null;
		try {
			const found = await devices(!!player.now?.playing, mode !== "search");
			// A late response must never overwrite a newer snapshot. An empty
			// dealer notification, however, does not cancel the initial lookup.
			if (request <= applied || (!found && mode === "push")) return;
			applied = request;
			list = found?.devices ?? [];
			error = "";
			retryUntil = found?.retrySeconds ? Date.now() + found.retrySeconds * 1000 : 0;
		} catch (e) {
			if (request > applied && mode !== "push") error = errorText(e);
		}
	}

	$effect(() => {
		if (!player.signedIn) { list = null; retryUntil = 0; return; }
		if (!open) return;
		error = "";
		list = null;
		untrack(() => void load("open"));
		return () => { applied = revision; };
	});

	onMount(() => {
		if (!desktop()) return;
		const stop = listen("spotify-connect-devices", () => {
			if (open && player.signedIn) void load("push");
		});
		return () => void stop.then((off) => off(), () => {});
	});

	// Update the label locally. Only a user action can retry a Web API request.
	$effect(() => {
		if (!open || !retryUntil) return;
		const deadline = retryUntil;
		function tick() {
			const seconds = Math.max(0, Math.ceil((deadline - Date.now()) / 1000));
			remaining = seconds;
			if (!seconds) clearInterval(timer);
		}
		const timer = setInterval(tick, 1000);
		tick();
		return () => clearInterval(timer);
	});

	async function pick(device: Device) {
		if (device.active || moving || retryUntil) return;
		moving = device.id;
		try {
			// Music that's already on another device keeps its own queue.
			const uris = device.here || !elsewhere ? player.upcoming : [];
			const spot = await playOn(device.id, uris, Math.round(player.playheadMs() ?? player.positionMs));
			if (!device.here) player.pause();
			else if (spot) player.takeOver(spot.uri, spot.positionMs);
			else if (!player.now?.playing) player.send({ action: "toggle" });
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
		{#if !player.signedIn}
			<p class="text-muted-foreground px-2.5 py-2 text-sm">Sign in to see your Spotify devices.</p>
		{:else if error}
			<p role="alert" class="px-2.5 py-2 text-sm">{error}</p>
		{:else if !list}
			<p role="status" class="text-muted-foreground px-2.5 py-2 text-sm">Looking for devices…</p>
		{:else}
			{#each rows as { device, Icon } (device.id)}
				<Menu.Item closeOnSelect={false} disabled={!!moving || !!retryUntil} onSelect={() => void pick(device)}>
					<Icon />
					<span class="min-w-0">
						<span class="block truncate">{device.name}</span>
						{#if device.active}<span class="text-muted-foreground block text-xs">Playing here</span>{/if}
					</span>
					{#if device.active}<Check class="text-primary! ml-auto" />{/if}
				</Menu.Item>
			{/each}
			{#if retryUntil && remaining}
				<p role="status" class="text-muted-foreground px-2.5 py-2 text-sm">Spotify limited device controls. Try again in {remaining}s.</p>
			{:else if retryUntil || !rows.length}
				<Menu.Item closeOnSelect={false} onSelect={() => void load("search")}>
					<MonitorSpeaker class="size-4" />{retryUntil ? "Refresh devices" : "Find devices"}
				</Menu.Item>
			{:else if rows.length === 1}
				<p class="text-muted-foreground px-2.5 py-2 text-sm">Open Spotify on another device to see it here.</p>
			{/if}
		{/if}
	</Menu.Content>
</Menu.Root>
