use crate::media::Picture;
use chrono::Local;
use eframe::egui::TextBuffer;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, ops::Range};

pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const UNDERLINE: u8 = 4;
pub const STRIKE: u8 = 8;
pub const BULLET: u8 = 16;
pub const CHECK: u8 = 32;
pub const MAX_NOTES: usize = 100_000;
pub const MAX_TEXT: usize = 160_000;
pub const MAX_MEDIA: usize = 60 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct Rich {
    pub text: String,
    pub style: Vec<u8>,
    #[serde(skip)]
    pub typing: Option<u8>,
}
impl Rich {
    pub fn from(text: &str) -> Self {
        let mut r = Self {
            text: text.into(),
            style: vec![0; text.chars().count()],
            typing: None,
        };
        if let Some((head, _)) = text.split_once('\n') {
            r.style[..head.chars().count()].fill(BOLD);
        }
        r
    }
    pub fn at(&self, index: usize) -> u8 {
        self.style
            .get(index.saturating_sub(1))
            .copied()
            .unwrap_or_default()
    }
    pub fn active(&self, range: Range<usize>) -> u8 {
        if range.is_empty() {
            self.typing.unwrap_or_else(|| self.at(range.start))
        } else {
            self.style
                .get(range)
                .unwrap_or_default()
                .iter()
                .fold(15, |a, b| a & b)
        }
    }
    pub fn toggle(&mut self, mut range: Range<usize>, flag: u8) -> Range<usize> {
        range.start = range.start.min(self.style.len());
        range.end = range.end.min(self.style.len()).max(range.start);
        if flag == BULLET || flag == CHECK {
            return self.list(range, flag);
        }
        let current = self.active(range.clone());
        if range.is_empty() {
            self.typing = Some(current ^ flag);
        } else {
            for s in &mut self.style[range.clone()] {
                if current & flag != 0 {
                    *s &= !flag;
                } else {
                    *s |= flag;
                }
            }
            self.typing = None;
        }
        range
    }
    pub fn line(&self, i: usize) -> usize {
        let prefix = self.char_range(0..i.min(self.style.len()));
        prefix.chars().rev().take_while(|c| *c != '\n').count()
    }
    pub fn prefix(&self, i: usize) -> &'static str {
        for tag in ["• ", "☐ ", "☑ "] {
            if self.char_range(i..(i + 2).min(self.style.len())) == tag {
                return tag;
            }
        }
        ""
    }
    fn list(&mut self, range: Range<usize>, flag: u8) -> Range<usize> {
        let start = range.start - self.line(range.start);
        // Do one linear pass even for notes containing thousands of short lines.
        let chars: Vec<char> = self.text.chars().collect();
        let mut points = vec![start];
        for (i, ch) in chars
            .iter()
            .enumerate()
            .take(range.end.saturating_sub(1))
            .skip(start)
        {
            if *ch == '\n' {
                points.push(i + 1);
            }
        }
        let marker = |i: usize| match chars.get(i..i + 2) {
            Some(['•', ' ']) => BULLET,
            Some(['☐' | '☑', ' ']) => CHECK,
            _ => 0,
        };
        let remove = points.iter().all(|i| marker(*i) == flag);
        let mut a = range.start;
        let mut b = range.end;
        let mut delta = 0isize;
        let mut pos = 0;
        let mut text = String::with_capacity(self.text.len());
        let mut styles = Vec::with_capacity(chars.len());
        for i in points {
            text.extend(&chars[pos..i]);
            styles.extend_from_slice(&self.style[pos..i]);
            let at = i.saturating_add_signed(delta);
            let take = if marker(i) == 0 { 0 } else { 2 };
            let add = if remove { 0 } else { 2 };
            let adjust = |index: usize| {
                if index < at {
                    index
                } else {
                    index.saturating_sub(take).max(at) + add
                }
            };
            a = adjust(a);
            b = adjust(b);
            delta += add as isize - take as isize;
            pos = i + take;
            if !remove && marker(i) == flag {
                // Extending a checklist must not reset completed tasks.
                text.extend(&chars[i..pos]);
                styles.extend_from_slice(&self.style[i..pos]);
            } else if !remove {
                text.push_str(if flag == BULLET { "• " } else { "☐ " });
                styles.extend([self.typing.unwrap_or_else(|| self.at(i)); 2]);
            }
        }
        text.extend(&chars[pos..]);
        styles.extend_from_slice(&self.style[pos..]);
        self.text = text;
        self.style = styles;
        a..b
    }
    pub fn tick(&mut self, i: usize) {
        let ch = match self.prefix(i) {
            "☐ " => "☑",
            "☑ " => "☐",
            _ => return,
        };
        let j = self.byte_index_from_char_index(i);
        self.text.replace_range(j..j + 3, ch);
    }
    pub fn next_item(&mut self, i: usize) -> Option<usize> {
        let offset = self.line(i);
        let tag = self.prefix(i - offset);
        if tag.is_empty() || offset < 2 {
            return None;
        }
        if offset == 2
            && (i == self.style.len() || matches!(self.char_range(i..i + 1), "\n" | "\r"))
        {
            self.delete_char_range(i - 2..i);
            return Some(i - 2);
        }
        let new = if tag == "• " { "\n• " } else { "\n☐ " };
        Some(i + self.insert_text(new, i))
    }
}
impl TextBuffer for Rich {
    fn is_mutable(&self) -> bool {
        true
    }
    fn as_str(&self) -> &str {
        &self.text
    }
    fn insert_text(&mut self, text: &str, index: usize) -> usize {
        let i = index.min(self.style.len());
        let mark = self.typing.unwrap_or_else(|| self.at(i));
        let byte = self.byte_index_from_char_index(i);
        self.text.insert_str(byte, text);
        let n = text.chars().count();
        self.style.splice(i..i, std::iter::repeat_n(mark, n));
        n
    }
    fn delete_char_range(&mut self, r: Range<usize>) {
        let start = r.start.min(self.style.len());
        let end = r.end.min(self.style.len()).max(start);
        let bytes = self.byte_index_from_char_index(start)..self.byte_index_from_char_index(end);
        self.text.replace_range(bytes, "");
        self.style.drain(start..end);
    }
    fn clear(&mut self) {
        self.text.clear();
        self.style.clear();
        self.typing = None;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    pub doc: Rich,
    pub color: usize,
    pub edited: i64,
    pub pinned: bool,
    pub open: bool,
    pub pos: Option<[f32; 2]>,
    pub size: [f32; 2],
    pub images: Vec<Picture>,
    #[serde(default)]
    pub sample: bool,
}
impl Note {
    pub fn new(id: u64, color: usize) -> Self {
        Self {
            id,
            doc: Rich::default(),
            color,
            edited: now(),
            pinned: false,
            open: true,
            pos: None,
            size: [300., 300.],
            images: vec![],
            sample: false,
        }
    }
    pub fn touch(&mut self) {
        self.sample = false;
        self.edited = now();
    }
    pub fn empty(&self) -> bool {
        self.doc.text.trim().is_empty() && self.images.is_empty()
    }
}
pub fn now() -> i64 {
    Local::now().timestamp_millis()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Book {
    pub version: u8,
    pub next: u64,
    pub notes: Vec<Note>,
    pub dark: bool,
    pub confirm: bool,
    pub default_color: usize,
    pub font: u8,
    pub top: bool,
    pub dock: bool,
    pub remember: bool,
    pub list_pos: Option<[f32; 2]>,
    pub list_height: Option<f32>,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            version: 1,
            next: 1,
            notes: vec![],
            dark: false,
            confirm: true,
            default_color: 0,
            font: 16,
            top: false,
            dock: false,
            remember: true,
            list_pos: None,
            list_height: None,
        }
    }
}
impl Book {
    /// v1.0.0 marked its three bundled notes. Never discard an edited note,
    /// a lookalike created by the user or a note containing an attachment.
    pub fn clean_legacy_notes(&mut self) -> bool {
        let before = self.notes.len();
        self.notes.retain(|n| {
            if !n.sample || n.pinned || !n.images.is_empty() {
                return true;
            }
            let original = match (n.id, n.color) {
                (1, 0) => "Willkommen bei StickyCraft!\nÖffne einen Zettel mit einem Klick.\nMit Strg + N erstellst du eine Notiz.",
                (2, 1) => "Einkaufsliste\n☐ Frisches Brot\n☐ Hafermilch\n☑ Kaffeebohnen",
                (3, 3) => "Ideen fürs Wochenende\nRadtour am See, danach ein Picknick\nmit Freunden im Park.",
                _ => return true,
            };
            n.doc != Rich::from(original)
        });
        self.notes.len() != before
    }

