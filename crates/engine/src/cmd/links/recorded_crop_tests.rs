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
#[test]
fn updating_a_pdf_retains_its_recorded_padding_while_relinking_measures_the_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new.pdf");
    let bytes = crop_pdf_fixture("0 0 0 rg 105 535 10 15 re f", "/MediaBox [0 0 612 792]");
    std::fs::write(&path, &bytes).unwrap();
    let record = [90., 522., 130., 572.];
    let source = pagenor_doc::Asset {
        mime: "application/pdf".into(),
        pdf_crop: pagenor_doc::PdfCrop::ContentVisible,
        pdf_recorded_box: Some(record),
        data: Arc::new(crop_pdf_fixture("0 0 0 rg 100 532 20 30 re f", "/MediaBox [0 0 612 792]")),
        ..Default::default()
    };
    let updated = relinked_asset(&source, &path.to_string_lossy(), true).unwrap();
    assert!(updated.pdf_recorded_box.unwrap().iter().zip(record).all(|(a, b)| (a - b).abs() < 1e-6));
    let relinked = relinked_asset(&source, &path.to_string_lossy(), false).unwrap();
    let measured = relinked.pdf_recorded_box.unwrap();
    assert!(measured.iter().zip([105., 535., 115., 550.]).all(|(a, b)| (a - b).abs() < 1e-6));
    assert_ne!(updated.pdf_box, relinked.pdf_box);
    assert_eq!(source.pdf_recorded_box, Some(record));
}
