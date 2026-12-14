//! Bir DroidServer'a bağlantı ayarları: adres, müzik hesabı (Subsonic) ve video erişimi.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};

/// Bağlantı ayarı. Uygulama bunu kendi klasöründe saklar (parola ve anahtar dahil: telefonun uygulamaya özel alanı).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    /// Sunucunun kökü, yolsuz: `http://192.168.0.60:8080`, `https://ornek.duckdns.org`.
    pub origin: String,
    /// DroidServer'ın API yolu (`server.basePath`), çoğunlukla `/api`.
    #[serde(default = "default_api_path")]
    pub api_path: String,
    #[serde(default)]
    pub music: Option<MusicAccount>,
    #[serde(default)]
    pub video: Option<VideoAccess>,
}

fn default_api_path() -> String {
    "/api".into()
}

/// Müzik hesabı: DroidServer'ın Müzik ekranında açılan Subsonic hesabı (DroidServer hesaplarından ayrı).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MusicAccount {
    pub user: String,
    pub password: String,
}

/// Video erişimi: API anahtarı (tüm klasörler) ya da tek klasörün herkese açık adresi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum VideoAccess {
    Key {
        key: String,
    },
    /// `/v/<token>/`; [`VideoAccess::Link::client`] kalınan yerin bu cihazdaki kimliği.
    Link {
        token: String,
        client: String,
    },
}

impl ServerConfig {
    pub fn new(origin: &str) -> Result<Self> {
        Ok(ServerConfig { origin: normalize_origin(origin)?, api_path: default_api_path(), music: None, video: None })
    }

    /// `<origin><api_path>`
    pub fn api(&self) -> String {
        format!("{}/{}", self.origin, self.api_path.trim_matches('/'))
    }
}

/// Kullanıcının yazdığı adresi köke çevirir: şema yoksa `http://`, yol ve sondaki `/` atılır.
pub fn normalize_origin(input: &str) -> Result<String> {
    let s = input.trim();
    if s.is_empty() {
        return Err(Error::Config("Sunucu adresi gerekli".into()));
    }
    let (scheme, rest) = match s.split_once("://") {
        Some((sc, r)) => (sc.to_ascii_lowercase(), r),
        None => ("http".into(), s),
    };
    if scheme != "http" && scheme != "https" {
        return Err(Error::Config(format!("Adres http:// ya da https:// ile başlamalı: {s}")));
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || host.contains(char::is_whitespace) || host.contains('@') {
        return Err(Error::Config(format!("Geçersiz sunucu adresi: {s}")));
    }
    Ok(format!("{scheme}://{host}"))
}

/// Herkese açık video adresinden (`http://h:8080/v/<token>/…`) kök ve belirteç.
pub fn parse_video_link(input: &str) -> Result<(String, String)> {
    let s = input.trim();
    let origin = normalize_origin(s)?;
    let path = s.split_once("://").map_or(s, |(_, r)| r);
    let path = path.split_once('/').map_or("", |(_, p)| p);
    let mut parts = path.split(['/', '?', '#']);
    match (parts.next(), parts.next()) {
        (Some("v"), Some(token))
            if !token.is_empty() && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
        {
            Ok((origin, token.to_owned()))
        }
        _ => Err(Error::Config("Herkese açık video adresi …/v/<belirteç>/ biçiminde olmalı".into())),
    }
}

/// Herkese açık adreste kalınan yerin cihaz kimliği (sunucunun kuralı: harf, rakam, - _; en çok 64).
pub fn new_client_id() -> String {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).expect("rastgele sayı üreteci");
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("player-{hex}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adres() {
        assert_eq!(normalize_origin("192.168.0.60:8080").unwrap(), "http://192.168.0.60:8080");
        assert_eq!(normalize_origin(" HTTPS://ornek.org/api/ ").unwrap(), "https://ornek.org");
        assert!(normalize_origin("ftp://x").is_err());
        assert!(normalize_origin("").is_err());
        assert!(normalize_origin("http://u:p@h").is_err());
        let c = ServerConfig::new("h:8080").unwrap();
        assert_eq!(c.api(), "http://h:8080/api");
    }

    #[test]
    fn video_adresi() {
        assert_eq!(
            parse_video_link("http://h:8080/v/abcDEF_12-x/Film/a.mp4").unwrap(),
            ("http://h:8080".into(), "abcDEF_12-x".into())
        );
        assert_eq!(parse_video_link("h/v/tok/").unwrap(), ("http://h".into(), "tok".into()));
        assert!(parse_video_link("http://h/api/_video").is_err());
        assert!(parse_video_link("http://h/v/").is_err());
        let id = new_client_id();
        assert!(id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    }

    #[test]
    fn json() {
        let mut c = ServerConfig::new("h").unwrap();
        c.video = Some(VideoAccess::Link { token: "t".into(), client: "c".into() });
        let s = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<ServerConfig>(&s).unwrap(), c);
        assert!(s.contains(r#""type":"link""#));
    }
}
