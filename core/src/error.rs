use std::fmt;

/// Çekirdeğin hataları. İletiler kullanıcıya gösterilebilir (Türkçe; arayüz çevirir).
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Ağ hatası (bağlanılamadı, zaman aşımı, TLS).
    Network(String),
    /// Sunucu HTTP hatası verdi; [`Error::Http::message`] varsa sunucunun iletisi.
    Http { status: u16, message: Option<String> },
    /// Subsonic hatası (`status: failed`): 40 yanlış kullanıcı/parola, 70 bulunamadı …
    Subsonic { code: i32, message: String },
    /// Yanıt beklenen biçimde değil.
    Format(String),
    /// Ayar eksik ya da geçersiz (örn. adres).
    Config(String),
}

impl Error {
    /// Kimlik hatası mı (yeniden giriş istenmeli)?
    pub fn is_auth(&self) -> bool {
        matches!(self, Error::Http { status: 401 | 403, .. } | Error::Subsonic { code: 40 | 41 | 44, .. })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Network(m) => write!(f, "Sunucuya ulaşılamadı: {m}"),
            Error::Http { status, message: Some(m) } => write!(f, "{m} (HTTP {status})"),
            Error::Http { status, message: None } => write!(f, "Sunucu hatası (HTTP {status})"),
            Error::Subsonic { code, message } => write!(f, "{message} (Subsonic {code})"),
            Error::Format(m) => write!(f, "Beklenmeyen yanıt: {m}"),
            Error::Config(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Format(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
