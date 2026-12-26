<div align="center">

<img width="100%" src="docs/banner.svg">

Free Spotify client for Mac. Windows soon.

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
- 100+ Spicetify themes, or import your own `color.ini`
- ⌘K to search every playlist you have
- Liked Songs, folders, queue
- Podcasts
- Auto updates

## Install

M1 or newer, macOS 14+.

[Download](https://github.com/jinbao4/Marble/releases/latest/download/Marble-mac-arm64.app.tar.gz), unzip, drag it into Applications. macOS will block it the first time. Go to System Settings > Privacy & Security and hit Open Anyway.

## Build

Needs [Bun](https://bun.sh) and [Rust](https://rustup.rs).

```sh
git clone -b macos https://github.com/jinbao4/Marble.git
cd Marble
bun install --frozen-lockfile
bun run tauri dev
```

Windows is on `main`. Songs don't play there yet.

## Hopes and dreams

- [x] A real name
- [x] Artist and album pages
- [x] Queue
- [x] Liked Songs
- [x] Podcasts
- [ ] Pick which device plays
- [ ] Music on Windows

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

## Built with

<img width="100%" src="docs/stack.svg">

Theme colours are from [spicetify-themes](https://github.com/spicetify/spicetify-themes) (MIT).
