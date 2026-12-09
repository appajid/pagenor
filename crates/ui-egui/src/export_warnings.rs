//! Present warnings only after an export has been written or handed to a download service.
use crate::{DesignApp, dialogs::Dialog};
use serde_json::{Value, json};

pub(crate) fn show(app: &mut DesignApp, path: &str, report: &Value) -> bool {
    let warnings: Vec<_> = report["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !s.trim().is_empty()).collect();
    if warnings.is_empty() {
        return false;
    }
    let count = warnings.len();
    let noun = if count == 1 { "warning" } else { "warnings" };
    app.status(format!("Export completed with {count} {noun}."));
    let items = report["warningItems"].as_array();
    let lines: Vec<_> = warnings
        .iter()
        .enumerate()
        .map(|(i, text)| json!({"text":text,"item":items.and_then(|items|items.get(i)).cloned().unwrap_or(Value::Null)}))
        .collect();
    let file = std::path::Path::new(path).file_name().map_or_else(|| path.to_owned(), |name| name.to_string_lossy().into_owned());
    app.ui.dialog = Some(Dialog::new(
        "alert",
        json!({"title":"Export Warnings","file":file,"message":warnings.join("\n"),"lines":lines,"documentUid":app.session.active().map(|st|st.uid)}),
    ));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    fn app() -> (DesignApp, Value) {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let frame = app
            .run("frame.create", json!({"rect":[36,36,76,56],"content":"text","text":"Text that cannot all fit in the tiny frame. ".repeat(100)}))
            .unwrap();
        (app, frame)
    }
    #[test]
    fn deferred_menu_export_keeps_warnings_in_result_status_and_alert_after_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Warnings.pptx");
        let (mut app, _) = app();
        let document = app.session.doc().unwrap().doc.clone();
        let uid = app.session.doc().unwrap().uid;
        let destination = path.to_string_lossy().into_owned();
        app.services.pick_save = Some(Box::new(move |_| Some(destination.clone())));
        app.services.write = Some(Box::new(|path, bytes| std::fs::write(path, bytes).map_err(|e| e.to_string())));
        let result = app.run("app.exportPptx", json!({"lineBreaks":"keep"})).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(b"PK"));
        assert!(!result["warnings"].as_array().unwrap().is_empty());
        let dialog = app.ui.dialog.as_ref().unwrap();
        assert_eq!(dialog.id, "alert");
        assert_eq!(dialog.s("title"), "Export Warnings");
        assert_eq!(dialog.fields["documentUid"], uid);
        assert_eq!(dialog.s("file"), "Warnings.pptx");
        for warning in result["warnings"].as_array().unwrap() {
            assert!(dialog.s("message").contains(warning.as_str().unwrap()));
        }
        assert!(app.ui.status.contains("warning"));
        assert!(Arc::ptr_eq(&document, &app.session.doc().unwrap().doc));
    }
    #[test]
    fn refused_write_does_not_present_export_warnings_or_success() {
        let (mut app, _) = app();
        app.services.write = Some(Box::new(|_, _| Err("write refused".into())));
        assert!(app.run("app.exportPptx", json!({"path":"Not written.pptx"})).is_err());
        assert!(app.ui.dialog.as_ref().is_none_or(|d| d.s("title") != "Export Warnings"));
        assert!(!app.ui.status.contains("completed"));
    }
    #[test]
    fn explicit_text_format_and_target_are_preserved_by_menu_transport() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Tagged.txt");
        let (mut app, frame) = app();
        app.run("text.select", json!({"story":frame["story"],"anchor":0,"focus":0})).unwrap();
        let expected =
            app.run("file.exportText", json!({"format":"tagged","story":frame["story"]})).unwrap()["text"].as_str().unwrap().as_bytes().to_vec();
        app.services.write = Some(Box::new(|path, bytes| std::fs::write(path, bytes).map_err(|e| e.to_string())));
        app.run("app.exportText", json!({"path":path,"format":"tagged","story":frame["story"]})).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), expected);
        assert!(app.ui.dialog.as_ref().is_none_or(|d| d.s("title") != "Export Warnings"));
    }
}
