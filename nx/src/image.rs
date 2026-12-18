//! Minimal image sniffing (C08/F10) — format detect only; no full decode yet.

#![cfg(feature = "alloc")]

extern crate alloc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    Webp,
    Unknown,
}

/// Detect container format from magic bytes (safe, no decode).
pub fn sniff(data: &[u8]) -> ImageFormat {
    if data.len() >= 8 && data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return ImageFormat::Png;
    }
    if data.len() >= 3 && data[0] == 0xff && data[1] == 0xd8 && data[2] == 0xff {
        return ImageFormat::Jpeg;
    }
    if data.len() >= 6 && (data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")) {
        return ImageFormat::Gif;
    }
    if data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        return ImageFormat::Webp;
    }
    ImageFormat::Unknown
}

/// PNG IHDR width/height if present (big-endian at offset 16/20 after 8-byte sig + 8-byte chunk hdr).
pub fn png_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if sniff(data) != ImageFormat::Png || data.len() < 24 {
        return None;
    }
    // bytes 12..16 should be "IHDR"
    if &data[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_png_jpeg_gif() {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&[0, 0, 0, 13]); // length
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&10u32.to_be_bytes());
        png.extend_from_slice(&20u32.to_be_bytes());
        assert_eq!(sniff(&png), ImageFormat::Png);
        assert_eq!(png_dimensions(&png), Some((10, 20)));
        assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]), ImageFormat::Jpeg);
        assert_eq!(sniff(b"GIF89a...."), ImageFormat::Gif);
        let mut webp = b"RIFF".to_vec();
        webp.extend_from_slice(&12u32.to_le_bytes());
        webp.extend_from_slice(b"WEBP");
        assert_eq!(sniff(&webp), ImageFormat::Webp);
    }
}
