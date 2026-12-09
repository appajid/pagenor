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
use pagenor_doc::{Content, PdfCrop};
#[test]
fn native_round_trip_retains_recorded_crop_and_idml_export_preserves_legacy_crop_without_editing_source() {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    let bytes = crop_pdf_fixture("0 0 0 rg 100 532 20 30 re f", "/MediaBox [0 0 612 792]");
    s.execute("file.place", &json!({"name":"placed.pdf","base64":base64_encode(&bytes),"pdfCrop":"contentVisible","x":50,"y":50})).unwrap();
    let asset = *s.doc().unwrap().doc.assets.keys().next().unwrap();
    let measured = s.doc().unwrap().doc.assets[&asset].pdf_recorded_box.unwrap();
    assert!(measured.iter().zip([100., 532., 120., 562.]).all(|(a, b)| (a - b).abs() < 1e-6));
    let padded = [90., 522., 130., 572.];
    s.edit(|d, _| {
        let a = std::sync::Arc::make_mut(d.assets.get_mut(&asset).unwrap());
        a.pdf_recorded_box = Some(padded);
        a.pdf_box = None;
        Ok(Value::Null)
    })
    .unwrap();
    let source = s.doc().unwrap().doc.clone();
    let native = crate::cmd::to_bytes(&source).unwrap();
    let back = crate::cmd::from_bytes(&native).unwrap();
    assert_eq!(back.assets[&asset].pdf_recorded_box, Some(padded));
    assert_eq!(back.assets[&asset].data, source.assets[&asset].data);
    // Old native documents already have normalized crop fractions but no recorded user-space box.
    s.edit(|d, _| {
        let a = std::sync::Arc::make_mut(d.assets.get_mut(&asset).unwrap());
        a.pdf_recorded_box = None;
        a.pdf_box = pagenor_render::pdf_crop_box(&a.data, 0, PdfCrop::ContentVisible).map(|(f, _)| f);
        Ok(Value::Null)
    })
    .unwrap();
    let before = s.doc().unwrap().doc.clone();
    let report = s.execute("file.exportIdml", &json!({})).unwrap();
    assert!(report["warnings"].as_array().unwrap().is_empty());
    let bytes = base64_decode(report["base64"].as_str().unwrap());
    let imported = pagenor_idml::import_idml(&bytes).unwrap();
    let raw = imported.assets.values().next().unwrap().pdf_recorded_box.unwrap();
    assert!(raw.iter().zip(measured).all(|(a, b)| (a - b).abs() < 1e-6));
    assert_eq!(*s.doc().unwrap().doc, *before);
}
#[test]
fn unreadable_legacy_content_crop_export_reports_the_missing_position() {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    let bytes = crop_pdf_fixture("0 0 0 rg 100 532 20 30 re f", "/MediaBox [0 0 612 792]");
    s.execute("file.place", &json!({"name":"missing.pdf","base64":base64_encode(&bytes),"pdfCrop":"contentVisible","x":50,"y":50})).unwrap();
    s.edit(|d, _| {
        let a = std::sync::Arc::make_mut(d.assets.values_mut().next().unwrap());
        a.pdf_recorded_box = None;
        a.pdf_box = None;
        a.data = std::sync::Arc::new(Vec::new());
        Ok(Value::Null)
    })
    .unwrap();
    let before = s.doc().unwrap().doc.clone();
    let report = s.execute("file.exportIdml", &json!({})).unwrap();
    assert!(
        report["warnings"].as_array().unwrap().iter().any(|w| w.as_str().is_some_and(|w| w.contains("only its size") && w.contains("missing.pdf")))
    );
    assert_eq!(*s.doc().unwrap().doc, *before);
    let imported = pagenor_idml::import_idml(&base64_decode(report["base64"].as_str().unwrap())).unwrap();
    assert!(imported.spreads[0].items.iter().any(|i| matches!(i.content, Content::Graphic(_))));
}
