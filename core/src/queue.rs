//! Çalma kuyruğu: şarkılar, çalan ve konumu. Diske (JSON) yazılır, sunucuyla (`savePlayQueue`/`getPlayQueue`)
//! cihazlar arası eşitlenir. Oynatma KompozR'un oynatıcısındadır; kuyruk onun listesinin kaynağıdır.

use crate::subsonic::{PlayQueue, Song};
use serde::{Deserialize, Serialize};

/// Kaydedilmiş kuyruk (şarkının sunucudaki kimliği ve ekranda gösterilecek bilgileri).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    pub items: Vec<QueueItem>,
    /// Çalan öğe; kuyruk boşsa `None`.
    pub current: Option<usize>,
    /// Çalanın konumu (milisaniye).
    pub position_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub cover_art: Option<String>,
    /// Saniye.
    pub duration: u32,
}

impl From<&Song> for QueueItem {
    fn from(s: &Song) -> Self {
        QueueItem {
            id: s.id.clone(),
            title: s.title.clone(),
            artist: s.artist.clone(),
            album: s.album.clone(),
            cover_art: s.cover_art.clone(),
            duration: s.duration,
        }
    }
}

impl Queue {
    /// Yeni kuyruk: [`songs`], [`start`]'tan başlayarak.
    pub fn play(songs: &[Song], start: usize) -> Self {
        let items: Vec<QueueItem> = songs.iter().map(QueueItem::from).collect();
        let current = (!items.is_empty()).then(|| start.min(items.len() - 1));
        Queue { items, current, position_ms: 0 }
    }

    pub fn current_item(&self) -> Option<&QueueItem> {
        self.current.and_then(|i| self.items.get(i))
    }

    /// Çalandan hemen sonra çalınacak (kuyruk boşsa çalmaya başlar).
    pub fn play_next(&mut self, songs: &[Song]) {
        let at = self.current.map_or(self.items.len(), |c| c + 1);
        self.items.splice(at..at, songs.iter().map(QueueItem::from));
        if self.current.is_none() && !self.items.is_empty() {
            self.current = Some(0);
        }
    }

    /// Sona ekler.
    pub fn append(&mut self, songs: &[Song]) {
        self.items.extend(songs.iter().map(QueueItem::from));
        if self.current.is_none() && !self.items.is_empty() {
            self.current = Some(0);
        }
    }

    /// Öğeyi çıkarır; çalan çıkarılırsa sıradaki çalan olur.
    pub fn remove(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        self.items.remove(index);
        self.current = match self.current {
            _ if self.items.is_empty() => None,
            Some(c) if index < c => Some(c - 1),
            Some(c) if index == c => {
                self.position_ms = 0;
                Some(c.min(self.items.len() - 1))
            }
            c => c,
        };
    }

    /// Öğeyi [`from`]'dan [`to`]'ya taşır; çalan aynı öğe kalır.
    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        self.current = self.current.map(|c| match c {
            c if c == from => to,
            c if from < c && c <= to => c - 1,
            c if to <= c && c < from => c + 1,
            c => c,
        });
    }

    /// Oynatıcı başka öğeye geçti (konum sıfırlanır).
    pub fn set_current(&mut self, index: usize) {
        if index < self.items.len() {
            self.current = Some(index);
            self.position_ms = 0;
        }
    }

    /// Sunucuya kaydedilecek biçim: kimlikler, çalan ve konumu.
    pub fn to_server(&self) -> (Vec<String>, Option<String>, u64) {
        (self.items.iter().map(|i| i.id.clone()).collect(), self.current_item().map(|i| i.id.clone()), self.position_ms)
    }

    /// Sunucudaki kuyruktan (başka cihazda bırakılan yerden devam).
    pub fn from_server(q: &PlayQueue) -> Self {
        let mut queue = Queue::play(&q.songs, 0);
        if let Some(i) = q.current.as_ref().and_then(|c| q.songs.iter().position(|s| &s.id == c)) {
            queue.current = Some(i);
            queue.position_ms = q.position;
        }
        queue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str) -> Song {
        serde_json::from_value(serde_json::json!({"id": id, "title": id.to_uppercase(), "duration": 100})).unwrap()
    }

    fn ids(q: &Queue) -> Vec<&str> {
        q.items.iter().map(|i| i.id.as_str()).collect()
    }

    #[test]
    fn calma_ve_ekleme() {
        let mut q = Queue::play(&[song("a"), song("b"), song("c")], 1);
        assert_eq!((q.current, q.current_item().unwrap().title.as_str()), (Some(1), "B"));
        q.play_next(&[song("x")]);
        assert_eq!(ids(&q), ["a", "b", "x", "c"]);
        q.append(&[song("y")]);
        assert_eq!(ids(&q), ["a", "b", "x", "c", "y"]);
        assert_eq!(Queue::play(&[], 3).current, None);
        assert_eq!(Queue::play(&[song("a")], 9).current, Some(0));
        let mut empty = Queue::default();
        empty.append(&[song("a")]);
        assert_eq!(empty.current, Some(0));
    }

    #[test]
    fn cikarma_ve_tasima() {
        let mut q = Queue::play(&[song("a"), song("b"), song("c"), song("d")], 2);
        q.position_ms = 5000;
        q.remove(0);
        assert_eq!((ids(&q), q.current, q.position_ms), (vec!["b", "c", "d"], Some(1), 5000));
        q.remove(1);
        assert_eq!((ids(&q), q.current, q.position_ms), (vec!["b", "d"], Some(1), 0));
        q.remove(1);
        assert_eq!(q.current, Some(0));
        q.remove(0);
        assert_eq!(q.current, None);

        let mut q = Queue::play(&[song("a"), song("b"), song("c"), song("d")], 1);
        q.move_item(1, 3);
        assert_eq!((ids(&q), q.current), (vec!["a", "c", "d", "b"], Some(3)));
        q.move_item(0, 2);
        assert_eq!((ids(&q), q.current), (vec!["c", "d", "a", "b"], Some(3)));
        q.move_item(3, 0);
        assert_eq!((ids(&q), q.current), (vec!["b", "c", "d", "a"], Some(0)));
        q.move_item(2, 1);
        assert_eq!((ids(&q), q.current), (vec!["b", "d", "c", "a"], Some(0)));
        q.move_item(9, 0);
        assert_eq!(ids(&q), ["b", "d", "c", "a"]);
    }

    #[test]
    fn sunucuyla_eslesme() {
        let mut q = Queue::play(&[song("a"), song("b")], 1);
        q.position_ms = 42_000;
        assert_eq!(q.to_server(), (vec!["a".into(), "b".into()], Some("b".into()), 42_000));
        let server = PlayQueue {
            songs: vec![song("a"), song("b")],
            current: Some("b".into()),
            position: 42_000,
            changed_by: None,
        };
        let back = Queue::from_server(&server);
        assert_eq!((back.current, back.position_ms), (Some(1), 42_000));
        let unknown = PlayQueue { current: Some("zz".into()), ..server };
        assert_eq!((Queue::from_server(&unknown).current, Queue::from_server(&unknown).position_ms), (Some(0), 0));
        let json = serde_json::to_string(&q).unwrap();
        assert_eq!(serde_json::from_str::<Queue>(&json).unwrap(), q);
    }
}
