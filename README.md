# DroidServer Player

[English](README.en.md)

[DroidServer](https://github.com/kasimtmc/droidserver)'ın müzik ve video hizmetleri için ücretsiz istemci: telefondaki
müziklerinizi ve videolarınızı evde ve internetten tek uygulamadan dinleyin ve izleyin. Rust ve
[KompozR](https://github.com/kasimtmc/KompozR) ile yazılır; Android ve masaüstünde (Linux, Windows, macOS) aynı kod.

> **Durum:** geliştiriliyor, henüz sürüm yok. Yapılacaklar DroidServer'ın
> [PLAN.md](https://github.com/kasimtmc/droidserver/blob/master/PLAN.md) dosyasında, Faz 28.

## Ne gerekir?

- Müzik ya da video hizmeti açık bir DroidServer (Sunucu → Müzik, Sunucu → Video).
- **Müzik:** DroidServer'ın Müzik ekranında açılan bir müzik hesabı (DroidServer hesaplarından ayrıdır). Uygulama
  Subsonic API'siyle bağlanır; parola ağda gitmez (her istekte tuzlu özet).
- **Video:** ya bir API anahtarı (yönetici anahtarı ya da tüm koleksiyonları kapsayan adlı anahtar) ya da bir klasörün
  herkese açık adresi (`http://<sunucu>/v/<belirteç>/`). Dosyalar dönüştürülmeden oynatılır; kalınan yer sunucuda
  saklanır ve diğer cihazlarla paylaşılır.

## Yapı

- [`core/`](core): arayüzden bağımsız Rust çekirdeği. DroidServer'ın Subsonic ve video istemcileri, bağlantı ayarları;
  sırada çalma kuyruğu, kalınan yerin eşitlenmesi, önbellek ve çevrimdışı indirme. Testleri KompozR'suz çalışır:
  `cargo test -p droidserver-player-core`.
- [`src/`](src): KompozR ile arayüz (Material 3) ve oynatma (KompozR'un oynatıcısı; Android'de ExoPlayer).
- [`android/`](android): Android'in Gradle projesi.

## Derleme

```sh
cargo run                                   # masaüstünde
cargo test -p droidserver-player-core       # çekirdeğin testleri
```

Android paketi KompozR'un aracıyla, KompozR deposunun içinden:
`cargo xtask package android --manifest-path <bu klasör>/Cargo.toml`.

Gerçek bir sunucuya karşı çekirdek denemesi (anahtar ve parola yazdırılmaz):

```sh
DS_ORIGIN=http://192.168.1.20:8080 DS_VIDEO_KEY=… DS_MUSIC_USER=… DS_MUSIC_PASSWORD=… \
  cargo run -p droidserver-player-core --example probe
```

## Lisans

GPLv3, bkz. [LICENSE](LICENSE). KompozR Apache 2.0 lisanslıdır.
