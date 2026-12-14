//! Adres yardımcıları: yüzde kodlama ve sorgu.

/// RFC 3986'nın ayrılmamış karakterleri dışındakileri kodlar (sorgu değeri ve yol bileşeni için).
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Yolu `/` korunarak kodlar.
pub fn encode_path(p: &str) -> String {
    p.split('/').map(encode).collect::<Vec<_>>().join("/")
}

/// `a=1&b=2` (değerler kodlanır).
pub fn query<'a>(pairs: impl IntoIterator<Item = (&'a str, String)>) -> String {
    pairs.into_iter().map(|(k, v)| format!("{k}={}", encode(&v))).collect::<Vec<_>>().join("&")
}

/// Sunucuya göre göreli adresi (`/api/...`) tam adrese çevirir; zaten tamsa olduğu gibi döner.
pub fn resolve(origin: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        href.to_owned()
    } else if let Some(rest) = href.strip_prefix('/') {
        format!("{}/{rest}", origin.trim_end_matches('/'))
    } else {
        format!("{}/{href}", origin.trim_end_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kodlama() {
        assert_eq!(encode("a b/ç&=+"), "a%20b%2F%C3%A7%26%3D%2B");
        assert_eq!(encode_path("Filmler/Ad (2020).mkv"), "Filmler/Ad%20%282020%29.mkv");
        assert_eq!(query([("u", "ali".into()), ("q", "a&b".into())]), "u=ali&q=a%26b");
    }

    #[test]
    fn cozme() {
        assert_eq!(resolve("http://h:8080/", "/api/x?key=1"), "http://h:8080/api/x?key=1");
        assert_eq!(resolve("http://h:8080", "v/t/a.mp4"), "http://h:8080/v/t/a.mp4");
        assert_eq!(resolve("http://h", "https://cdn/x"), "https://cdn/x");
    }
}
