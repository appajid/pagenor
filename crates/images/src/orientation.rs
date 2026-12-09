//! Bounded JPEG header inspection shared by density, raster and PDF placement.
use image::metadata::Orientation;

pub(crate) fn segments(bytes: &[u8], mut visit: impl FnMut(u8, &[u8]) -> bool) {
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return;
    }
    let mut at = 2usize;
    for _ in 0..512 {
        if bytes.get(at) != Some(&0xff) {
            return;
        }
        while bytes.get(at) == Some(&0xff) {
            at += 1;
        }
        let Some(marker) = bytes.get(at).copied() else {
            return;
        };
        at += 1;
        match marker {
            0x00 | 0xd9 | 0xda => return,
            0xd8 | 0x01 | 0xd0..=0xd7 => continue,
            _ => {}
        }
        let Some(raw) = bytes.get(at..at + 2).and_then(|b| <[u8; 2]>::try_from(b).ok()) else {
            return;
        };
        let len = u16::from_be_bytes(raw) as usize;
        if len < 2 {
            return;
        }
        let Some(end) = at.checked_add(len) else {
            return;
        };
        let Some(payload) = bytes.get(at + 2..end) else {
            return;
        };
        if !visit(marker, payload) {
            return;
        }
        at = end;
    }
}

/// JPEG EXIF orientation. Non-JPEG, missing and malformed metadata use identity.
pub fn jpeg_orientation(bytes: &[u8]) -> Orientation {
    let mut orientation = Orientation::NoTransforms;
    segments(bytes, |marker, payload| {
        if marker == 0xe1
            && let Some(tiff) = payload.strip_prefix(b"Exif\0\0")
            && let Some(found) = Orientation::from_exif_chunk(tiff)
        {
            orientation = found;
            return false;
        }
        true
    });
    orientation
}

pub(crate) fn swaps_axes(orientation: Orientation) -> bool {
    matches!(orientation, Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH)
}