    pub fn take_id(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        id
    }
    pub fn get(&self, id: u64) -> Option<&Note> {
        self.notes.iter().find(|x| x.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Note> {
        self.notes.iter_mut().find(|x| x.id == id)
    }
    pub fn create(&mut self, color: usize) -> u64 {
        let id = self.take_id();
        self.notes.push(Note::new(id, color));
        id
    }
    // Positions are used only during the current render pass. This avoids
    // searching the entire book by ID again for every off-screen card.
    pub fn filtered_indices(&self, q: &str, filter: Option<usize>) -> Vec<usize> {
        let q = q.trim().to_lowercase();
        let mut items = self
            .notes
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                filter.is_none_or(|c| n.color == c)
                    && (q.is_empty() || n.doc.text.to_lowercase().contains(&q))
            })
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        items.sort_unstable_by_key(|&index| {
            let n = &self.notes[index];
            std::cmp::Reverse((n.pinned, n.edited, n.id))
        });
        items
    }
    pub fn media_bytes(&self) -> usize {
        self.notes
            .iter()
            .flat_map(|x| x.images.iter())
            .map(Picture::bytes_len)
            .sum()
    }
    pub fn attach(&mut self, id: u64, image: Picture) -> Result<(), String> {
        if self.media_bytes() + image.bytes_len() > MAX_MEDIA {
            return Err("Der Bildspeicher ist voll (60 MiB). Entferne zuerst ein Bild.".into());
        }
        let n = self.get_mut(id).ok_or("Notiz fehlt.")?;
        n.images.push(image);
        n.touch();
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        let mut valid = |id| id > 0 && id < self.next && ids.insert(id);
        let check = |p: Option<[f32; 2]>| {
            p.is_none_or(|p| p.iter().all(|c| c.is_finite() && c.abs() < 1_000_000.))
        };
        if self.version != 1
            || self.next == 0
            || self.next > i64::MAX as u64
            || self.default_color >= 7
            || !(12..=28).contains(&self.font)
            || !check(self.list_pos)
            || self
                .list_height
                .is_some_and(|h| !(120.0..=32768.).contains(&h))
        {
            return Err("Diese Version oder Einstellung wird nicht unterstützt.".into());
        }
        if self.media_bytes() > MAX_MEDIA || self.notes.len() > MAX_NOTES {
            return Err("Datei zu groß.".into());
        }
        for n in &self.notes {
            if !valid(n.id)
                || n.color >= 7
                || n.doc.style.len() > MAX_TEXT
                || n.doc.style.len() != n.doc.text.chars().count()
                || n.doc.style.iter().any(|v| *v > 15)
                || !check(n.pos)
                || n.size.iter().any(|c| !(100.0..=32768.).contains(c))
                || n.images.iter().any(|i| !valid(i.id))
            {
                return Err("Ungültige Notizdaten. Bitte die Sicherung prüfen.".into());
            }
        }
        Ok(())
    }
    pub fn merge(&mut self, mut other: Book) -> Result<usize, String> {
        other.validate()?;
        other.clean_legacy_notes();
        if self.media_bytes() + other.media_bytes() > MAX_MEDIA
            || self.notes.len() + other.notes.len() > MAX_NOTES
        {
            return Err("Zu wenig Platz für diesen Import.".into());
        }
        // Image decoding and normalization happen during deserialization.
        let count = other.notes.len();
        for mut n in other.notes.drain(..) {
            n.id = self.take_id();
            n.open = false;
            n.pos = None;
            n.size = [300., 300.];
            n.sample = false;
            for pic in &mut n.images {
                pic.id = self.take_id();
            }
            self.notes.push(n);
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applying_a_checklist_to_a_mixed_selection_preserves_completed_items() {
        let mut d = Rich::from("☑ Öl\nButter\n☐ 魚");
        d.style[0] = STRIKE;
        d.style[12] = UNDERLINE;
        let range = d.toggle(0..d.style.len(), CHECK);
        assert_eq!(d.text, "☑ Öl\n☐ Butter\n☐ 魚");
        assert_eq!(d.style[0], STRIKE);
        assert_eq!(d.style[14], UNDERLINE);
        assert_eq!(range, 2..d.style.len());
        d.toggle(range, CHECK);
        assert_eq!(d.text, "Öl\nButter\n魚");
    }

    #[test]
    fn empty_task_ends_the_list_before_a_windows_line_break() {
        let mut d = Rich::from("☐ \r\nNächste Zeile");
        assert_eq!(d.next_item(2), Some(0));
        assert_eq!(d.text, "\r\nNächste Zeile");
    }
}
