//! Session-only PDF names belong to source files, or to unsaved document opens.
use crate::DesignApp;
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
};
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    File(PathBuf),
    Open(u64),
}
#[derive(Default)]
pub(crate) struct Names {
    names: HashMap<Key, String>,
    order: VecDeque<Key>,
    files: HashMap<u64, (String, PathBuf)>,
}
impl Names {
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}
pub(crate) fn key(app: &DesignApp, uid: u64) -> Option<Key> {
    let st = app.session.documents().iter().find(|st| st.uid == uid)?;
    Some(
        st.path
            .as_ref()
            .and_then(|path| app.pdf_export_names.files.get(&uid).filter(|(raw, _)| raw == path))
            .map_or(Key::Open(uid), |(_, file)| Key::File(file.clone())),
    )
}
pub(crate) fn suggested(app: &DesignApp, params: &Value) -> String {
    let nonempty = |v: &Value| v.as_str().filter(|s| !s.trim().is_empty()).map(str::to_owned);
    let name = params
        .get("_pdfFileName")
        .and_then(nonempty)
        .or_else(|| params.get("title").and_then(nonempty))
        .or_else(|| app.session.active().and_then(|st| key(app, st.uid)).and_then(|k| app.pdf_export_names.names.get(&k).cloned()))
        .or_else(|| app.session.active().map(|st| st.doc.title.clone()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Untitled".into());
    if name.to_ascii_lowercase().ends_with(".pdf") { name } else { format!("{name}.pdf") }
}
pub(crate) fn remember_key(app: &mut DesignApp, key: Key, path: &str) {
    if let Key::Open(uid) = key
        && !app.session.documents().iter().any(|st| st.uid == uid)
    {
        return;
    }
    let Some(name) = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).filter(|n| !n.is_empty()) else { return };
    app.pdf_export_names.order.retain(|k| *k != key);
    app.pdf_export_names.order.push_back(key.clone());
    app.pdf_export_names.names.insert(key, name.to_owned());
    while app.pdf_export_names.order.len() > 512 {
        if let Some(k) = app.pdf_export_names.order.pop_front() {
            app.pdf_export_names.names.remove(&k);
        }
    }
}
pub(crate) fn remember(app: &mut DesignApp, uid: u64, path: &str) {
    if let Some(key) = key(app, uid) {
        remember_key(app, key, path);
    }
}
/// Resolve paths only after successful source-file I/O, never in painting/suggestions.
pub(crate) fn settle_source(app: &mut DesignApp) {
    let Some((uid, raw)) = app.session.active().and_then(|st| st.path.clone().map(|p| (st.uid, p))) else { return };
    // Browser/virtual host paths have no native file identity. They remain bound
    // to this open, including two different uploads with the same display name.
    let Ok(file) = std::fs::canonicalize(&raw) else { return };
    if app.pdf_export_names.files.get(&uid).is_some_and(|(old, canonical)| *old == raw && *canonical == file) {
        return;
    }
    let first = !app.pdf_export_names.files.contains_key(&uid);
    app.pdf_export_names.files.insert(uid, (raw, file.clone()));
    if first {
        let source = Key::Open(uid);
        let target = Key::File(file);
        if let Some(name) = app.pdf_export_names.names.remove(&source) {
            app.pdf_export_names.order.retain(|k| *k != source);
            if !app.pdf_export_names.names.contains_key(&target) {
                remember_key(app, target.clone(), &name);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        crate::pdf_export_job::settle_name(app, uid, target);
    }
}
pub(crate) fn retain_open(app: &mut DesignApp) {
    app.pdf_export_names.files.retain(|uid, _| app.session.documents().iter().any(|st| st.uid == *uid));
    app.pdf_export_names.names.retain(|key, _| match key {
        Key::File(_) => true,
        Key::Open(uid) => app.session.documents().iter().any(|st| st.uid == *uid),
    });
    app.pdf_export_names.order.retain(|key| app.pdf_export_names.names.contains_key(key));
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn app() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"title":"Source"})).unwrap();
        app
    }
    #[test]
    fn suggestions_are_per_document_and_explicit_titles_win() {
        let mut app = app();
        let first = app.session.active().unwrap().uid;
        assert_eq!(suggested(&app, &json!({})), "Source.pdf");
        remember(&mut app, first, "/output/తెలుగు final.PDF");
        assert_eq!(suggested(&app, &json!({})), "తెలుగు final.PDF");
        assert_eq!(suggested(&app, &json!({"title":"Automation"})), "Automation.pdf");
        assert_eq!(suggested(&app, &json!({"title":"Source metadata","_pdfFileName":"తెలుగు final.PDF"})), "తెలుగు final.PDF");
        app.run("file.new", json!({"title":"Second"})).unwrap();
        assert_eq!(suggested(&app, &json!({})), "Second.pdf");
        app.run("file.activate", json!({"index":0})).unwrap();
        assert_eq!(suggested(&app, &json!({})), "తెలుగు final.PDF");
    }
    #[test]
    fn closed_document_names_are_removed_and_completion_cannot_resurrect_them() {
        let mut app = app();
        let uid = app.session.active().unwrap().uid;
        remember(&mut app, uid, "/output/First.pdf");
        app.run("file.close", json!({})).unwrap();
        assert!(app.pdf_export_names.is_empty(), "close must clear the session name");
        remember(&mut app, uid, "/output/Late.pdf");
        assert!(app.pdf_export_names.is_empty());
    }
}

