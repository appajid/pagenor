//! Book export owns its book identity, rather than the unrelated active document.
use super::{DesignApp, Dialog, Value, json};

fn identity(app: &DesignApp) -> Option<Value> {
    app.session.book.as_ref().map(|b| json!({"path":b.path,"book":b}))
}
pub(super) fn open(app: &mut DesignApp) -> Result<Value, String> {
    let book = app.session.book.as_ref().ok_or("No book is open")?;
    if book.documents.is_empty() {
        return Err("Add a document to the book before exporting".into());
    }
    let title = std::path::Path::new(&book.path).file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("Book");
    let mut fields = serde_json::to_value(&app.ui.pdf_export).map_err(|e| e.to_string())?;
    fields["bookIdentity"] = identity(app).ok_or("No book is open")?;
    fields["bookMultiple"] = json!(book.documents.len() > 1);
    fields["title"] = json!(title);
    fields["pages"] = json!("all");
    // A chapter merge cannot retain a structure tree or standards declaration.
    if book.documents.len() > 1 {
        fields["standard"] = json!("none");
        fields["tagged"] = json!(false);
    }
    if app.ui.pdf_export.flatten.is_empty() {
        fields["flatten"] = json!(app.ui.flattener);
    }
    app.ui.dialog = Some(Dialog::new("bookPdfExport", fields));
    Ok(Value::Null)
}

pub(super) fn confirm(app: &mut DesignApp, d: Dialog) -> Result<Value, String> {
    let result = (|| {
        let expected = d.fields.get("bookIdentity").cloned().ok_or("Book identity is missing")?;
        if identity(app) != Some(expected.clone()) {
            return Err("The book changed. Reopen Export PDF for the current book.".into());
        }
        let mut params = super::pdf_export_params(&d)?;
        if let Some(m) = params.as_object_mut() {
            m.remove("_pdfFileName");
            m.remove("path");
        }
        let name = format!("{}.pdf", d.s("title"));
        app.ui.dialog = Some(d.clone());
        app.ask_save(&name, crate::file_dialogs::Bound::App, move |app, path| finish(app, expected, params, path))
    })();
    match &result {
        Err(error) => {
            let mut d = d;
            d.fields.insert("error".into(), json!(error));
            app.ui.dialog = Some(d);
        }
        Ok(Value::Null) => {
            app.ui.dialog = Some(d);
        }
        Ok(_) => {}
    }
    result
}

fn finish(app: &mut DesignApp, expected: Value, mut params: Value, path: String) -> Result<Value, String> {
    if identity(app) != Some(expected) {
        return Err("The book changed while choosing the export path. Reopen Export PDF.".into());
    }
    params["path"] = json!(path);
    let r = app.run("book.exportPdf", params)?;
    crate::pdf_export_job::completed(app, &path, &r["pages"], &r["warnings"]);
    Ok(r)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[allow(clippy::unwrap_used)]
    fn app() -> (tempfile::TempDir, DesignApp) {
        let root = tempfile::tempdir().unwrap();
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let mut paths = Vec::new();
        for title in ["A", "B"] {
            app.run("file.new", json!({"title":title})).unwrap();
            let path = root.path().join(format!("{title}.pgnr"));
            app.run("file.saveAs", json!({"path":path})).unwrap();
            app.run("file.close", json!({})).unwrap();
            paths.push(path);
        }
        app.run("book.new", json!({"path":root.path().join("Book.pbook")})).unwrap();
        for path in paths {
            app.run("book.add", json!({"path":path})).unwrap();
        }
        app.run("file.new", json!({"title":"Unrelated work"})).unwrap();
        (root, app)
    }
    #[test]
    fn book_options_export_selected_pages_without_retargeting_active_document_or_preferences() {
        let (root, mut app) = app();
        app.ui.pdf_export.standard = "x4".into();
        app.ui.pdf_export.tagged = true;
        let preferences = app.ui.pdf_export.clone();
        let doc = app.session.doc().unwrap().doc.clone();
        let uid = app.session.doc().unwrap().uid;
        open(&mut app).unwrap();
        let d = app.ui.dialog.as_mut().unwrap();
        assert_eq!(d.s("title"), "Book");
        assert_eq!(d.s("standard"), "none");
        assert!(!d.b("tagged"));
        d.fields.insert("pages".into(), json!("2"));
        d.fields.insert("marksCrop".into(), json!(true));
        let output = root.path().join("Selected.pdf");
        let destination = output.to_string_lossy().to_string();
        app.services.pick_save = Some(Box::new(move |name| {
            assert_eq!(name, "Book.pdf");
            Some(destination.clone())
        }));
        let result = super::super::confirm(&mut app).unwrap();
        assert_eq!(result["pages"], 1);
        assert!(std::fs::read(output).unwrap().starts_with(b"%PDF"));
        assert!(app.ui.dialog.as_ref().unwrap().s("message").contains("PDF export completed"));
        assert_eq!(app.session.doc().unwrap().uid, uid);
        assert!(std::sync::Arc::ptr_eq(&doc, &app.session.doc().unwrap().doc));
        assert_eq!(app.ui.pdf_export, preferences);
        assert!(app.pdf_export_names.is_empty(), "book exports do not rename the unrelated document's PDF suggestion");
    }
    #[test]
    fn cancelled_invalid_or_changed_book_keeps_draft_and_delayed_answer_does_not_export_new_book() {
        let (root, mut app) = app();
        open(&mut app).unwrap();
        app.services.pick_save = Some(Box::new(|_| None));
        assert!(super::super::confirm(&mut app).unwrap().is_null());
        assert!(app.ui.dialog.is_some());
        app.ui.dialog.as_mut().unwrap().fields.insert("marksWeight".into(), json!("bad"));
        assert!(super::super::confirm(&mut app).is_err());
        assert_eq!(app.ui.dialog.as_ref().unwrap().s("marksWeight"), "bad");
        open(&mut app).unwrap();
        let expected = identity(&app).unwrap();
        let params = super::super::pdf_export_params(app.ui.dialog.as_ref().unwrap()).unwrap();
        app.session.book.as_mut().unwrap().documents.reverse();
        let output = root.path().join("Not written.pdf");
        assert!(finish(&mut app, expected, params, output.to_string_lossy().to_string()).is_err());
        assert!(!output.exists());
        assert!(super::super::confirm(&mut app).is_err());
        assert!(!app.ui.dialog.as_ref().unwrap().s("error").is_empty());
    }
}
