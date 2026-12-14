//! Çekirdeğin kullandığı en küçük HTTP yüzü. Uygulama [`UreqHttp`]'yi (özellik `net`) verir; testler kendi sahte
//! istemcisini.

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl Request {
    pub fn get(url: impl Into<String>) -> Self {
        Request { method: Method::Get, url: url.into(), headers: Vec::new(), body: None }
    }

    pub fn put_json(url: impl Into<String>, body: &serde_json::Value) -> Self {
        Request {
            method: Method::Put,
            url: url.into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: Some(body.to_string().into_bytes()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    /// 2xx değilse [`Error::Http`]; DroidServer'ın `{"message": …}` gövdesi iletiye alınır.
    pub fn ok(self) -> Result<Response> {
        if (200..300).contains(&self.status) {
            return Ok(self);
        }
        let message = serde_json::from_slice::<serde_json::Value>(&self.body)
            .ok()
            .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_owned));
        Err(Error::Http { status: self.status, message })
    }

    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        Ok(serde_json::from_slice(&self.body)?)
    }
}

/// HTTP istemcisi. Bloklar: arayüz iş parçacığında çağrılmamalı.
pub trait Http: Send + Sync {
    fn send(&self, request: Request) -> Result<Response>;
}

/// ureq ile gerçek istemci: HTTP hata kodları hata değil yanıt olarak döner ([`Response::ok`] denetler).
#[cfg(feature = "net")]
pub struct UreqHttp {
    agent: ureq::Agent,
}

#[cfg(feature = "net")]
impl UreqHttp {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(std::time::Duration::from_secs(10)))
            .timeout_global(Some(std::time::Duration::from_secs(60)))
            .user_agent(concat!("DroidServerPlayer/", env!("CARGO_PKG_VERSION")))
            .build();
        UreqHttp { agent: config.new_agent() }
    }
}

#[cfg(feature = "net")]
impl Default for UreqHttp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "net")]
impl Http for UreqHttp {
    fn send(&self, request: Request) -> Result<Response> {
        let net = |e: ureq::Error| Error::Network(e.to_string());
        let mut response = match request.method {
            Method::Get => {
                let mut r = self.agent.get(&request.url);
                for (k, v) in &request.headers {
                    r = r.header(k, v);
                }
                r.call().map_err(net)?
            }
            Method::Post | Method::Put => {
                let mut r = if request.method == Method::Post {
                    self.agent.post(&request.url)
                } else {
                    self.agent.put(&request.url)
                };
                for (k, v) in &request.headers {
                    r = r.header(k, v);
                }
                r.send(request.body.as_deref().unwrap_or_default()).map_err(net)?
            }
        };
        let status = response.status().as_u16();
        let body = response.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec().map_err(net)?;
        Ok(Response { status, body })
    }
}
