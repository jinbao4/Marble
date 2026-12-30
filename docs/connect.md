# Spotify Connect presence

Marble reports actual audio state only, with a setting that is on by default. No Discord IPC,
telemetry, licence or unlock request is used. Commands are only sent when you pick
a device in **Play on**.

With the setting on, other Spotify apps on the same account can also pick Marble as
their device. It registers when it starts, not only when a song plays.

## Research and protocol decisions

* Published [web-player capture notes](https://github.com/kota-zo/Orpheon/blob/main/docs/api/SESSION.md):
  resolve regional hosts with GET https://apresolve.spotify.com/?type=dealer-g2&type=spclient,
  open the selected dealer WebSocket with `?access_token=...`, receive the connection
  ID from `hm://pusher/v1/connections/` / `Spotify-Connection-Id` and send JSON ping
  every 30 seconds. These are third-party observations, not our authenticated live capture.
* [librespot spclient](https://github.com/librespot-org/librespot/blob/dev/core/src/spclient.rs)
  uses protobuf PUT /connect-state/v1/devices/{device_id} with
  X-Spotify-Connection-Id; PUT /connect-state/v1/devices/{device_id}/inactive?notify=false
  and DELETE /connect-state/v1/devices/{device_id}. NEW_DEVICE and PLAYER_STATE_CHANGED
  are separate reasons in [state.rs](https://github.com/librespot-org/librespot/blob/dev/connect/src/state.rs).
  [spirc.rs](https://github.com/librespot-org/librespot/blob/dev/connect/src/spirc.rs)
  receives ClusterUpdate on hm://connect-state/v1/cluster.
* Exact protobuf field numbers come from the released
  [connect.proto](https://docs.rs/crate/librespot-protocol/0.8.0/source/proto/connect.proto),
  [player.proto](https://docs.rs/crate/librespot-protocol/0.8.0/source/proto/player.proto),
  and [devices.proto](https://docs.rs/crate/librespot-protocol/0.8.0/source/proto/devices.proto).
  MemberType CONNECT_STATE=2, reason NEW_DEVICE=3 / PLAYER_STATE_CHANGED=4,
  DeviceType COMPUTER=1. Only known fields are encoded.
* Commands arrive on the dealer as `{"type":"request","key","message_ident","payload":{"compressed"}}`,
  base64 of gzipped JSON, and want `{"type":"reply","key","payload":{"success"}}` back. Shapes follow
  librespot's [request.rs](https://github.com/librespot-org/librespot/blob/dev/core/src/dealer/protocol/request.rs)
  and transfer_state.proto. The next report names the last command (fields 7 and 8).
  Supported: transfer, play, pause, resume, next, previous, seek, shuffle, repeat a list, add to queue.
  Anything else (repeat one song, reordering the queue, volume) answers success false.
  Commands never carry audio or keys. A song picked elsewhere unlocks like one picked here.
* Web-player POST /track-playback/v1/devices and PUT /track-playback/v1/devices/{id}/state
  are also observed; [this discussion](https://github.com/librespot-org/librespot/discussions/626)
  describes state_ref, state_machine_id, state_id and seq_num. We do not know how
  to obtain those IDs for Marble's independent audio pipeline and do not invent
  them or request extra playback resources.
* The native protobuf approach with a web-player identity is **experimental**:
  acceptance, device activity, and Discord's reaction have not been established
  from these sources. The fake server verifies our wire contract, not Spotify.
  The transport sends one registration per live connection; turning reporting
  off/private removes that connection, so enabling it again may register the
  same run-scoped device ID. One inactive update may clear previous public
  playback on entering local playback; no local URI or private track is sent.
  Before going inactive or removing the device, a song that was playing is reported
  as paused, as librespot does. Going inactive alone tells nobody, and Discord kept
  showing the song.
  If the dealer drops, one replacement registration using the same device ID is
  allowed on the next real play (resume or new song), and by a timer after 5, 15,
  60 and then every 300 seconds, so Marble can be picked again after sleep.
  429 delays suppress further Connect HTTP requests until Retry-After
  (or until restart if no valid delay), including the timer's; no repeated plays.
  The manual Web API verification has its own independent Retry-After cooldown
  and never acquires the reporter lock.

## Play on

The menu reads the current session's device map from the registration and
state PUT replies and dealer ClusterUpdate messages. In connect.proto this is
Cluster.device (4), with DeviceInfo values. The active ID (2) is paired with
PlayerState (3) to distinguish a paused device from one actually playing.
Marble retains only display rows, the cluster timestamp and which song another
device is on in memory. An open
menu receives a change notification and reads the new rows locally. Opening
the menu never starts a connection or registers a player.

Opening the menu only reads local state. Without a live map or fresh cache,
choosing **Find devices** checks Spotify’s
[available devices](https://developer.spotify.com/documentation/web-api/reference/get-a-users-available-devices)
and checks playback only when a remote device is active and Marble is idle.
Successful lookups are reused for 10 seconds within the same sign-in. During a
429 wait the menu can display disabled rows up to two minutes old. Device
requests and transfers honour Retry-After, with a local 30-second pause if
no valid wait is given. The countdown never sends a request. These waits are
independent of Connect reporting, manual verification and FairPlay licence requests.

Picking a device uses the live connection when there is one, with the web player's
own requests (read from its code on 2026-12-28, build 702c8a60):

* `POST /connect-state/v1/player/command/from/{marble}/to/{device}` with
  `{"command":{"endpoint":"play"}}` for Marble's queue, as one page of songs under
  `spotify:internal:harmony-play-tracks`, or `"pause"` before carrying on here.
* `POST /connect-state/v1/connect/transfer/from/{marble}/to/{device}` when the music is
  already on another device and keeps its own queue.

Each is sent once. If Spotify refuses it (4xx), or there's no live connection, the
[Web API](https://developer.spotify.com/documentation/web-api/reference/transfer-a-users-playback)
is asked instead. After a timeout or a 5xx nothing else is sent, as it may have worked.
A 429 starts the wait above and never falls back. Tested against a fake server only.

## Live verification (macOS)

Enable the setting and start a Spotify song in Marble. Using the existing
authenticated session, check GET https://api.spotify.com/v1/me/player without
printing or exporting credentials. In a development build, invoke the one-shot
  diagnostic in Marble’s webview console: `await window.__TAURI_INTERNALS__.invoke("connect_verify")`.
  Verify the device name, track URI, is_playing
and progress_ms. Pause, seek, resume, and transfer playback to another device.
Check the Spotify connection status in Discord, without enabling Rich Presence.
Check opt-out, private session, local playback and sign-out. No synthetic plays.
