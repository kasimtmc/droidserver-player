# DroidServer Player

[Türkçe](README.md)

A free client for [DroidServer](https://github.com/kasimtmc/droidserver)'s music and video services: listen to and watch
the music and videos on your phone, at home and over the internet, from one app. Written in Rust with
[KompozR](https://github.com/kasimtmc/KompozR); the same code on Android and the desktop (Linux, Windows, macOS).

> **Status:** in development, no release yet. The plan is in DroidServer's
> [PLAN.md](https://github.com/kasimtmc/droidserver/blob/master/PLAN.md), Phase 28 (in Turkish).

## What you need

- A DroidServer with its music or video service on (Server → Music, Server → Video).
- **Music:** a music account opened on DroidServer's Music screen (separate from DroidServer's accounts). The app
  connects with the Subsonic API; the password never crosses the network (a salted hash on every request).
- **Video:** either an API key (the admin key or a named key covering every collection) or a folder's public address
  (`http://<server>/v/<token>/`). Files play as they are, without transcoding; where you left off is kept on the server
  and shared with your other devices.

## Layout

- [`core/`](core): the UI-free Rust core. DroidServer's Subsonic and video clients, connection settings; next the play
  queue, syncing where you left off, the cache and offline downloads. Its tests run without KompozR:
  `cargo test -p droidserver-player-core`.
- [`src/`](src): the UI with KompozR (Material 3) and playback (KompozR's player; ExoPlayer on Android).
- [`android/`](android): Android's Gradle project.

## Building

```sh
cargo run                                   # on the desktop
cargo test -p droidserver-player-core       # the core's tests
```

The Android package is built with KompozR's tool, from inside KompozR's repository:
`cargo xtask package android --manifest-path <this folder>/Cargo.toml`.

Trying the core against a real server (keys and passwords aren't printed):

```sh
DS_ORIGIN=http://192.168.1.20:8080 DS_VIDEO_KEY=… DS_MUSIC_USER=… DS_MUSIC_PASSWORD=… \
  cargo run -p droidserver-player-core --example probe
```

## License

GPLv3, see [LICENSE](LICENSE). KompozR is licensed under Apache 2.0.
