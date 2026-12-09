use super::*;
use crate::testing::{font_with, font_with_names, with_fvar};

#[test]
fn optical_size_styles_keep_named_weight_axes_and_original_label() {
    let db = FontDb::with_font_dirs(vec![]);
    let bytes = font_with_names(
        &[
            (1, "Pagenor Optical 3353"),
            (2, "Regular"),
            (6, "PagenorOptical3353"),
            (256, "Optical size"),
            (257, "Weight"),
            (258, "Text ExtraBold"),
            (259, "Condensed Bold"),
        ],
        &['X'],
    )
    .unwrap();
    let bytes = with_fvar(
        &bytes,
        &[(*b"opsz", 8.0, 12.0, 72.0, 256), (*b"wght", 100.0, 400.0, 900.0, 257)],
        &[(258, None, vec![12.0, 800.0]), (259, None, vec![12.0, 700.0])],
    )
    .unwrap();
    db.add_font(bytes);
    let style = "Optical Size-37.860 ExtraBold";
    let face = db.face("Pagenor Optical 3353", style);
    assert_eq!(face.style, style);
    for (tag, value) in [(*b"opsz", 37.86), (*b"wght", 800.0)] {
        assert_eq!(face.coords.iter().find(|(t, _)| *t == tag).map(|(_, v)| *v), Some(value));
    }
    assert!(Arc::ptr_eq(&face, &db.face("Pagenor Optical 3353", style)));
    assert!(db.has_style("Pagenor Optical 3353", style));
    for bad in [
        "Optical Size-37.860 Bold",
        "Optical Size-37.860 Thin",
        "Optical Size-37.860 ExtraBold Condensed",
        "Optical Size-NaN ExtraBold",
        "Optical Size-inf ExtraBold",
        "Optical Size-0 ExtraBold",
        "Optical Size--2 ExtraBold",
        "Optical Size-37 Optical Size-37 ExtraBold",
    ] {
        assert!(!db.has_style("Pagenor Optical 3353", bad), "{bad}");
    }
    db.add_font(font_with("Pagenor Static Optical", &['X']).unwrap());
    assert!(!db.has_style("Pagenor Static Optical", "Optical Size-37.860 Regular"));
}

