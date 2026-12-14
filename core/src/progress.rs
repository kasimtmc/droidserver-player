//! Kalınan yer kuralları: video nereden başlasın, konum sunucuya ne zaman gönderilsin.

/// Kalınan yerden devam edilecek saniye: çok başta (< 10 sn), izlenmiş ya da sonuna gelinmiş (≥ %95) videoda baştan.
pub fn resume_from(position: Option<u32>, duration: u32, watched: bool) -> u32 {
    match position {
        Some(p) if !watched && p >= 10 && (duration == 0 || (p as u64) * 100 < (duration as u64) * 95) => p,
        _ => 0,
    }
}

/// Konumun sunucuya gönderilmesi: oynarken en çok [`Reporter::INTERVAL_SECS`]'de bir; duraklatınca, atlayınca ve
/// kapatınca hemen (aynı konumu yeniden göndermeden).
#[derive(Debug, Default)]
pub struct Reporter {
    last_sent: Option<(u32, u64)>,
}

impl Reporter {
    pub const INTERVAL_SECS: u64 = 15;

    /// Oynarken her tikte çağrılır ([`now`] saniye cinsinden saat). Gönderilecekse konumu döner.
    pub fn tick(&mut self, position: u32, now: u64) -> Option<u32> {
        let due = match self.last_sent {
            None => position > 0,
            Some((p, t)) => p != position && now.saturating_sub(t) >= Self::INTERVAL_SECS,
        };
        due.then(|| self.mark(position, now))
    }

    /// Duraklatma, atlama, kapatma: konum değiştiyse hemen. Hiç oynamadıysa (konum 0, gönderilmiş yok) gönderilmez:
    /// açılamayan video kalınan yeri silmesin.
    pub fn flush(&mut self, position: u32, now: u64) -> Option<u32> {
        let unchanged = self.last_sent.map(|(p, _)| p) == Some(position);
        let never_played = self.last_sent.is_none() && position == 0;
        (!unchanged && !never_played).then(|| self.mark(position, now))
    }

    fn mark(&mut self, position: u32, now: u64) -> u32 {
        self.last_sent = Some((position, now));
        position
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devam_yeri() {
        assert_eq!(resume_from(Some(600), 5400, false), 600);
        assert_eq!(resume_from(Some(5), 5400, false), 0, "çok başta");
        assert_eq!(resume_from(Some(5200), 5400, false), 0, "sonunda");
        assert_eq!(resume_from(Some(600), 5400, true), 0, "izlenmiş");
        assert_eq!(resume_from(Some(600), 0, false), 600, "süre bilinmiyor");
        assert_eq!(resume_from(None, 5400, false), 0);
    }

    #[test]
    fn gonderim() {
        let mut r = Reporter::default();
        assert_eq!(r.tick(0, 100), None, "başlamadan gönderilmez");
        assert_eq!(r.tick(1, 101), Some(1));
        assert_eq!(r.tick(10, 110), None);
        assert_eq!(r.tick(16, 116), Some(16));
        assert_eq!(r.flush(20, 118), Some(20), "duraklatınca hemen");
        assert_eq!(r.flush(20, 119), None, "aynı konum yeniden gönderilmez");
        assert_eq!(r.tick(20, 200), None, "duraklatılmışken");
        assert_eq!(r.tick(21, 201), Some(21));

        let mut r = Reporter::default();
        assert_eq!(r.flush(0, 5), None, "hiç oynamadı: kalınan yer silinmez");
        assert_eq!(r.flush(7, 6), Some(7));
        assert_eq!(r.flush(0, 7), Some(0), "başa sarıldı");
    }
}
