use super::*;
fn wmf_with_bitmap() -> Vec<u8> {
    let mut dib = Vec::new();
    for n in [40u32, 2, 1] {
        dib.extend(n.to_le_bytes());
    }
    dib.extend([1, 0, 24, 0]);
    dib.extend([0; 24]);
    dib.extend([0, 0, 255, 255, 0, 0, 0, 0]);
    let mut w = vec![0xd7, 0xcd, 0xc6, 0x9a];
    w.extend([0; 18]);
    w.extend([1, 0, 9, 0, 0, 3]);
    w.extend([0; 12]);
    w.extend(u32::try_from((6 + 22 + dib.len()) / 2).unwrap().to_le_bytes());
    w.extend(0x0f43u16.to_le_bytes());
    w.extend(0x00cc0020u32.to_le_bytes());
    w.extend([0; 18]);
    w.extend(dib);
    w.extend([3, 0, 0, 0, 0, 0]);
    w
}
fn import_bitmap(bytes: &[u8]) -> Imported {
    let data = base64_encode(bytes);
    let frame = format!(
        r#"<Rectangle Self="bitmap-frame" ItemLayer="L1" ItemTransform="1 0 0 1 0 0" ContentType="GraphicType"><Properties><PathGeometry><GeometryPathType PathOpen="false"><PathPointArray><PathPointType Anchor="0 0"/><PathPointType Anchor="0 30"/><PathPointType Anchor="40 30"/><PathPointType Anchor="40 0"/></PathPointArray></GeometryPathType></PathGeometry></Properties><WMF Self="embedded-wmf" ItemTransform="0.62 0 0 0.6 0 0"><Properties><Contents><![CDATA[{data}]]></Contents><GraphicBounds Left="0" Top="0" Right="40" Bottom="30"/></Properties></WMF></Rectangle>"#
    );
    let spread = SPREAD.replace("</Spread>", &format!("{frame}</Spread>"));
    let bytes = zip_files(&[
        ("designmap.xml", DESIGNMAP),
        ("Resources/Graphic.xml", GRAPHIC),
        ("Resources/Styles.xml", STYLES),
        ("Resources/Preferences.xml", PREFS),
        ("MasterSpreads/MasterSpread_m1.xml", MASTER),
        ("Spreads/Spread_sp1.xml", &spread),
        ("Stories/Story_s1.xml", STORY),
    ]);
    import_idml_report(&bytes, &|_| None).unwrap()
}
#[test]
fn an_embedded_wmf_imports_its_bitmap_with_frame_geometry() {
    let report = import_bitmap(&wmf_with_bitmap());
    let doc = &report.document;
    let g = doc.spreads[0].items.iter().filter_map(|i| i.graphic()).find(|g| doc.assets[&g.asset].data.starts_with(b"BM")).unwrap();
    let a = &doc.assets[&g.asset];
    assert_eq!((a.mime.as_str(), a.pixels), ("image/bmp", Some((2, 1))));
    assert_eq!(g.size, (40., 30.));
    assert_eq!(g.xf.as_coeffs(), [0.62, 0., 0., 0.6, 0., 0.]);
    let pixels = pagenor_images::decode_rgba(&a.data).unwrap();
    assert_eq!(pixels.get_pixel(0, 0).0, [255, 0, 0, 255]);
    assert_eq!(pixels.get_pixel(1, 0).0, [0, 0, 255, 255]);
    assert!(!report.warnings.iter().any(|w| w.contains("embedded-wmf")));
}
#[test]
fn partial_or_unsupported_wmf_drawings_report_their_limit_without_failing_the_package() {
    let mut bytes = wmf_with_bitmap();
    let eof = bytes.split_off(bytes.len() - 6);
    bytes.extend([5, 0, 0, 0, 0x13, 0x02, 0, 0, 0, 0]);
    bytes.extend(eof);
    let report = import_bitmap(&bytes);
    assert!(report.warnings.iter().any(|w| w.contains("remaining drawing")));
    assert!(report.document.assets.values().any(|a| a.mime == "image/bmp"));
    let header = &wmf_with_bitmap()[..40];
    let unsupported = import_bitmap(header);
    assert!(unsupported.warnings.iter().any(|w| w.contains("no supported bitmap")));
    assert!(unsupported.document.assets.values().any(|a| a.data.as_slice() == header));
}
