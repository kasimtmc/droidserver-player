//! Sunucu ayarları: adres, müzik hesabı, video erişimi (API anahtarı ya da herkese açık adres).

use crate::store::Settings;
use crate::ui::{Bar, io, slot};
use droidserver_player_core::http::UreqHttp;
use droidserver_player_core::server::{
    MusicAccount, ServerConfig, VideoAccess, new_client_id, normalize_origin, parse_video_link,
};
use droidserver_player_core::subsonic::SubsonicClient;
use droidserver_player_core::video::VideoClient;
use kompoz::prelude::*;
use std::rc::Rc;
use std::sync::Arc;

/// Yazılanlardan ayar; yanlışsa neden.
fn build(
    origin: &str,
    user: &str,
    password: &str,
    video: &str,
    old: Option<&ServerConfig>,
) -> Result<ServerConfig, String> {
    let video = video.trim();
    // Yalnızca herkese açık adres yazıldıysa sunucu adresi ondan.
    let origin = if origin.trim().is_empty() && video.contains("/v/") {
        parse_video_link(video).map_err(|e| e.to_string())?.0
    } else {
        normalize_origin(origin).map_err(|e| e.to_string())?
    };
    let mut cfg = ServerConfig::new(&origin).map_err(|e| e.to_string())?;
    if let Some(old) = old {
        cfg.api_path = old.api_path.clone();
    }
    if !user.trim().is_empty() {
        if password.is_empty() {
            return Err("Müzik parolası gerekli".into());
        }
        cfg.music = Some(MusicAccount { user: user.trim().into(), password: password.into() });
    }
    if !video.is_empty() {
        cfg.video = Some(if video.contains("/v/") {
            let (o, token) = parse_video_link(video).map_err(|e| e.to_string())?;
            if o != cfg.origin {
                return Err(format!("Herkese açık adres başka bir sunucunun: {o}"));
            }
            // Aynı adres için cihaz kimliği korunur (kalınan yer onunla).
            let client = match old.and_then(|o| o.video.as_ref()) {
                Some(VideoAccess::Link { token: t, client }) if *t == token => client.clone(),
                _ => new_client_id(),
            };
            VideoAccess::Link { token, client }
        } else {
            VideoAccess::Key { key: video.into() }
        });
    }
    if cfg.music.is_none() && cfg.video.is_none() {
        return Err("Müzik hesabı ya da video erişimi gerekli".into());
    }
    Ok(cfg)
}

/// Ayarı sunucuya karşı dener: her hizmet için bir satır.
fn check(cfg: &ServerConfig) -> Vec<String> {
    let http = Arc::new(UreqHttp::new());
    let mut out = Vec::new();
    if let Some(m) = &cfg.music {
        let c = SubsonicClient::new(http.clone(), &cfg.origin, m.clone());
        out.push(match c.ping() {
            Ok(()) => "Müzik: bağlandı".into(),
            Err(e) => format!("Müzik: {e}"),
        });
    }
    if cfg.video.is_some() {
        out.push(match VideoClient::new(http, cfg).and_then(|c| c.folders()) {
            Ok(f) => format!("Video: bağlandı ({} klasör)", f.len()),
            Err(e) => format!("Video: {e}"),
        });
    }
    out
}

/// Video alanındaki yazı bir API anahtarı mı (herkese açık adres değil).
fn is_key(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && !t.contains("/v/") && !t.contains("://")
}

fn video_text(cfg: Option<&ServerConfig>) -> String {
    match cfg.and_then(|c| c.video.as_ref().map(|v| (c, v))) {
        Some((_, VideoAccess::Key { key })) => key.clone(),
        Some((c, VideoAccess::Link { token, .. })) => format!("{}/v/{token}/", c.origin),
        None => String::new(),
    }
}