#[cfg(test)]
mod write_tests {
    use super::*;
    use serde_json::json;
    use std::sync::{Arc, Mutex};
    #[test]
    fn written_names_survive_cancellation_and_failure_and_metadata_title_stays_separate() {
        let root = tempfile::tempdir().unwrap();
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"title":"Source"})).unwrap();
        let original = app.session.doc().unwrap().doc.clone();
        app.services.write = Some(Box::new(|path, bytes| std::fs::write(path, bytes).map_err(|e| e.to_string())));
        let path = root.path().join("First release.pdf");
        crate::menus::export_pdf(&mut app, &json!({"path":path})).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
        assert_eq!(suggested(&app, &json!({})), "First release.pdf");
        let proposals = Arc::new(Mutex::new(Vec::new()));
        let sink = proposals.clone();
        app.services.pick_save = Some(Box::new(move |name| {
            sink.lock().unwrap().push(name.to_string());
            None
        }));
        assert!(crate::menus::export_pdf(&mut app, &json!({"title":"Automation"})).unwrap().is_null());
        assert_eq!(proposals.lock().unwrap().last().unwrap(), "Automation.pdf");
        assert_eq!(suggested(&app, &json!({})), "First release.pdf");
        crate::dialogs::open_pdf_export(&mut app);
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("title"), "Source");
        assert!(crate::dialogs::confirm(&mut app).unwrap().is_null());
        assert_eq!(proposals.lock().unwrap().last().unwrap(), "First release.pdf");
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "pdfExport");
        app.services.write = Some(Box::new(|_, _| Err("simulated write refusal".into())));
        assert!(crate::menus::export_pdf(&mut app, &json!({"path":root.path().join("Failed.pdf")})).is_err());
        assert_eq!(suggested(&app, &json!({})), "First release.pdf");
        assert!(!root.path().join("Failed.pdf").exists());
        let engine_path = root.path().join("Engine.pdf");
        app.run("file.exportPdf", json!({"path":engine_path})).unwrap();
        assert_eq!(suggested(&app, &json!({})), "Engine.pdf");
        assert!(Arc::ptr_eq(&original, &app.session.doc().unwrap().doc));
    }
    #[test]
    fn browser_download_remembers_only_its_pdf_name_and_other_exports_do_not_replace_it() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"title":"Browser"})).unwrap();
        let downloads = Arc::new(Mutex::new(Vec::new()));
        let sink = downloads.clone();
        app.services.download = Some(Box::new(move |name, bytes| {
            assert!(bytes.starts_with(b"%PDF"));
            sink.lock().unwrap().push(name.to_owned());
        }));
        crate::menus::export_pdf(&mut app, &json!({"path":"ignored.pdf","title":"Shared"})).unwrap();
        assert_eq!(*downloads.lock().unwrap(), ["Shared.pdf"]);
        assert_eq!(suggested(&app, &json!({})), "Shared.pdf");
        app.run("file.exportIdml", json!({})).unwrap();
        app.run("file.exportHtml", json!({})).unwrap();
        assert_eq!(suggested(&app, &json!({})), "Shared.pdf");
    }
}

