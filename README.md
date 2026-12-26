<div align="center">

<img width="100%" src="docs/banner.svg" alt="Marble">

<br>

Free Spotify client for Mac. Windows is coming soon.

<a href="https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz"><img height="46" src="docs/download.svg" alt="Download for Mac"></a>&nbsp;
<a href="#build-it-yourself"><img height="46" src="docs/build.svg" alt="Build it yourself"></a>

![Version](https://img.shields.io/github/v/release/jinbao4/Marble?style=flat-square&label=version&color=1ed760&labelColor=121212)
![macOS 14+](https://img.shields.io/badge/macOS-14%2B-1ed760?style=flat-square&logo=apple&logoColor=white&labelColor=121212)
![Windows coming soon](https://img.shields.io/badge/Windows-coming%20soon-1ed760?style=flat-square&labelColor=121212)
![Free](https://img.shields.io/badge/price-free-1ed760?style=flat-square&labelColor=121212)
![Last commit](https://img.shields.io/github/last-commit/jinbao4/Marble/macos?style=flat-square&color=1ed760&labelColor=121212)

<img width="100%" src="docs/marble.png" alt="Marble's Home page with example playlists and a song playing">

</div>

> [!IMPORTANT]
> This is not made by Spotify. It uses the same private endpoints their web player uses, which is probably against their terms. It could stop working any day and they could restrict your account, so use it at your own risk.

> [!NOTE]
> 429 errors are a known issue right now. After about 30 to 40 songs in a few hours Spotify stops letting new ones play. Wait a bit and it comes back.

<br>

<div align="center">

## Lyrics

Synced to the song. You can click a line to skip to it.

<img width="100%" src="docs/lyrics.png" alt="The full lyrics page with the current line lit up">

<br><br>

## Themes

Comes with 100+ Spicetify themes. Here are five of them in one picture.

<img width="100%" src="docs/themes.png" alt="Marble's Home page sliced into five different themes">

<br><br>

## Quick Find

Press ⌘K and search all your playlists at once. Good for when you know you saved a song but not where.

<img width="100%" src="docs/quick-find.png" alt="Quick Find showing songs that match the word good and which playlists they are in">

<br><br>

## Side panel

Keeps the cover and lyrics open next to whatever page you are on.

<img width="100%" src="docs/side-panel.png" alt="A playlist with the side panel open showing the song and its lyrics">

</div>

<br>

## Other stuff

| | | |
| --- | --- | --- |
| <img width="22" src="docs/icon-colours.svg" alt=""> | **Colours** | The background takes its colours from the album cover |
| <img width="22" src="docs/icon-library.svg" alt=""> | **Library** | Liked Songs and playlist folders. The playlists you play most go to the top |
| <img width="22" src="docs/icon-podcasts.svg" alt=""> | **Podcasts** | Works for any show that isn't Spotify only |
| <img width="22" src="docs/icon-queue.svg" alt=""> | **Queue** | Add songs to it and change the order |
| <img width="22" src="docs/icon-updates.svg" alt=""> | **Updates** | New versions download on their own |

## Install

You need an Apple silicon Mac (M1 or newer) on macOS 14 or later.

1. [Download it](https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz) and double click the file to unpack it
2. Move Marble to your Applications folder and open it
3. macOS will block it because I haven't paid Apple to register the app. Go to System Settings → Privacy & Security and click **Open Anyway**. You only have to do this once

### Build it yourself

Install [Bun](https://bun.sh) and [Rust](https://rustup.rs) first.

```sh
git clone -b macos https://github.com/jinbao4/Marble.git
cd Marble
bun install --frozen-lockfile
bun run tauri dev
```

`macos` is the Mac app. `main` is where the Windows version is being worked on. It opens but it can't play Spotify songs yet.

## Hopes and dreams

- [x] A real name
- [x] Artist and album pages
- [x] A queue
- [x] Liked Songs
- [x] Podcasts
- [x] A download so you don't have to build it yourself
- [ ] Picking which device plays
- [ ] A Windows version that plays music

## AI

Some parts of this were made with AI, including some of the code, the design and this README. I'm fine with that and I'm not going to hide it. I still decide what goes in. If you find something broken, open an issue.

AI pull requests are fine as long as you actually ran the thing first.

## Q&A

<details>
<summary>Do I need Premium?</summary>
<br>

Nope. I use it on a free account.

</details>

<details>
<summary>When is Windows coming?</summary>
<br>

No date yet. The app opens on Windows but Spotify songs don't play.

</details>

<details>
<summary>Will I get banned?</summary>
<br>

I don't know. Spotify doesn't allow unofficial clients so it could happen. Don't use an account you can't afford to lose.

</details>

<details>
<summary>Can you see my password?</summary>
<br>

No. You log in on Spotify's own page and the session is saved in your Mac's Keychain.

</details>

<details>
<summary>Why do I keep getting a 429?</summary>
<br>

Spotify limits how many songs you can start in a few hours and doesn't say what the limit is. I haven't found a way around it, so all you can do is wait. Podcasts still play and so do the last few songs you had on.

You can see roughly how many you've used in Settings → Marble → Playback.

</details>

<details>
<summary>It logged me out</summary>
<br>

Spotify logins run out after a while. Log in again and your queue will still be there.

</details>

<details>
<summary>Where are my podcasts?</summary>
<br>

Marble gets them from Apple's podcast list. If a show is only on Spotify you'll have to play it there.

</details>

<details>
<summary>The lyrics are wrong or missing</summary>
<br>

They come from [LRCLIB](https://lrclib.net), which anyone can add to. It only has times for each line, so the timing of each word is a guess.

</details>

<details>
<summary>Can I add my own theme?</summary>
<br>

Yes, if you have its `color.ini`. Open the theme menu and pick **Import color.ini**. Spicetify extensions won't work.

</details>

<details>
<summary>How do I turn off auto updates?</summary>
<br>

Settings → Marble → Updates.

</details>

## Helping out

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a pull request.

## Credits

- Theme colours from [spicetify-themes](https://github.com/spicetify/spicetify-themes) (MIT)
- Lyrics from [LRCLIB](https://lrclib.net)

<br>

<div align="center">

## Built with

<img width="100%" src="docs/stack.svg" alt="Rust, Tauri, Svelte, TypeScript, Tailwind, shadcn, Lucide, Vite and Bun">

<br><br>

Marble is free and you don't need Premium.

<a href="https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz"><img height="46" src="docs/download.svg" alt="Download for Mac"></a>

</div>
