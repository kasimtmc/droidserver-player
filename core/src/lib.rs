//! DroidServer Player'ın çekirdeği: DroidServer'ın müzik (Subsonic) ve video hizmetlerinin istemcileri, bağlantı
//! ayarları. Arayüzden bağımsızdır; ağ [`http::Http`] üzerinden geçer (uygulamada ureq, testlerde sahte istemci).

pub mod downloads;
pub mod error;
pub mod http;
pub mod progress;
pub mod queue;
pub mod server;
pub mod subsonic;
pub mod url;
pub mod video;

pub use error::Error;
