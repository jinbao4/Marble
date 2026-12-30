<script lang="ts">
	import { page } from "$app/state";
	import { toast } from "svelte-sonner";
	import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
	import Ban from "@lucide/svelte/icons/ban";
	import Minus from "@lucide/svelte/icons/minus";
	import Plus from "@lucide/svelte/icons/plus";
	import RefreshCw from "@lucide/svelte/icons/refresh-cw";
	import Settings2 from "@lucide/svelte/icons/settings-2";
	import { mac, openSpotifyAccount, signIn, errorText, unlockUsage, type UnlockUsage } from "$lib/api";
	import ProfileAvatar from "$lib/components/ProfileAvatar.svelte";
	import SettingRow from "$lib/components/SettingRow.svelte";
	import SpotifyIcon from "$lib/components/SpotifyIcon.svelte";
	import ShortcutRow from "$lib/components/ShortcutRow.svelte";
	import ThemeMenu from "$lib/components/ThemeMenu.svelte";
	import { Button } from "$lib/components/ui/button";
	import { blocks } from "$lib/blocks.svelte";
	import { myMusic } from "$lib/music.svelte";
	import { player } from "$lib/player.svelte";
	import { preferences, zoom } from "$lib/preferences.svelte";
	import { ready } from "$lib/ready";
	import { shortcutActions } from "$lib/shortcuts.svelte";
	import { spotifySettings } from "$lib/spotifySettings";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { themes } from "$lib/themes.svelte";
	import { updates } from "$lib/updates.svelte";
	import { shapesStreams } from "$lib/widevine";

	const local = $derived(page.url.searchParams.get("tab") === "ssc");
	const card = "bg-card divide-border divide-y rounded-xl px-4 @lg:px-5";
	const hint = "text-muted-foreground mt-1 text-sm leading-5";
	const tab = "inline-flex items-center justify-center gap-2 rounded-lg px-4 py-2 text-sm font-medium transition-colors hover:bg-accent aria-[current=page]:bg-foreground aria-[current=page]:text-background";

	let usage = $state<UnlockUsage | null>(null);
	let unavailable = $state(false);
	const playing = $derived(player.now?.playing);
	const usageHint = $derived.by(() => {
		if (unavailable) return "Marble couldn’t read the unlock count.";
		if (!usage) return "Checking…";
		const note = usage.count >= 35
			? "Playback may be limited around 40 unlocks. Spotify hasn’t confirmed that estimate."
			: "Estimated from successful requests by Marble on this computer.";
		return usage.saved ? note : note + " The count couldn’t be saved.";
	});

	const aiHint = $derived(
		!preferences.values.skipAi ? "Skip artists that a public list says make AI music. The list can be wrong, and you can still play their songs yourself."
			: blocks.aiStatus === "loading" ? "Getting the list…"
			: blocks.aiStatus === "failed" && !blocks.aiCount ? "Marble couldn’t get the list, so nothing is being skipped yet."
			: `Skipping ${blocks.aiCount.toLocaleString()} artists from a public list. If one is wrong, right-click their song and untick them under Never play.`,
	);

	const updateHint = $derived({
		idle: "Checks GitHub for new versions.",
		checking: "Checking GitHub…",
		current: "You have the newest version.",
		available: `Marble ${updates.version} is out.`,
		installing: `Getting Marble ${updates.version}…`,
		ready: `Marble ${updates.version} is ready. Restart to use it.`,
		failed: updates.error,
	}[updates.status]);

	$effect(() => {
		if (!local) return;
		void playing;
		let active = true;
		const refresh = async () => {
			try {
				const result = await unlockUsage();
				if (active) {
					usage = result;
					unavailable = false;
				}
			} catch {
				if (active) unavailable = true;
			}
		};
		void refresh();
		const timer = window.setInterval(refresh, 15_000);
		return () => {
			active = false;
			window.clearInterval(timer);
		};
	});

	const musicFolder = (work: Promise<unknown>) => void work.catch((error) => toast.error(errorText(error)));

	async function account() {
		try {
			if (player.signedIn) await openSpotifyAccount();
			else await signIn();
		} catch (error) {
			player.error = errorText(error);
		}
	}
</script>

