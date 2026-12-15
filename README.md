# DroidServer Player

<p align="center">
  <a href="https://github.com/kasimtmc/KompozR"><img src="https://raw.githubusercontent.com/kasimtmc/KompozR/main/docs/badges/kompozr-badge-animated.svg" alt="Powered by KompozR · Written in Rust"></a>
</p>

[English](README.en.md)

[DroidServer](https://plyground.org/droidserver/)'ın müzik ve video hizmetleri için ücretsiz istemci: telefondaki
müziklerinizi ve videolarınızı evde ve internetten tek uygulamadan dinleyin ve izleyin. Rust ve
[KompozR](https://github.com/kasimtmc/KompozR) ile yazılır; Android ve masaüstünde (Linux, Windows, macOS) aynı kod.

> **Durum:** ilk sürümler.

## İndirme

[Sürümler](https://github.com/kasimtmc/droidserver-player/releases) sayfasından:

- **Android** (10 ve üstü): `droidserver-player-<sürüm>-android-arm64-v8a.apk` telefonlar için,
  `x86_64` öykünücüler içindir. 32 bitlik telefonlar (`armeabi-v7a`) için paket şimdilik yok.
- **Linux** (x86_64): `droidserver-player-<sürüm>-linux-x86_64.tar.gz`; açıp `droidserver-player`'ı çalıştırın.
  Oynatma için GStreamer 1.22 ve üstü ile `gst-plugins-base`, `gst-plugins-good` gerekir (H.264 için `gst-libav`).
- `SHA256SUMS` dosyaların özetleridir.

## Ne gerekir?

- Müzik ya da video hizmeti açık bir DroidServer (Sunucu → Müzik, Sunucu → Video).
- **Müzik:** DroidServer'ın Müzik ekranında açılan bir müzik hesabı (DroidServer hesaplarından ayrıdır). Uygulama
  Subsonic API'siyle bağlanır; parola ağda gitmez (her istekte tuzlu özet).
- **Video:** ya bir API anahtarı (yönetici anahtarı ya da tüm koleksiyonları kapsayan adlı anahtar) ya da bir klasörün
  herkese açık adresi (`http://<sunucu>/v/<belirteç>/`). Dosyalar dönüştürülmeden oynatılır; kalınan yer sunucuda
  saklanır ve diğer cihazlarla paylaşılır.

## Yapı

- [`core/`](core): arayüzden bağımsız Rust çekirdeği. DroidServer'ın Subsonic ve video istemcileri, bağlantı ayarları,
  çalma kuyruğu, kalınan yer kuralları, çevrimdışı indirme (kaldığı yerden devam eder). Testleri KompozR'suz çalışır:
  `cargo test -p droidserver-player-core`.
- [`src/`](src): KompozR ile arayüz (Material 3) ve oynatma (KompozR'un oynatıcısı; Android'de ExoPlayer, arka planda
  çalar, bildirimde ve kilit ekranında denetlenir). Müzik: sanatçılar, albümler, çalma listeleri, yıldızlılar, arama,
  kuyruk (cihazlar arası, sunucuda). Video: klasörler, izlemeye devam, alt yazılar, kalınan yer. İndirilenler:
  çevrimdışı dinleme ve izleme.
- [`android/`](android): Android'in Gradle projesi.

## Derleme

```sh
cargo run                                   # masaüstünde
cargo test -p droidserver-player-core       # çekirdeğin testleri
```

Android: [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) ve Android SDK/NDK ile `android/` içinde
`./gradlew assembleDebug` (yalnızca telefon için `-Pkompozr.abis=arm64-v8a`).

Ekransız deneme (KompozR'un betiği; ayarlar `XDG_DATA_HOME` altında):

```sh
KOMPOZ_HEADLESS=1 KOMPOZ_SCRIPT="realtime; sleep 2000; shot ekran.png; quit" cargo run
```

Gerçek bir sunucuya karşı çekirdek denemesi (anahtar ve parola yazdırılmaz):

```sh
DS_ORIGIN=http://192.168.1.20:8080 DS_VIDEO_KEY=… DS_MUSIC_USER=… DS_MUSIC_PASSWORD=… \
  cargo run -p droidserver-player-core --example probe
```

## Lisans

GPLv3, bkz. [LICENSE](LICENSE). KompozR Apache 2.0 lisanslıdır.
