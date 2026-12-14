# DroidServer Player

[Türkçe](README.md)

A free client for [DroidServer](https://github.com/kasimtmc/droidserver)'s music and video services: listen to and watch
the music and videos on your phone, at home and over the internet, from one app. Written in Rust with
[KompozR](https://github.com/kasimtmc/KompozR); the same code on Android and the desktop (Linux, Windows, macOS).

> **Status:** early releases. The plan is in DroidServer's
> [PLAN.md](https://github.com/kasimtmc/droidserver/blob/master/PLAN.md), Phase 28 (in Turkish).

## Download

From the [Releases](https://github.com/kasimtmc/droidserver-player/releases) page:

- **Android** (10 and later): `droidserver-player-<version>-android-arm64-v8a.apk` for phones,
  `x86_64` for emulators. There is no package for 32-bit phones (`armeabi-v7a`) yet.
- **Linux** (x86_64): `droidserver-player-<version>-linux-x86_64.tar.gz`; unpack it and run `droidserver-player`.
  Playback needs GStreamer 1.22 or later with `gst-plugins-base` and `gst-plugins-good` (`gst-libav` for H.264).
- `SHA256SUMS` holds the files' checksums.

## What you need

- A DroidServer with its music or video service on (Server → Music, Server → Video).
- **Music:** a music account opened on DroidServer's Music screen (separate from DroidServer's accounts). The app
  connects with the Subsonic API; the password never crosses the network (a salted hash on every request).
- **Video:** either an API key (the admin key or a named key covering every collection) or a folder's public address
  (`http://<server>/v/<token>/`). Files play as they are, without transcoding; where you left off is kept on the server
  and shared with your other devices.

## Layout

- [`core/`](core): the UI-free Rust core. DroidServer's Subsonic and video clients, connection settings, the play queue,
  the rules for where you left off, offline downloads (resumed where they stopped). Its tests run without KompozR:
  `cargo test -p droidserver-player-core`.
- [`src/`](src): the UI with KompozR (Material 3) and playback (KompozR's player; ExoPlayer on Android, playing in the
  background, controlled from the notification and the lock screen). Music: artists, albums, playlists, starred,
  search, the queue (across devices, on the server). Video: folders, continue watching, subtitles, where you left off.
  Downloads: listening and watching offline.
- [`android/`](android): Android's Gradle project.

## Building

```sh
cargo run                                   # on the desktop
cargo test -p droidserver-player-core       # the core's tests
```

Android: with [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) and the Android SDK/NDK, `./gradlew assembleDebug` in
`android/` (`-Pkompozr.abis=arm64-v8a` for phones only).

Trying it headless (KompozR's script; settings under `XDG_DATA_HOME`):

```sh
KOMPOZ_HEADLESS=1 KOMPOZ_SCRIPT="realtime; sleep 2000; shot screen.png; quit" cargo run
```

Trying the core against a real server (keys and passwords aren't printed):

```sh
DS_ORIGIN=http://192.168.1.20:8080 DS_VIDEO_KEY=… DS_MUSIC_USER=… DS_MUSIC_PASSWORD=… \
  cargo run -p droidserver-player-core --example probe
```

## License

GPLv3, see [LICENSE](LICENSE). KompozR is licensed under Apache 2.0.