#[test]
fn legacy_family_alias_to_another_face_is_a_style_substitute() {
    let db = FontDb::with_font_dirs(vec![]);
    assert!(db.has_family("Source Serif 4 Semibold"));
    assert!(!db.has_style("Source Serif 4 Semibold", "Regular"));
    assert!(!db.has_style("$ID/Source Serif 4 Semibold (OTF)", "Regular"));
    for (family, style) in [
        ("Source Serif 4", "Regular"),
        ("Source Serif 4", "Semi Bold"),
        ("Source Serif 4 (OTF)", "Semibold"),
        ("Source Serif 4 Semibold", "Semibold"),
    ] {
        assert!(db.has_style(family, style), "{family} / {style}");
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn installed_font_precedes_app_bundle_before_catalogue_deduplication() {
    let root = std::env::temp_dir().join(format!("pagenor-font-pr3389-{}", std::process::id()));
    let bundled = root.join("a/Office.APP/Contents/Resources/DFonts");
    let installed = root.join("z/Fonts");
    for dir in [&bundled, &installed] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let family = "Pagenor Precedence 3389";
    std::fs::write(bundled.join("font.ttf"), font_with(family, &['B']).unwrap()).unwrap();
    let path = installed.join("font.ttf");
    std::fs::write(&path, font_with(family, &['A']).unwrap()).unwrap();
    let db = FontDb::with_font_dirs(vec![bundled.clone(), installed]);
    assert!(db.has_style(family, "Regular"));
    assert!(!db.is_loaded(family), "menu stays lazy");
    let face = db.face(family, "Regular");
    assert_eq!(face.source, FontSource::Installed(path));
    assert!(face.covers('A') && !face.covers('B'));
    assert!(FontDb::with_font_dirs(vec![bundled.clone()]).face(family, "Regular").covers('B'));
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn loaded_exact_and_missing_styles_do_not_wait_for_initial_catalogue() {
    use std::sync::mpsc;
    use std::time::Duration;
    let db = Arc::new(FontDb::with_font_dirs(vec![]));
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let scan = db.clone();
    let worker = std::thread::spawn(move || {
        scan.cataloged.get_or_init(|| {
            let _flight = CatalogFlight::start(&scan.catalog_in_flight);
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
        });
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let request = db.clone();
    let (done_tx, done_rx) = mpsc::channel();
    let lookup = std::thread::spawn(move || {
        assert!(request.styles("Source Serif 4").iter().any(|style| style == "Regular"));
        assert!(request.has_style("Source Serif 4", "Regular"));
        for style in ["Regular", "Missing Style 3459"] {
            assert_eq!(request.face("Source Serif 4", style).family, "Source Serif 4");
        }
        done_tx.send(()).unwrap();
    });
    let result = done_rx.recv_timeout(Duration::from_secs(2));
    release_tx.send(()).unwrap();
    worker.join().unwrap();
    lookup.join().unwrap();
    assert!(result.is_ok(), "a loaded family waited for the initial scan");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn installing_a_preferred_copy_after_app_font_use_upgrades_new_lookups() {
    let root = std::env::temp_dir().join(format!("pagenor-font-pr3389-refresh-{}", std::process::id()));
    let app = root.join("a/Office.app/Fonts");
    let installed = root.join("z/Fonts");
    for dir in [&app, &installed] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let family = "Pagenor Precedence Refresh 3389";
    std::fs::write(app.join("font.ttf"), font_with(family, &['B']).unwrap()).unwrap();
    let db = FontDb::with_font_dirs(vec![app, installed.clone()]);
    let held = db.face(family, "Regular");
    assert!(held.covers('B'));
    let path = installed.join("font.ttf");
    std::fs::write(&path, font_with(family, &['A']).unwrap()).unwrap();
    db.load_system_fonts();
    let current = db.face(family, "Regular");
    assert_eq!(current.source, FontSource::Installed(path));
    assert!(current.covers('A') && !current.covers('B'));
    assert!(held.covers('B'), "old composition handles remain valid");
    assert_ne!(held.id(), current.id());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn optical_size_labels_do_not_hide_a_legacy_family_alias_substitution() {
    let db = FontDb::with_font_dirs(vec![]);
    let family = "Pagenor Optical Alias 2672";
    for (legacy, style) in [(family, "Regular"), ("Pagenor Optical Alias 2672 Semibold", "Semibold")] {
        let bytes = font_with_names(&[(1, legacy), (2, "Regular"), (16, family), (17, style), (256, "Optical size")], &['A']).unwrap();
        db.add_font(with_fvar(&bytes, &[(*b"opsz", 8.0, 12.0, 72.0, 256)], &[]).unwrap());
    }
    let alias = "Pagenor Optical Alias 2672 Semibold";
    assert!(db.has_family(alias));
    assert!(!db.has_style(alias, "Optical Size-37 Regular"));
    assert!(db.has_style(alias, "Optical Size-37 Semibold"));
    assert!(db.has_style(family, "Optical Size-37 Regular"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn existing_optical_and_custom_instances_upgrade_their_app_base_after_installation() {
    let root = std::env::temp_dir().join(format!("pagenor-font-pr3389-variable-{}", std::process::id()));
    let app = root.join("a/Office.app/Fonts");
    let installed = root.join("z/Fonts");
    for dir in [&app, &installed] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let family = "Pagenor Variable Precedence 3389";
    let variable = |chars: &[char]| with_fvar(&font_with(family, chars).unwrap(), &[(*b"opsz", 8.0, 12.0, 72.0, 256)], &[]).unwrap();
    std::fs::write(app.join("font.ttf"), variable(&['B'])).unwrap();
    let db = FontDb::with_font_dirs(vec![app, installed.clone()]);
    let styles = ["Optical Size-24 Regular", "Regular {opsz:24}"];
    let held: Vec<_> = styles.iter().map(|style| db.face(family, style)).collect();
    assert!(held.iter().all(|f| f.covers('B')));
    let path = installed.join("font.ttf");
    std::fs::write(&path, variable(&['A'])).unwrap();
    db.load_system_fonts();
    for (old, style) in held.iter().zip(styles) {
        let current = db.face(family, style);
        assert_eq!(current.source, FontSource::Installed(path.clone()));
        assert_eq!(current.style, style);
        assert!(current.covers('A') && !current.covers('B'));
        assert!(old.covers('B'));
        assert_ne!(old.id(), current.id());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn deferred_missing_style_upgrades_when_the_initial_scan_publishes() {
    use std::sync::mpsc;
    use std::time::Duration;
    let root = std::env::temp_dir().join(format!("pagenor-font-publish-3459-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let family = "Pagenor Delayed Style 3459";
    let heavy = font_with_names(&[(1, family), (2, "Heavy"), (6, "PagenorDelayed3459-Heavy")], &['H']).unwrap();
    std::fs::write(root.join("heavy.ttf"), heavy).unwrap();
    let db = Arc::new(FontDb::with_font_dirs(vec![root.clone()]));
    db.add_font(font_with(family, &['R']).unwrap());
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let scan = db.clone();
    let worker = std::thread::spawn(move || {
        scan.cataloged.get_or_init(|| {
            let _flight = CatalogFlight::start(&scan.catalog_in_flight);
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            scan.scan_font_dirs();
        });
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let request = db.clone();
    let (done_tx, done_rx) = mpsc::channel();
    let lookup = std::thread::spawn(move || {
        done_tx.send((request.styles(family), request.face(family, "Heavy"))).unwrap();
    });
    let result = done_rx.recv_timeout(Duration::from_secs(2));
    release_tx.send(()).unwrap();
    worker.join().unwrap();
    lookup.join().unwrap();
    let (styles, held) = result.expect("loaded-family lookup must not wait for the worker");
    assert_eq!(styles, ["Regular"]);
    assert_eq!(held.style, "Regular");
    assert!(held.covers('R'));
    assert!(db.system_fonts_cataloged());
    assert!(db.styles(family).contains(&"Heavy".into()));
    let exact = db.face(family, "Heavy");
    assert_eq!(exact.style, "Heavy");
    assert!(exact.covers('H'));
    assert!(held.covers('R'));
    assert_ne!(held.id(), exact.id());
    std::fs::remove_dir_all(root).unwrap();
}
