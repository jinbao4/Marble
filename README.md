<div align="center">

<img width="100%" src="docs/banner.svg">

Free Spotify client for Mac. Windows soon.

<img src="https://img.shields.io/github/v/release/jinbao4/Marble?label=version&style=flat-square&color=1ed760&labelColor=121212">
<img src="https://img.shields.io/badge/macOS-14%2B-1ed760?logo=apple&logoColor=white&style=flat-square&color=1ed760&labelColor=121212">
<img src="https://img.shields.io/badge/Windows-soon-1ed760?style=flat-square&color=1ed760&labelColor=121212">
<img src="https://img.shields.io/github/license/jinbao4/Marble?style=flat-square&color=1ed760&labelColor=121212">
<img src="https://img.shields.io/github/last-commit/jinbao4/Marble/macos?style=flat-square&color=1ed760&labelColor=121212">

<a href="https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz"><img height="46" src="docs/download.svg"></a>&nbsp;
<a href="#build"><img height="46" src="docs/build.svg"></a>

<img width="100%" src="docs/marble.png">

</div>

> [!IMPORTANT]
> Marble is unofficial. It runs on Spotify's private web player API, so it can break and your account could get restricted. Use it at your own risk.

> [!NOTE]
> There is a known issue right now with Spotify's 429 rate limiting. Spotify seems to rate limit a session after about 30-40 songs.

<img width="100%" src="docs/lyrics.png">
<img width="100%" src="docs/themes.png">
<img width="100%" src="docs/quick-find.png">
<img width="100%" src="docs/side-panel.png">

## Features

- Synced lyrics
- Full screen that turns into a screen saver when you leave it alone
- 100+ Spicetify themes, or import your own `color.ini`
- ⌘K to search every playlist you have
- Liked Songs, folders, queue
- Add songs to playlists, make new ones, and reorder or rename your own
- Search for songs, artists and albums, without the copycat playlists
- Saved albums, followed artists and their new releases
- A Home you can rearrange
- Pause when another app plays sound (Mac, off by default)
- Podcasts that carry on where you left off
- Never play a song or artist again, and tag or skip AI artists
- Show what you play as your Spotify status, on Discord too (on by default, turn it off under History in Settings)
- Auto updates

## Built with

<img width="100%" src="docs/stack.svg">

Theme colours are from [spicetify-themes](https://github.com/spicetify/spicetify-themes) (MIT). The AI artist list is from [spotify-ai-blocker](https://github.com/CennoxX/spotify-ai-blocker) (MIT).

## Install

M1 or newer, macOS 14+.

[Download](https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz), unzip, drag it into Applications. macOS will block it the first time. Go to System Settings > Privacy & Security and hit Open Anyway.

## Build

Needs [Bun](https://bun.sh) and [Rust](https://rustup.rs).

```sh
git clone https://github.com/jinbao4/Marble.git
cd Marble
bun install --frozen-lockfile
bun run tauri dev
```

Same steps on Windows, where songs play through Widevine. For an installer, run `bun run tauri build --bundles nsis`.

## Hopes and dreams

- [x] A real name
- [x] Artist and album pages
- [x] Queue
- [x] Liked Songs
- [x] Podcasts
- [ ] Pick which device plays
- [x] Music on Windows

## Q&A

**Do I need Premium?**  
No.

**Will I get banned?**  
Maybe. Don't use an account you care about.

**Can you see my password?**  
No, you log in on Spotify's own page.

**It says 429**  
That's Spotify's limit. Wait a while and press play again. Podcasts still work.

**It logged me out**  
Spotify does that sometimes. Log back in, your queue is still there.

**Lyrics are wrong or missing**  
They come from [LRCLIB](https://lrclib.net). You can add them there.

## AI

Some of the code, the design and this README were made with AI and I'm fine with that. AI pull requests are ok too, just test them first. See [CONTRIBUTING.md](CONTRIBUTING.md).
