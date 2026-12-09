#[allow(clippy::unwrap_used)]
fn oriented_jpeg(orientation: u8) -> Vec<u8> {
    let image = image::RgbImage::from_fn(24, 16, |x, y| {
        image::Rgb(if x < 12 {
            if y < 8 { [240, 10, 10] } else { [10, 10, 240] }
        } else if y < 8 {
            [10, 240, 10]
        } else {
            [240, 240, 10]
        })
    });
    let mut raw = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut raw, 100).encode_image(&image).unwrap();
    let mut tiff = b"II*\0\x08\0\0\0\x04\0".to_vec();
    for (tag, kind, count, value) in [(0x112u16, 3u16, 1u32, u32::from(orientation)), (0x11a, 5, 1, 62), (0x11b, 5, 1, 70), (0x128, 3, 1, 2)] {
        tiff.extend(tag.to_le_bytes());
        tiff.extend(kind.to_le_bytes());
        tiff.extend(count.to_le_bytes());
        tiff.extend(value.to_le_bytes());
    }
    tiff.extend(0u32.to_le_bytes());
    for n in [144u32, 1, 72, 1] {
        tiff.extend(n.to_le_bytes());
    }
    let payload = [b"Exif\0\0".as_slice(), &tiff].concat();
    let length = u16::try_from(payload.len() + 2).unwrap().to_be_bytes();
    [raw[..2].as_ref(), &[0xff, 0xe1], &length, &payload, &raw[2..]].concat()
}
use super::*;
use image::metadata::Orientation;

#[test]
fn all_eight_jpeg_orientations_match_unbounded_and_limited_decoding_and_size() {
    for orientation in 1..=8 {
        let bytes = oriented_jpeg(orientation);
        let o = Orientation::from_exif(orientation).unwrap();
        let mut expected = image::load_from_memory(&bytes).unwrap();
        expected.apply_orientation(o);
        let expected = expected.to_rgba8();
        assert_eq!(jpeg_orientation(&bytes), o);
        assert_eq!(pixel_size(&bytes), Some(expected.dimensions()));
        assert_eq!(decode_rgba(&bytes), Some(expected.clone()));
        assert_eq!(decode_rgba_limited(&bytes, 384), Some(expected.clone()));
        assert!(decode_rgba_limited(&bytes, 383).is_none());
        assert_eq!(decode_clipboard_rgba(&bytes), Some(expected));
        let swaps = orientation >= 5;
        assert_eq!(raster_resolution(&bytes), Some(if swaps { (72., 144.) } else { (144., 72.) }));
        assert_eq!(natural_size(&bytes), Some(if swaps { (16., 12.) } else { (12., 16.) }));
    }
}
#[test]
fn jpeg_metadata_scan_is_strict_bounded_and_stops_before_entropy() {
    let good = oriented_jpeg(6);
    let exif_end = 4 + u16::from_be_bytes([good[4], good[5]]) as usize;
    let app = &good[2..exif_end];
    let xmp = b"\xff\xe1\x00\x09XMPxxxx";
    let bytes = [good[..2].as_ref(), xmp, app, &good[exif_end..]].concat();
    assert_eq!(jpeg_orientation(&bytes), Orientation::Rotate90);
    for header in [vec![0xff, 0xd8, 0x01], vec![0xff, 0xd8, 0xff, 0xda], vec![0xff, 0xd8, 0xff, 0xd9], vec![0xff, 0xd8, 0xff, 0xe0, 0x00, 0x01]] {
        let b = [header, app.to_vec()].concat();
        assert_eq!(jpeg_orientation(&b), Orientation::NoTransforms);
    }
    let mut excessive = vec![0xff, 0xd8];
    for _ in 0..512 {
        excessive.extend([0xff, 0x01]);
    }
    excessive.extend(app);
    assert_eq!(jpeg_orientation(&excessive), Orientation::NoTransforms);
    for n in 0..good.len().min(90) {
        let _ = jpeg_orientation(&good[..n]);
        let _ = raster_resolution(&good[..n]);
    }
    let invalid = oriented_jpeg(9);
    assert_eq!(jpeg_orientation(&invalid), Orientation::NoTransforms);
}