#[kompozable]
pub fn SettingsScreen(settings: Settings, on_save: impl Fn(Settings) + 'static, on_back: Option<Rc<dyn Fn()>>) {
    let old = settings.server.clone();
    let mut origin = remember(mutable_state_of(old.as_ref().map(|c| c.origin.clone()).unwrap_or_default()));
    let mut user = remember(mutable_state_of(
        old.as_ref().and_then(|c| c.music.as_ref()).map(|m| m.user.clone()).unwrap_or_default(),
    ));
    let mut password = remember(mutable_state_of(
        old.as_ref().and_then(|c| c.music.as_ref()).map(|m| m.password.clone()).unwrap_or_default(),
    ));
    let mut video = remember(mutable_state_of(video_text(old.as_ref())));
    let mut message = remember(mutable_state_of(Vec::<String>::new()));
    let mut busy = remember(mutable_state_of(false));
    let scope = remember_coroutine_scope();
    let first = old.is_none();
    let scroll = remember_scroll_state();

    // Klavye açıkken alanlar onun üstünde kalsın (odaklanan alan kaydırılarak görünür).
    Column(
        modifier = Modifier.fill_max_size().ime_padding(),
        content = {
            Bar(if first { "DroidServer'a bağlan".to_string() } else { "Ayarlar".to_string() }, on_back.clone(), || {});
            Column(
                modifier = Modifier.fill_max_size().vertical_scroll(&scroll).padding(16.dp()),
                vertical_arrangement = Arrangement::spaced_by(12.dp()),
                content = {
                    if first {
                        Text(
                            "DroidServer'ın Müzik ve Video hizmetlerine bağlanır. Müzik için DroidServer'ın Müzik ekranında açılan hesabı, video için bir API anahtarını ya da klasörün herkese açık adresini yazın.",
                            style = MaterialTheme::typography().body_medium,
                        );
                    }
                    StringOutlinedTextField(
                        origin,
                        { origin = it },
                        modifier = Modifier.fill_max_width(),
                        label = slot(kompozable_lambda!(|| Text("Sunucu adresi"))),
                        placeholder = slot(kompozable_lambda!(|| Text("192.168.1.20:8080"))),
                        single_line = true,
                        keyboard_options =
                            KeyboardOptions { keyboard_type: KeyboardType::Uri, ..KeyboardOptions::Default },
                    );
                    Text("Müzik", style = MaterialTheme::typography().title_medium);
                    StringOutlinedTextField(
                        user,
                        { user = it },
                        modifier = Modifier.fill_max_width(),
                        label = slot(kompozable_lambda!(|| Text("Kullanıcı adı"))),
                        single_line = true,
                    );
                    StringOutlinedTextField(
                        password,
                        { password = it },
                        modifier = Modifier.fill_max_width(),
                        label = slot(kompozable_lambda!(|| Text("Parola"))),
                        single_line = true,
                        visual_transformation = PasswordVisualTransformation(),
                        keyboard_options =
                            KeyboardOptions { keyboard_type: KeyboardType::Password, ..KeyboardOptions::Default },
                    );
                    Text("Video", style = MaterialTheme::typography().title_medium);
                    StringOutlinedTextField(
                        video,
                        { video = it },
                        modifier = Modifier.fill_max_width(),
                        label = slot(kompozable_lambda!(|| Text("API anahtarı ya da herkese açık adres"))),
                        placeholder = slot(kompozable_lambda!(|| Text("http://…/v/…/"))),
                        single_line = true,
                        // Anahtar gizli, herkese açık adres açık.
                        visual_transformation =
                            if is_key(&video) { PasswordVisualTransformation() } else { VisualTransformation::None },
                    );
                    for line in message {
                        Text(line);
                    }
                    Row(
                        horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                        content = {
                            OutlinedButton(
                                enabled = !busy,
                                on_click = {
                                    match build(&origin, &user, &password, &video, old.as_ref()) {
                                        Err(e) => message = vec![e],
                                        Ok(cfg) => {
                                            busy = true;
                                            message = vec!["Deneniyor…".into()];
                                            scope.launch({
                                                message = io(move || check(&cfg)).await;
                                                busy = false;
                                            });
                                        }
                                    }
                                },
                                content = { Text("Dene") },
                            );
                            Button(
                                enabled = !busy,
                                on_click = {
                                    match build(&origin, &user, &password, &video, old.as_ref()) {
                                        Err(e) => message = vec![e],
                                        Ok(cfg) => {
                                            let s = Settings { server: Some(cfg) };
                                            s.save();
                                            on_save(s);
                                        }
                                    }
                                },
                                content = { Text("Kaydet") },
                            );
                        },
                    );
                },
            );
        },
    );
}
