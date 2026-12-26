<div align="center">

<img width="100%" src="docs/banner.svg" alt="Marble. Your music in your colours">

<br>

A standalone Spotify client for your Mac. Built with Rust and Tauri and Svelte.

<a href="https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz"><img height="46" src="docs/download.svg" alt="Download for Mac"></a>&nbsp;
<a href="#build-it-yourself"><img height="46" src="docs/build.svg" alt="Build it yourself"></a>

![Version](https://img.shields.io/github/v/release/jinbao4/Marble?style=flat-square&label=version&color=1ed760&labelColor=121212)
![macOS 14+](https://img.shields.io/badge/macOS-14%2B-1ed760?style=flat-square&logo=apple&logoColor=white&labelColor=121212)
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

| | |
| --- | --- |
| **Colours** | The whole app glows with the album cover |
| **Library** | Liked Songs and playlist folders with your most played playlists first |
| **Podcasts** | Shows that have public audio |
| **Queue** | Add songs and move them around |
| **Updates** | Marble updates itself when a new version is out |

## Get Marble

You need a Mac with Apple silicon and macOS 14 or newer.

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

The Mac app lives on `macos`. The Windows version lives on `main`. It's early and Spotify songs don't play there yet.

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

Spotify only unlocks so many songs in a few hours. It doesn't say how many and Marble can't get around it. Leave it a while and then press Play.

Podcasts still work while you wait. So do the last few songs you played because Marble keeps them ready until you quit.

Settings → Marble → Playback shows roughly how many songs you've unlocked in the last three hours.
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
