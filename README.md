<div align="center">

<img width="100%" src="https://capsule-render.vercel.app/api?type=waving&height=150&color=0:0b3d24,100:1ed760&text=Meet%20Marble&fontColor=ffffff&fontSize=48&fontAlignY=36" alt="Meet Marble">

A standalone Spotify client built with Rust and Tauri and Svelte.

![Status](https://img.shields.io/badge/status-in%20progress-1ed760?style=flat-square&labelColor=121212)
![macOS 14+](https://img.shields.io/badge/macOS-14%2B-1ed760?style=flat-square&logo=apple&logoColor=white&labelColor=121212)
![Last commit](https://img.shields.io/github/last-commit/jinbao4/Marble/macos?style=flat-square&color=1ed760&labelColor=121212)

<img width="100%" src="docs/marble.png" alt="Marble's Home page with example playlists and a song playing">

</div>

> [!IMPORTANT]
> Marble is unofficial and has no connection to Spotify. It uses the private endpoints behind Spotify's web player. That likely goes against their Terms of Service. It can break at any time and your account could be restricted. Use it at your own risk.

> [!NOTE]
> There is a known issue with Spotify's 429 rate limit right now. Spotify seems to stop unlocking new songs after roughly 30 to 40 songs in a few hours. If it happens then leave it a while and try again.

## What it looks like

| Side panel | Lyrics |
| --- | --- |
| <img src="docs/side-panel.png" alt="A playlist with the side panel open showing the song and its lyrics"> | <img src="docs/lyrics.png" alt="The full lyrics page with the current line lit up"> |
| **Quick Find** | **Spicetify themes** |
| <img src="docs/quick-find.png" alt="Quick Find showing songs that match the word good and which playlists they are in"> | <img src="docs/themes.png" alt="Marble with the Text theme in Tokyo Night colours"> |

## What works

- Plays Spotify songs on macOS
- Playlists and Daily Mixes and search
- Liked Songs that you can add to and remove from
- Podcasts that have public audio
- Quick Find. Press ⌘K to find any song in any of your playlists
- Your playlist folders and your most played playlists first
- Synced lyrics that you can click to jump around the song
- Comes with 100+ [Spicetify](https://spicetify.app) themes built in
- A glow that matches the album cover
- Updates itself when a new version is on GitHub

## Hopes and dreams

- [x] A real name
- [x] Artist and album pages
- [ ] A queue
- [x] Liked Songs
- [x] Podcasts
- [ ] Picking which device plays
- [ ] A Windows version that plays music
- [x] [A download](https://github.com/jinbao4/Marble/releases/latest) for Macs with Apple silicon

## Run it

You need a Mac with macOS 14 or newer. You also need [Bun](https://bun.sh) and [Rust](https://rustup.rs).

```sh
git clone -b macos https://github.com/jinbao4/Marble.git
cd Marble
bun install --frozen-lockfile
bun run tauri dev
```

| Branch | What it's for |
| --- | --- |
| `macos` | The Mac app |
| `main` | The Windows version. It's early and Spotify songs don't play there yet. |

## Made with AI

Some parts of Marble are made with AI. That includes some of the code and the design and this README.

We fully accept that and we're not hiding it. The ideas and the decisions are ours. AI helps us build them faster.

It also gets things wrong sometimes. If something looks off then open an issue. Pull requests made with AI are welcome too. Just test them first.

## Q&A

<details>
<summary>Do I need Spotify Premium?</summary>

No. Marble is being built and tested on a free account.
</details>

<details>
<summary>Where do podcasts come from?</summary>

Marble finds the show in Apple's podcast list and plays the audio straight from whoever makes it. Your Spotify login is never sent to them. Some episodes only play in Spotify.
</details>

<details>
<summary>Can my account get banned?</summary>

It could be restricted. Spotify doesn't allow unofficial clients.
</details>

<details>
<summary>Does Marble see my password?</summary>

No. You sign in on Spotify's own page inside the app.
</details>

<details>
<summary>Why did my song stop with a 429?</summary>

When Spotify gives a retry time, Marble waits and resumes automatically unless you pause it. Otherwise, Next, Previous and automatic advance select a song without requesting another unlock. Wait a little if you can, then press Play to try the selected song. Marble keeps up to five played songs in memory, including the current one. Those can play immediately while their sessions are still valid. Signing out or quitting releases them.

Settings → Marble → Playback estimates how many unlocks succeeded on this Mac in the last three hours. At 35, a note explains that playback may be limited around 40. The window and threshold are estimates. Spotify hasn’t confirmed a quota. The counter only saves timestamps in `playback-unlocks.json` in the app cache. On first use it imports recent successes still present in Marble’s call log.
</details>

<details>
<summary>Why did Marble ask me to sign in again?</summary>

Spotify ends a sign-in after a while. Marble opens Spotify's sign-in page once to continue, and your queue stays where it was.
</details>

<details>
<summary>Is it a Spicetify theme?</summary>

No. It's a separate app that borrows Spicetify's theme colours.
</details>

<details>
<summary>Why is it called Marble?</summary>

The colours swirl and change with every album cover, like marble.
</details>

## Helping out

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

- Theme colours from [spicetify-themes](https://github.com/spicetify/spicetify-themes) (MIT)
- Lyrics from [LRCLIB](https://lrclib.net)