<div class="mx-auto max-w-2xl pb-6">
	<h1 class="text-3xl font-bold tracking-tight">Settings</h1>
	<nav aria-label="Settings" class="mt-5 flex gap-1">
		<a class={tab} href="/settings" aria-current={!local ? "page" : undefined}><SpotifyIcon class="size-4" />Spotify</a>
		<a class={tab} href="/settings?tab=ssc" aria-current={local ? "page" : undefined}><Settings2 class="size-4" />Marble</a>
	</nav>

	{#if preferences.saveFailed}
		<p role="alert" class="text-destructive mt-5 text-sm">Storage is unavailable. Changes will last only for this session.</p>
	{/if}

	{#if !local}
		<section class="mt-6">
			<div class="from-primary/15 to-card flex flex-wrap items-center gap-4 rounded-xl bg-gradient-to-br p-5">
				<ProfileAvatar size="size-14 text-xl" />
				<div class="min-w-0 flex-1">
					<p class="truncate text-xl font-semibold">{spotifyData.profile?.name ?? (player.signedIn ? "Spotify account" : "Guest")}</p>
					<p class={hint}>{player.signedIn ? "Connected to Spotify" : "Signed out"}</p>
				</div>
				<Button variant="secondary" disabled={player.checkingSession} onclick={account}>
					{#if player.checkingSession}Connecting…{:else if player.signedIn}Manage account <ArrowUpRight />{:else}Sign in to Spotify{/if}
				</Button>
			</div>
			{#if player.signedIn}
				<p class="text-muted-foreground mt-3 text-xs text-pretty">Manage your plan, privacy and account details in a separate Spotify window.</p>
			{/if}
		</section>
		<p class="text-muted-foreground mt-6 text-sm text-pretty">Changes save on this device. Open Spotify to manage account-wide settings.</p>
		{#each spotifySettings as section (section.title)}
			<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">{section.title}</h2>
			<section class={card} aria-label={section.title}>
				{#each section.settings as setting (setting.label)}<SettingRow {setting} />{/each}
				{#if section.title === "Your Library"}
					<SettingRow setting={{ label: "Music folder", detail: myMusic.folder === null
						? "Keep your own songs in Marble. They play without internet."
						: `${myMusic.folder} · ${myMusic.songs.length.toLocaleString()} ${myMusic.songs.length === 1 ? "song" : "songs"}` }}>
						<div class="flex gap-2">
							{#if myMusic.folder !== null}<Button variant="secondary" disabled={myMusic.loading} onclick={() => musicFolder(myMusic.forget())}>Remove</Button>{/if}
							<Button variant="secondary" disabled={myMusic.loading} onclick={() => musicFolder(myMusic.choose())}>{myMusic.folder === null ? "Choose" : "Change"}</Button>
						</div>
					</SettingRow>
				{/if}
				{#if section.title === "Your Library" && player.signedIn}
					<SettingRow
						setting={{
							label: "Refresh library",
							detail: spotifyData.loading
								? "Refreshing…"
								: `${spotifyData.library.length} playlists · ${spotifyData.dailyMixes.length} Daily Mixes`,
						}}
					>
						<Button variant="secondary" disabled={spotifyData.loading} onclick={() => spotifyData.refresh()}>
							<RefreshCw class={spotifyData.loading ? "animate-spin" : ""} />Refresh
						</Button>
					</SettingRow>
					{#if spotifyData.libraryError || spotifyData.mixesError}
						<p class="text-destructive py-3 text-sm" role="alert">{spotifyData.libraryError || spotifyData.mixesError}</p>
					{/if}
				{/if}
			</section>
		{/each}
	{:else}
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Appearance</h2>
		<section class={card}>
			<SettingRow setting={{ label: "Theme", detail: "Colours for the whole app." }}><ThemeMenu named /></SettingRow>
			<SettingRow setting={{ label: "Zoom", detail: `Make everything bigger or smaller. ${mac ? "⌘+ and ⌘− work anywhere, and ⌘0" : "Ctrl+ and Ctrl− work anywhere, and Ctrl 0"} resets it.` }}>
				<div class="flex items-center gap-1">
					<Button variant="secondary" size="icon" aria-label="Zoom out" disabled={preferences.values.zoom <= zoom.min} onclick={() => preferences.zoomBy(-1)}><Minus /></Button>
					<button class="hover:bg-accent focus-visible:ring-ring/50 h-8 w-14 rounded-lg text-sm tabular-nums transition-colors duration-200 outline-none focus-visible:ring-3" title="Reset zoom" onclick={() => preferences.resetZoom()}>{preferences.values.zoom}%</button>
					<Button variant="secondary" size="icon" aria-label="Zoom in" disabled={preferences.values.zoom >= zoom.max} onclick={() => preferences.zoomBy(1)}><Plus /></Button>
				</div>
			</SettingRow>
			<SettingRow setting={{ label: "Spicetify themes", detail: "Pick from the community’s colour schemes." }}>
				<Button variant="secondary" href="/themes">Browse</Button>
			</SettingRow>
			<SettingRow setting={{ choice: "effect", label: "Animated effects", detail: "Stars behind the window, or the cover as a spinning record. The Starry Night and Turntable themes turn these on." }} />
			<SettingRow setting={{ choice: "saver", label: "Screen saver", detail: "Goes full screen with the cover and lyrics when music is playing and you leave Marble alone. Move the mouse to come back." }} />
			<SettingRow setting={{ preference: "ambience", label: "Colour ambience", detail: "Glow the player and the top of each page with the cover’s colours." }} />
			<SettingRow setting={{ preference: "coverAccent", label: "Buttons match the cover", detail: "Use the cover’s main colour for buttons and highlights, with any theme." }} />
			{#if ready("coverVideo")}
				<SettingRow setting={{ preference: "coverVideo", label: "Cover videos", detail: "Play a song’s looping video in place of its cover." }} />
				{#if preferences.values.coverVideo}
					<SettingRow setting={{ preference: "fadeVideo", label: "Fade videos into the background", detail: "In the side panel and full screen. Turn this off to keep them in a box, like still covers." }} />
				{/if}
			{/if}
			<SettingRow setting={{ preference: "menuBar", label: mac ? "Menu bar icon" : "Taskbar icon", detail: "Play, pause and skip without opening Marble." }} />
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Sound</h2>
		<p class="text-muted-foreground -mt-2 mb-3 text-sm text-pretty">{shapesStreams() ? "For Spotify songs, podcasts and your local files. Crossfade is only for local files." : "For your local files. Spotify songs use a protected player that Marble can’t change."}</p>
		<section class={card}>
			<SettingRow setting={{ choice: "equalizer", label: "Equalizer", detail: "Pick a sound, or set the bars yourself." }} />
			<SettingRow setting={{ preference: "normalize", label: "Even out volume", detail: "Reduce the difference between loud and quiet passages." }} />
			<SettingRow setting={{ preference: "mono", label: "Mono audio", detail: "Play the same sound in both ears." }} />
			<SettingRow setting={{ preference: "crossfade", label: "Crossfade songs", detail: "Overlap the last three seconds when the next song starts by itself." }} />
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Playback</h2>
		<section class={card}>
			{#if mac}<SettingRow setting={{ choice: "otherSound", label: "When another app plays sound", detail: "For when you forget a playlist under a YouTube video. Calls and short sounds don’t count, and pressing Play keeps both." }} />{/if}
			<SettingRow setting={{ preference: "rememberQueue", label: "Remember my queue", detail: "Reopen paused at the last Spotify song and position on this computer. Private sessions and local files stay out. Turning this off clears the saved queue." }} />
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Lyrics</h2>
		<section class={card}>
			<SettingRow setting={{ choice: "lyricEffect", label: "Word effect", detail: "Each word gathers out of stars, sparks, petals, snow or bubbles. Shows on the lyrics page, in full screen and in the lyrics window." }} />
			<SettingRow setting={{ preference: "revealLyrics", label: "Show words as they’re sung", detail: "Lines still to come stay hidden. Scroll to see them." }} />
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Clock</h2>
		<section class={card}>
			<SettingRow setting={{ choice: "clock", label: "Size", detail: "Sits at the top of full screen and the screen saver. You can also right-click there to change it." }} />
			{#if preferences.values.clock !== "Off"}
				<SettingRow setting={{ choice: "clockStyle", label: "Style" }} />
				<SettingRow setting={{ choice: "clockShows", label: "Show" }} />
				<SettingRow setting={{ choice: "clockHours", label: "Hours" }} />
			{/if}
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Never play</h2>
		<section class={card}>
			<SettingRow setting={{ preference: "skipAi", label: "Skip AI artists", detail: aiHint }} />
			<SettingRow setting={{ preference: "tagAi", label: "Tag AI artists", detail: "Put a small AI mark on songs by artists on the same list, whether or not you skip them." }} />
			{#each blocks.entries as entry (entry.uri)}
				<SettingRow setting={{ label: entry.name, detail: entry.uri.startsWith("spotify:artist:") ? "Artist" : "Song" }}>
					<Button variant="secondary" aria-label={`Allow ${entry.name}`} onclick={() => blocks.set(entry, false)}>Allow</Button>
				</SettingRow>
			{:else}
				<p class="text-muted-foreground flex items-center gap-3 py-4 text-sm"><Ban class="size-4 shrink-0" /><span class="text-pretty">Right-click a song and choose Never play to skip it, or its artist.</span></p>
			{/each}
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">History</h2>
		<section class={card}>
			<SettingRow setting={{ preference: "showOnSpotify", label: "Show what I’m playing on Spotify", detail: "Shows on your Spotify account and in apps linked to it, like Discord. You can also pick Marble as the device in Spotify’s web player and choose songs there. Your own files and private sessions are never shown." }} />
			<SettingRow setting={{ preference: "saveRecents", label: "Save recently played songs", detail: "Keep the last 16 songs and how often you play each playlist on this device. Home uses it to pick your top playlists. Turning this off keeps existing history." }} />
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Shortcuts</h2>
		<p class="text-muted-foreground -mt-2 mb-3 text-sm text-pretty">These work while you use other apps. Press Escape to keep the old keys.</p>
		<section class={card}>
			{#each shortcutActions as { id, name } (id)}<ShortcutRow action={id} {name} />{/each}
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Updates</h2>
		<section class={card}>
			<SettingRow setting={{ label: updates.current ? `Marble ${updates.current}` : "Marble", detail: updateHint }}>
				{#if updates.status === "ready"}
					<Button onclick={() => void updates.restart()}>Restart</Button>
				{:else if updates.status === "available"}
					<Button onclick={() => void updates.install()}>Update</Button>
				{:else}
					<Button variant="secondary" disabled={updates.busy} onclick={() => void updates.check()}>
						<RefreshCw class={updates.busy ? "animate-spin" : ""} />Check now
					</Button>
				{/if}
			</SettingRow>
			<SettingRow setting={{ preference: "autoUpdate", label: "Update automatically", detail: "Get new versions in the background. Marble only restarts when you press Restart." }} />
			<SettingRow setting={{ label: "What’s new", detail: "What changed in this version." }}>
				<Button variant="secondary" onclick={() => updates.openNews()}>Show</Button>
			</SettingRow>
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold tracking-tight">Advanced</h2>
		<section class={card}>
			<SettingRow setting={{
				label: usage ? `Song unlocks in the last ${usage.hours} hours` : "Recent song unlocks",
				detail: usageHint,
			}}>
				<span class="bg-muted rounded-lg px-3 py-1.5 text-sm font-medium tabular-nums" aria-live="polite">
					{unavailable ? "—" : usage?.count ?? "…"}
				</span>
			</SettingRow>
			<SettingRow setting={{ preference: "preload", label: "Prepare tracks in advance", detail: "Prepare songs when you point at or press them, and the next song while this one plays." }} />
			<SettingRow setting={{ preference: "restWhenAway", label: "Rest when you switch apps", detail: "Lyrics and moving colours stop while you use something else, even if you can still see Marble. They always stop when you can’t. The music keeps playing." }} />
			<SettingRow setting={{ action: "proxy", label: "Proxy type", detail: "Applies to Marble’s Spotify API requests. WebKit uses your system network settings." }} />
			<SettingRow setting={{ value: "System", label: "Hardware acceleration", detail: "Managed by the system webview." }} />
		</section>
	{/if}
</div>
