//! The system clipboard, behind a trait so tests can script it.

use std::cell::RefCell;

#[derive(Debug, Clone, PartialEq)]
pub enum Clip {
    Text(String),
    Image {
        png: Vec<u8>,
        width: usize,
        height: usize,
    },
    Empty,
}

impl Clip {
    pub fn preview(&self) -> String {
        match self {
            Clip::Text(t) => {
                let lines = t.lines().count().max(1);
                format!("text {lines} line{}", if lines == 1 { "" } else { "s" })
            }
            Clip::Image { width, height, .. } => format!("image {width}x{height}"),
            Clip::Empty => "empty".into(),
        }
    }
}

pub trait Clipboard {
    fn read(&self) -> Result<Clip, String>;
    fn copy(&self, text: &str) -> Result<(), String>;
}

pub struct System;

impl Clipboard for System {
    /// An image wins over text, like in the web paste modal.
    fn read(&self) -> Result<Clip, String> {
        let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("clipboard: {e}"))?;
        if let Ok(image) = clipboard.get_image() {
            let png = encode_png(image.width, image.height, &image.bytes)?;
            return Ok(Clip::Image {
                png,
                width: image.width,
                height: image.height,
            });
        }
        match clipboard.get_text() {
            Ok(text) if !text.trim().is_empty() => Ok(Clip::Text(text)),
            _ => Ok(Clip::Empty),
        }
    }

    fn copy(&self, text: &str) -> Result<(), String> {
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_text(text.to_string()))
            .map_err(|e| format!("clipboard: {e}"))
    }
}

pub fn encode_png(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(rgba))
        .map_err(|e| format!("encoding png: {e}"))?;
    Ok(out)
}

pub struct Fake {
    pub clip: RefCell<Clip>,
    pub copied: RefCell<Vec<String>>,
}

impl Fake {
    pub fn new(clip: Clip) -> Self {
        Fake {
            clip: RefCell::new(clip),
            copied: RefCell::new(vec![]),
        }
    }
}

impl Clipboard for Fake {
    fn read(&self) -> Result<Clip, String> {
        Ok(self.clip.borrow().clone())
    }

    fn copy(&self, text: &str) -> Result<(), String> {
        self.copied.borrow_mut().push(text.to_string());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews() {
        assert_eq!(Clip::Text("a\nb\nc\n".into()).preview(), "text 3 lines");
        assert_eq!(Clip::Text("one".into()).preview(), "text 1 line");
        assert_eq!(
            Clip::Image {
                png: vec![],
                width: 640,
                height: 480
            }
            .preview(),
            "image 640x480"
        );
    }

    #[test]
    fn png_has_the_png_signature() {
        let png = encode_png(1, 1, &[255, 0, 0, 255]).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
