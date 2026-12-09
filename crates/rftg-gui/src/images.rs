//! Card images from the original `images.data` bundle.
//!
//! Format (see `load_image_bundle` in gui.c): the magic `RFTG`, then records
//! of a 1-byte type (0 end, 1 card + 4-char index, 2 card back, 3 goal +
//! 3-char index, 4 icon + 3-char index, 5 action card + 3-char index), an
//! 8-char NUL-padded decimal size and that many bytes of JPEG data.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Kind of image in the bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageKey {
    Card(usize),
    Back,
    Goal(usize),
    Icon(usize),
    Action(usize),
}

/// Raw (still compressed) images.
#[derive(Default)]
pub struct ImageBundle {
    pub raw: HashMap<ImageKey, Vec<u8>>,
}

/// Compile-time location of the bundle in the source tree.
const SOURCE_IMAGES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/images.data");

/// Candidate locations of `images.data`.
pub fn candidates(explicit: Option<&Path>) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(p) = explicit {
        if p.is_dir() {
            v.push(p.join("images.data"));
        } else {
            v.push(p.to_path_buf());
        }
    }
    if let Some(d) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()))
    {
        v.push(d.join("images.data"));
    }
    v.push(PathBuf::from("images.data"));
    v.push(PathBuf::from(SOURCE_IMAGES));
    v
}

fn parse_num(b: &[u8]) -> Option<usize> {
    let s: String = b
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as char)
        .collect();
    s.trim().parse().ok()
}

impl ImageBundle {
    /// Parse a bundle. Records after a malformed one are ignored.
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() < 4 || &data[..4] != b"RFTG" {
            return None;
        }
        let mut raw = HashMap::new();
        let mut i = 4;
        while i < data.len() {
            let t = data[i];
            i += 1;
            let key = match t {
                0 => break,
                1 => {
                    let k = ImageKey::Card(parse_num(data.get(i..i + 4)?)?);
                    i += 4;
                    k
                }
                2 => ImageKey::Back,
                3..=5 => {
                    let n = parse_num(data.get(i..i + 3)?)?;
                    i += 3;
                    match t {
                        3 => ImageKey::Goal(n),
                        4 => ImageKey::Icon(n),
                        _ => ImageKey::Action(n),
                    }
                }
                _ => break,
            };
            let size = parse_num(data.get(i..i + 8)?)?;
            i += 8;
            let Some(bytes) = data.get(i..i + size) else {
                break;
            };
            i += size;
            raw.entry(key).or_insert_with(|| bytes.to_vec());
        }
        // The bundle has no art for some cards (the promo home worlds) and
        // stores the card back in their place; drop those so the GUI draws
        // the named text card instead of an anonymous back.
        if let Some(back) = raw.get(&ImageKey::Back).cloned() {
            raw.retain(|k, v| !matches!(k, ImageKey::Card(_)) || *v != back);
        }
        Some(ImageBundle { raw })
    }

    /// Load the first bundle found.
    pub fn load(explicit: Option<&Path>) -> Option<(Self, PathBuf)> {
        for p in candidates(explicit) {
            if let Some(b) = std::fs::read(&p).ok().and_then(|data| Self::parse(&data)) {
                return Some((b, p));
            }
        }
        None
    }

    /// Decode one image to RGBA, optionally scaled down to `max_w` wide.
    pub fn decode(&self, key: ImageKey, max_w: Option<u32>) -> Option<(u32, u32, Vec<u8>)> {
        let bytes = self.raw.get(&key)?;
        let img = image::load_from_memory(bytes).ok()?;
        let img = match max_w {
            Some(w) if img.width() > w => img.thumbnail(w, u32::MAX),
            _ => img,
        };
        let rgba = img.to_rgba8();
        Some((rgba.width(), rgba.height(), rgba.into_raw()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_bundle_parses() {
        let Some((b, _)) = ImageBundle::load(None) else {
            return;
        };
        assert!(b.raw.contains_key(&ImageKey::Back));
        assert!(b.raw.contains_key(&ImageKey::Card(6)));
        let (w, h, px) = b.decode(ImageKey::Card(6), Some(186)).expect("decode");
        assert_eq!(px.len(), (w * h * 4) as usize);
        assert!(w <= 186 && h > w);
    }

    fn record(out: &mut Vec<u8>, head: &[u8], body: &[u8]) {
        out.extend_from_slice(head);
        out.extend_from_slice(format!("{:<8}", body.len()).as_bytes());
        out.extend_from_slice(body);
    }

    #[test]
    fn card_back_placeholders_are_dropped() {
        let mut data = b"RFTG".to_vec();
        record(&mut data, b"\x02", b"back");
        record(&mut data, b"\x010004", b"back");
        record(&mut data, b"\x010006", b"world");
        data.push(0);
        let b = ImageBundle::parse(&data).expect("parse");
        assert!(b.raw.contains_key(&ImageKey::Back));
        assert!(!b.raw.contains_key(&ImageKey::Card(4)));
        assert!(b.raw.contains_key(&ImageKey::Card(6)));
    }
}
