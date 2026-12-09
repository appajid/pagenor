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
fn oriented_jpegs_keep_original_dct_streams_even_with_image_compression() {
    for orientation in 1..=8 {
        let bytes = oriented_jpeg(orientation);
        let mut d = Document::new(&NewDocument { pages: 1, ..Default::default() });
        let pixels = pagenor_images::pixel_size(&bytes).unwrap();
        place(&mut d, bytes.clone(), pixels);
        let source = d.clone();
        let report = export_pdf_with_report(&d, &Cache::new(), &PdfOptions { compress: false, compress_images: true, ..Default::default() }).unwrap();
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert!(report.bytes.windows(bytes.len()).any(|part| part == bytes), "orientation {orientation}: original JPEG bytes must pass through");
        assert!(String::from_utf8_lossy(&report.bytes).contains("/DCTDecode"));
        assert_eq!(d, source);
        assert_eq!(hayro_syntax::Pdf::new(report.bytes).unwrap().pages().len(), 1);
    }
}
#[test]
fn jpeg_unit_transforms_cover_all_orientation_corner_mappings() {
    use pagenor_geom::Point;
    // Encoded top-left, top-right and bottom-left mapped to upright coordinates.
    let expected = [
        [(0., 0.), (1., 0.), (0., 1.)],
        [(1., 0.), (0., 0.), (1., 1.)],
        [(1., 1.), (0., 1.), (1., 0.)],
        [(0., 1.), (1., 1.), (0., 0.)],
        [(0., 0.), (0., 1.), (1., 0.)],
        [(1., 0.), (1., 1.), (0., 0.)],
        [(1., 1.), (1., 0.), (0., 1.)],
        [(0., 1.), (0., 0.), (1., 1.)],
    ];
    for (n, corners) in expected.into_iter().enumerate() {
        let xf = crate::export::jpeg_unit_transform(Orientation::from_exif((n + 1) as u8).unwrap());
        for (p, expected) in [Point::new(0., 0.), Point::new(1., 0.), Point::new(0., 1.)].into_iter().zip(corners) {
            assert_eq!(xf * p, Point::from(expected));
        }
    }
}
