use super::*;
use pagenor_doc::{AssetId, Content};
use std::cell::Cell;
fn recorded_frame(n: usize, x: f64, b: [f64; 4]) -> String {
    let [l, t, r, bottom] = b;
    format!(
        r#"<Rectangle Self="recorded{n}" ItemLayer="L1" ItemTransform="1 0 0 1 {x} 0" ContentType="GraphicType"><Properties><PathGeometry><GeometryPathType PathOpen="false"><PathPointArray><PathPointType Anchor="0 0"/><PathPointType Anchor="0 50"/><PathPointType Anchor="40 50"/><PathPointType Anchor="40 0"/></PathPointArray></GeometryPathType></PathGeometry></Properties><PDF Self="pdf{n}" ItemTransform="1 0 0 1 {} {}"><Properties><GraphicBounds Left="{l}" Top="{t}" Right="{r}" Bottom="{bottom}"/></Properties><Link Self="link{n}" LinkResourceURI="file:/art/insert.pdf" LinkResourceFormat="$ID/PDF" StoredState="Normal"/><PDFAttribute PageNumber="1" PDFCrop="CropContentVisibleLayers" TransparentBackground="true"/></PDF></Rectangle>"#,
        -l, -t
    )
}
#[allow(clippy::expect_used)]
fn recorded_fixture(frames: &str) -> Vec<u8> {
    // Remove the unrelated missing JPEG from the shared fixture, retaining all pages/groups/text.
    let start = SPREAD.find(r#"<Rectangle Self="img""#).expect("shared fixture contains its JPEG rectangle");
    let end = start + SPREAD[start..].find("</Rectangle>").expect("JPEG rectangle closes") + "</Rectangle>".len();
    let base = format!("{}{}", &SPREAD[..start], &SPREAD[end..]);
    let spread = base.replace("</Spread>", &format!("{frames}</Spread>"));
    zip_files(&[
        ("designmap.xml", DESIGNMAP),
        ("Resources/Graphic.xml", GRAPHIC),
        ("Resources/Styles.xml", STYLES),
        ("Resources/Preferences.xml", PREFS),
        ("MasterSpreads/MasterSpread_m1.xml", MASTER),
        ("Spreads/Spread_sp1.xml", &spread),
        ("Stories/Story_s1.xml", STORY),
    ])
}
fn placements(d: &Document) -> Vec<(AssetId, [f64; 4], pagenor_geom::Affine, (f64, f64))> {
    d.spreads[0]
        .items
        .iter()
        .filter_map(|i| {
            let Content::Graphic(g) = &i.content else { return None };
            Some((g.asset, d.assets[&g.asset].pdf_recorded_box?, i.xf * g.xf, g.size))
        })
        .collect()
}
#[test]
fn distinct_recorded_pdf_boxes_keep_separate_assets_and_round_trip_positions() {
    let a = [90., 522., 130., 572.];
    let b = [80., 512., 120., 562.];
    let frames = format!("{}{}{}", recorded_frame(1, 0., a), recorded_frame(2, 100., b), recorded_frame(3, 200., a));
    let reads = Cell::new(0);
    let reader = |_: &str| {
        reads.set(reads.get() + 1);
        Some(b"%PDF-1.7\nfixture".to_vec())
    };
    let mut d = import_idml_with(&recorded_fixture(&frames), &reader).unwrap();
    let p = placements(&d);
    assert_eq!(p.len(), 3);
    assert_eq!(reads.get(), 1);
    assert_ne!(p[0].0, p[1].0);
    assert_eq!(p[0].0, p[2].0);
    assert_eq!([p[0].1, p[1].1], [a, b]);
    d.compact_assets();
    assert_eq!(d.assets.len(), 2);
    let out = export_idml_with(&d, &ExportOptions { embed_images: false });
    let back = import_idml_with(&out, &reader).unwrap();
    assert_eq!(back.assets.len(), 2);
    let q = placements(&back);
    assert_eq!(q.len(), 3);
    for (p, q) in p.iter().zip(q) {
        assert_eq!((p.1, p.3), (q.1, q.3));
        assert!(p.2.as_coeffs().iter().zip(q.2.as_coeffs()).all(|(a, b)| (a - b).abs() < 1e-6));
    }
}
#[test]
fn recorded_box_export_maps_scaled_clip_and_wrap_back_to_the_same_world_geometry() {
    use pagenor_doc::{ClippingKind, ClippingPath, WrapMode};
    let raw = [90., 522., 130., 572.];
    let mut d = import_idml_with(&recorded_fixture(&recorded_frame(1, 0., raw)), &|_| Some(b"%PDF-1.7\nfixture".to_vec())).unwrap();
    let item = d.spreads[0].items.iter().find(|i| i.graphic().is_some()).unwrap().id;
    {
        let it = d.item_mut(item).unwrap();
        let g = match &mut it.content {
            Content::Graphic(g) => Some(g),
            _ => None,
        }
        .unwrap();
        g.size = (80., 100.);
        g.clip = Some(std::sync::Arc::new(ClippingPath::new(ClippingKind::DetectEdges, shapes::rectangle(Rect::new(2., 3., 50., 60.)))));
        g.wrap.mode = WrapMode::Contour;
        g.wrap.path = Some(shapes::rectangle(Rect::new(4., 5., 40., 50.)));
    }
    let world = |d: &Document| {
        let it = d.spreads[0].items.iter().find(|i| i.graphic().is_some()).unwrap();
        let g = it.graphic().unwrap();
        let xf = it.xf * g.xf;
        [
            xf.transform_rect_bbox(Rect::new(0., 0., g.size.0, g.size.1)),
            xf.transform_rect_bbox(g.clip.as_ref().unwrap().path.bounds().unwrap()),
            xf.transform_rect_bbox(g.wrap.path.as_ref().unwrap().bounds().unwrap()),
        ]
    };
    let before = world(&d);
    let back = import_idml_with(&export_idml_with(&d, &ExportOptions { embed_images: false }), &|_| Some(b"%PDF-1.7\nfixture".to_vec())).unwrap();
    for (a, b) in before.into_iter().zip(world(&back)) {
        for (x, y) in [a.x0, a.y0, a.x1, a.y1].into_iter().zip([b.x0, b.y0, b.x1, b.y1]) {
            assert!((x - y).abs() < 1e-6, "{a:?} vs {b:?}");
        }
    }
}
