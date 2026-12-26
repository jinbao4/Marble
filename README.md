<div align="center">

<img width="100%" src="docs/banner.svg" alt="Marble">

<br>

A free standalone Spotify client. On Mac now and coming soon to Windows.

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
> Marble is unofficial and has no connection to Spotify. It uses the private endpoints behind Spotify's web player. That likely goes against their Terms of Service. It can break at any time and your account could be restricted. Use it at your own risk.

> [!NOTE]
> There is a known issue with Spotify's 429 rate limit right now. Spotify seems to stop unlocking new songs after roughly 30 to 40 songs in a few hours. If it happens then leave it a while and try again.

<br>

<div align="center">

## Lyrics that light up

Each word glows as it's sung. Click a line to jump there.

<img width="100%" src="docs/lyrics.png" alt="The full lyrics page with the current line lit up">

<br><br>

## 100+ Spicetify themes built in

One click and the whole app changes. This is five of them.

<img width="100%" src="docs/themes.png" alt="Marble's Home page sliced into five different themes">

<br><br>

## Find any song with ⌘K

Quick Find searches every playlist you have and shows which ones a song is in.

<img width="100%" src="docs/quick-find.png" alt="Quick Find showing songs that match the word good and which playlists they are in">

<br><br>

## Everything on the side

The cover and the lyrics stay open while you look around.

<img width="100%" src="docs/side-panel.png" alt="A playlist with the side panel open showing the song and its lyrics">

</div>

<br>

## And the rest

| | | |
| --- | --- | --- |
| <img width="22" src="docs/icon-colours.svg" alt=""> | **Colours** | The whole app glows with the album cover |
| <img width="22" src="docs/icon-library.svg" alt=""> | **Library** | Liked Songs and playlist folders with your most played playlists first |
| <img width="22" src="docs/icon-podcasts.svg" alt=""> | **Podcasts** | Shows that have public audio |
| <img width="22" src="docs/icon-queue.svg" alt=""> | **Queue** | Add songs and move them around |
| <img width="22" src="docs/icon-updates.svg" alt=""> | **Updates** | Marble updates itself when a new version is out |

## Get Marble

Marble is free. For now you need a Mac with Apple silicon and macOS 14 or newer. Windows is coming soon.

1. [Download Marble](https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz) and double click the file
2. Drag Marble into your Applications folder and open it
3. macOS will stop it the first time because Marble isn't registered with Apple. Go to System Settings → Privacy & Security and click **Open Anyway**

### Build it yourself

You need [Bun](https://bun.sh) and [Rust](https://rustup.rs).

```sh
git clone -b macos https://github.com/jinbao4/Marble.git
cd Marble
bun install --frozen-lockfile
bun run tauri dev
```

The Mac app lives on `macos`. The Windows version is being built on `main` and can't play Spotify songs yet.

## Hopes and dreams

- [x] A real name
- [x] Artist and album pages
- [x] A queue
- [x] Liked Songs
- [x] Podcasts
- [x] A download so you don't have to build it yourself
- [ ] Picking which device plays
- [ ] A Windows version that plays music

## Made with AI

Some parts of Marble are made with AI. That includes some of the code and the design and this README.

We fully accept that and we're not hiding it. The ideas and the decisions are ours. AI helps us build them faster.

It also gets things wrong sometimes. If something looks off then open an issue. Pull requests made with AI are welcome too. Just test them first.

## Q&A

### The basics

<details>
<summary><b>Is Marble free?</b></summary>
<br>

Yes. There's no paid version and nothing to buy.

</details>

<details>
<summary><b>Do I need Spotify Premium?</b></summary>
<br>

No. Marble is built and tested on a free account.

</details>

<details>
<summary><b>Does it work on Windows?</b></summary>
<br>

Not yet but it's coming soon. The app opens on Windows today. It just can't play Spotify songs there yet.

</details>

<details>
<summary><b>Does it work on older Intel Macs?</b></summary>
<br>

The download only runs on Macs with Apple silicon. That means M1 or newer. We haven't tested Marble on Intel.

</details>

<details>
<summary><b>Do I need the Spotify app open?</b></summary>
<br>

No. Marble plays the music itself.

</details>

<details>
<summary><b>Why is it called Marble?</b></summary>
<br>

The colours swirl and change with every album cover. Like marble.

</details>

### Your account

<details>
<summary><b>Can my account get banned?</b></summary>
<br>

It could be restricted. Spotify doesn't allow unofficial clients so there's always some risk. If you'd hate to lose your account then don't use it with Marble.

</details>

<details>
<summary><b>Does Marble see my password?</b></summary>
<br>

No. You sign in on Spotify's own page inside the app. Marble keeps your session in your Mac's Keychain.

</details>

<details>
<summary><b>Why do I have to sign in again?</b></summary>
<br>

Spotify ends a sign-in after a while. Sign in once more and your queue will be right where you left it.

</details>

### Playing music

<details>
<summary><b>Why did my song stop with a 429?</b></summary>
<br>

Spotify only unlocks so many songs in a few hours. It doesn't say how many and Marble can't get around it. Leave it a while and then press Play.

Podcasts still work while you wait. So do the last few songs you played because Marble keeps them ready until you quit.

Settings → Marble → Playback shows roughly how many songs you've unlocked in the last three hours.

</details>

<details>
<summary><b>Can I download songs to play offline?</b></summary>
<br>

No. Marble streams from Spotify so you need to be online.

</details>

<details>
<summary><b>Why are some podcasts missing?</b></summary>
<br>

Marble finds shows in Apple's podcast list and plays them straight from whoever makes them. Shows that only exist on Spotify have to be played in Spotify. Your Spotify login is never sent to a podcast.

</details>

<details>
<summary><b>Why are the lyrics missing or a bit off?</b></summary>
<br>

They come from [LRCLIB](https://lrclib.net) which is made by volunteers. Some songs aren't there yet. It gives a time for each line so Marble works out the timing of each word itself.

</details>

### Themes and updates

<details>
<summary><b>Can I use my own Spicetify theme?</b></summary>
<br>

Yes for the colours. Open the theme menu and pick **Import color.ini**. Spicetify extensions and custom apps don't work because Marble is its own app.

</details>

<details>
<summary><b>Why does macOS block Marble the first time?</b></summary>
<br>

Apple charges developers to register their apps and Marble isn't registered. Go to System Settings → Privacy & Security and click **Open Anyway**. You only do this once.

</details>

<details>
<summary><b>How do updates work?</b></summary>
<br>

Marble checks GitHub when it opens and every six hours after that. It downloads the new version and waits for you to press Restart. You can turn this off in Settings → Marble.

</details>

<details>
<summary><b>Something broke. What do I do?</b></summary>
<br>

[Open an issue](https://github.com/jinbao4/Marble/issues) and say what you did and what happened. A screenshot helps a lot.

</details>

## Helping out

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

- Theme colours from [spicetify-themes](https://github.com/spicetify/spicetify-themes) (MIT)
- Lyrics from [LRCLIB](https://lrclib.net)

<br>

<div align="center">

## Built with

<img width="100%" src="docs/stack.svg" alt="Rust, Tauri, Svelte, TypeScript, Tailwind, shadcn, Lucide, Vite and Bun">

<br><br>

**Marble is free.** No paid version. No Premium needed.

<a href="https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz"><img height="46" src="docs/download.svg" alt="Download for Mac"></a>

</div>
