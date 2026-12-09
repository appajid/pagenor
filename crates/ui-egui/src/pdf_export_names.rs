//! Session-only PDF filename suggestions, keyed by the source document's stable uid.
use crate::DesignApp;
use serde_json::Value;

pub(crate) fn suggested(app: &DesignApp, params: &Value) -> String {
    let nonempty = |value: &Value| value.as_str().filter(|s| !s.trim().is_empty()).map(str::to_owned);
    // The dialog carries a filename hint separately from its metadata title. Script-supplied
    // titles still win when no dialog hint exists.
    let name = params
        .get("_pdfFileName")
        .and_then(nonempty)
        .or_else(|| params.get("title").and_then(nonempty))
        .or_else(|| app.session.active().and_then(|st| app.pdf_export_names.get(&st.uid).cloned()))
        .or_else(|| app.session.active().map(|st| st.doc.title.clone()))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Untitled".into());
    if name.to_ascii_lowercase().ends_with(".pdf") { name } else { format!("{name}.pdf") }
}

pub(crate) fn remember(app: &mut DesignApp, uid: u64, path: &str) {
    if !app.session.documents().iter().any(|st| st.uid == uid) {
        return;
    }
    let Some(name) = std::path::Path::new(path).file_name().and_then(|name| name.to_str()).filter(|name| !name.is_empty()) else { return };
    app.pdf_export_names.insert(uid, name.to_owned());
}

pub(crate) fn retain_open(app: &mut DesignApp) {
    app.pdf_export_names.retain(|uid, _| app.session.documents().iter().any(|st| st.uid == *uid));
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
