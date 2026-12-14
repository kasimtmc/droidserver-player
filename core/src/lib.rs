//! DroidServer Player'ın çekirdeği: DroidServer'ın müzik (Subsonic) ve video hizmetlerinin istemcileri, bağlantı
//! ayarları. Arayüzden bağımsızdır; ağ [`http::Http`] üzerinden geçer (uygulamada ureq, testlerde sahte istemci).

pub mod error;
pub mod http;
pub mod server;
pub mod subsonic;
pub mod url;
pub mod video;

pub use error::Error;