#[cfg(test)]
mod source_identity_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn names_follow_files_across_reopen_but_save_as_has_its_own_name() {
        let root = tempfile::tempdir().unwrap();
        let first = root.path().join("మొదటి.pgnr");
        let second = root.path().join("Second.pgnr");
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"title":"Source"})).unwrap();
        let uid = app.session.doc().unwrap().uid;
        remember(&mut app, uid, "తెలుగు edition.PDF");
        app.run("file.saveAs", json!({"path":first})).unwrap();
        assert_eq!(suggested(&app, &json!({})), "తెలుగు edition.PDF");
        app.run("file.saveAs", json!({"path":second})).unwrap();
        assert_ne!(suggested(&app, &json!({})), "తెలుగు edition.PDF");
        app.run("file.close", json!({})).unwrap();
        app.run("file.open", json!({"path":first})).unwrap();
        assert_eq!(suggested(&app, &json!({})), "తెలుగు edition.PDF");
        let uid = app.session.doc().unwrap().uid;
        remember(&mut app, uid, "Final.pdf");
        app.run("file.close", json!({})).unwrap();
        app.run("file.open", json!({"path":first})).unwrap();
        assert_eq!(suggested(&app, &json!({})), "Final.pdf");
    }
}

#[cfg(test)]
mod virtual_identity_regressions {
    use super::*;
    use serde_json::json;
    #[test]
    fn virtual_sources_with_the_same_path_keep_separate_export_names() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("not-a-native-file.pgnr").to_string_lossy().into_owned();
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"title":"First"})).unwrap();
        let first = app.session.doc().unwrap().uid;
        app.session.active_mut().unwrap().path = Some(path.clone());
        settle_source(&mut app);
        remember(&mut app, first, "First edition.pdf");
        assert_eq!(key(&app, first), Some(Key::Open(first)));
        app.run("file.new", json!({"title":"Second"})).unwrap();
        let second = app.session.doc().unwrap().uid;
        app.session.active_mut().unwrap().path = Some(path);
        settle_source(&mut app);
        assert_eq!(key(&app, second), Some(Key::Open(second)));
        assert_ne!(suggested(&app, &json!({})), "First edition.pdf");
        remember(&mut app, second, "Second edition.pdf");
        assert_eq!(app.pdf_export_names.names.get(&Key::Open(first)).map(String::as_str), Some("First edition.pdf"));
    }
    #[cfg(unix)]
    #[test]
    fn successful_source_io_refreshes_a_retargeted_symbolic_path() {
        let root = tempfile::tempdir().unwrap();
        let first = root.path().join("First.pgnr");
        let second = root.path().join("Second.pgnr");
        let link = root.path().join("Current.pgnr");
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"title":"Source"})).unwrap();
        std::fs::write(&first, b"first source").unwrap();
        std::fs::write(&second, b"second source").unwrap();
        std::os::unix::fs::symlink(&first, &link).unwrap();
        app.session.active_mut().unwrap().path = Some(link.to_string_lossy().into_owned());
        let uid = app.session.doc().unwrap().uid;
        assert_eq!(std::fs::read(&link).unwrap(), b"first source");
        settle_source(&mut app);
        remember(&mut app, uid, "First edition.pdf");
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(&second, &link).unwrap();
        assert_eq!(std::fs::read(&link).unwrap(), b"second source");
        settle_source(&mut app);
        assert_eq!(key(&app, uid), Some(Key::File(std::fs::canonicalize(&second).unwrap())));
        assert_ne!(suggested(&app, &json!({})), "First edition.pdf");
    }
}
