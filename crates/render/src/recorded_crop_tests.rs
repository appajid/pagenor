#[allow(clippy::unwrap_used)]
fn crop_pdf_fixture(content: &str, page_properties: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R {page_properties} /Contents 4 0 R >>"),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).bytes());
    out
}
use super::*;
use pagenor_doc::{Asset, PdfCrop};

#[test]
fn recorded_pdf_crops_keep_padding_but_reject_stale_outside_or_malformed_boxes() {
    let bytes = crop_pdf_fixture("0 0 0 rg 100 532 20 30 re f", "/MediaBox [0 0 612 792]");
    let crop = PdfCrop::ContentVisible;
    let recorded = [90., 522., 130., 572.];
    let before = PDF_RENDERS.with(std::cell::Cell::get);
    let (frac, size) = pdf_crop_box_recorded(&bytes, 0, crop, Some(recorded)).unwrap();
    assert!((size.0 - 40.).abs() < 1e-9 && (size.1 - 50.).abs() < 1e-9);
    assert!(pdf_user_box(&bytes, 0, frac).unwrap().iter().zip(recorded).all(|(a, b)| (a - b).abs() < 1e-6));
    let measured = pdf_crop_box(&bytes, 0, crop).unwrap();
    assert!((measured.1.0 - 20.).abs() < 1e-9 && (measured.1.1 - 30.).abs() < 1e-9);
    for bad in [[110., 532., 130., 562.], [-10., 522., 130., 572.], [130., 522., 90., 572.], [90., f64::NAN, 130., 572.], [0., 0., 1e100, 1e100]] {
        assert_eq!(pdf_crop_box_recorded(&bytes, 0, crop, Some(bad)), Some(measured));
    }
    assert_eq!(pdf_crop_box_recorded(&bytes, 0, PdfCrop::Crop, Some(recorded)), pdf_crop_box(&bytes, 0, PdfCrop::Crop));
    assert_eq!(PDF_RENDERS.with(std::cell::Cell::get), before);
}
#[test]
fn shared_pdf_bytes_with_distinct_recorded_boxes_do_not_share_the_wrong_crop_cache() {
    let data = Arc::new(crop_pdf_fixture("0 0 0 rg 100 532 20 30 re f", "/MediaBox [0 0 612 792]"));
    let a = Asset {
        mime: "application/pdf".into(),
        data: data.clone(),
        pdf_crop: PdfCrop::ContentVisible,
        pdf_recorded_box: Some([90., 522., 130., 572.]),
        ..Default::default()
    };
    let b = Asset { pdf_recorded_box: Some([80., 512., 140., 582.]), ..a.clone() };
    let first = shown_box(&a).unwrap();
    let second = shown_box(&b).unwrap();
    assert_ne!(first, second);
    assert_eq!(shown_box(&a), Some(first));
    assert_eq!(shown_box(&b), Some(second));
    let changed = Asset { data: Arc::new(crop_pdf_fixture("0 0 0 rg 300 400 20 30 re f", "/MediaBox [0 0 612 792]")), ..a };
    assert_eq!(shown_box(&changed), pdf_crop_box(&changed.data, 0, PdfCrop::ContentVisible).map(|(b, _)| b));
}
#[test]
fn recorded_user_space_box_round_trips_rotated_pages_with_nonzero_origins() {
    for angle in [0, 90, 180, 270] {
        let bytes = crop_pdf_fixture("0 0 0 rg 100 100 20 30 re f", &format!("/MediaBox [10 20 622 812] /CropBox [20 30 600 780] /Rotate {angle}"));
        let record = [90., 90., 130., 140.];
        let (frac, size) = pdf_crop_box_recorded(&bytes, 0, PdfCrop::ContentVisible, Some(record)).unwrap();
        let expected = if angle % 180 == 0 { (40., 50.) } else { (50., 40.) };
        assert!((size.0 - expected.0).abs() < 1e-6 && (size.1 - expected.1).abs() < 1e-6);
        let back = pdf_user_box(&bytes, 0, frac).unwrap();
        assert!(back.iter().zip(record).all(|(a, b)| (a - b).abs() < 1e-6), "{angle}: {back:?}");
    }
}
