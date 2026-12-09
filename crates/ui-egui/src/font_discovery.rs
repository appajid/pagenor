//! Font discovery publication invalidates displayed and pending canvas output.
use crate::DesignApp;
use serde_json::{Value, json};
impl DesignApp {
    pub(crate) fn sync_font_discovery(&mut self, generation: u64, catalogued: bool) -> bool {
        if self.font_generation == generation && self.font_catalogued == catalogued {
            return false;
        }
        self.font_catalogued = catalogued;
        self.font_generation = generation;
        self.session.cache.clear();
        if let Some(dialog) = self.ui.dialog.as_mut().filter(|d| d.id == "findFont") {
            dialog.fields.remove("_fonts");
            dialog.fields.remove("_fontKey");
        }
        self.canvas.shown = None;
        self.canvas.pending = None;
        self.canvas.shown_doc = None;
        self.canvas.pending_doc = None;
        if let Some((canvas, _)) = &mut self.other_pane {
            canvas.shown = None;
            canvas.pending = None;
            canvas.shown_doc = None;
            canvas.pending_doc = None;
        }
        if self.ui.dialog.as_ref().is_some_and(|d| d.id == "fontDiscovery")
            && let Ok(Value::Object(report)) = self.run("font.diagnostics", json!({}))
            && let Some(dialog) = &mut self.ui.dialog
        {
            dialog.fields = report.into();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CanvasCache, Services, Shown};
    #[test]
    fn readiness_only_publication_discards_pending_and_displayed_output_in_both_panes() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        let st = app.session.doc().unwrap();
        let doc = st.doc.clone();
        let revision = st.revision;
        let shown =
            Shown { images: 0, doc: (st.uid, 0, revision, false), origin: pagenor_geom::Point::new(0.0, 0.0), zoom: 1.0, size: (100.0, 100.0) };
        app.canvas.shown = Some(shown);
        app.canvas.pending = Some((42, shown));
        app.canvas.shown_doc = Some(doc.clone());
        app.canvas.pending_doc = Some(doc.clone());
        let mut second = CanvasCache::new();
        second.shown = Some(shown);
        second.pending = Some((43, shown));
        second.shown_doc = Some(doc.clone());
        second.pending_doc = Some(doc.clone());
        app.other_pane = Some((second, None));
        app.ui.dialog = Some(crate::dialogs::Dialog::new("findFont", json!({"_fonts":[],"_fontKey":"cached"})));
        app.font_generation = 12;
        app.font_catalogued = false;
        assert!(!app.sync_font_discovery(12, false));
        assert!(app.canvas.pending.is_some() && app.canvas.shown.is_some());
        assert!(app.sync_font_discovery(12, true));
        for canvas in [&app.canvas, &app.other_pane.as_ref().unwrap().0] {
            assert!(canvas.pending.is_none() && canvas.shown.is_none());
            assert!(canvas.pending_doc.is_none() && canvas.shown_doc.is_none());
        }
        assert!(!app.ui.dialog.as_ref().unwrap().fields.contains_key("_fonts"));
        assert!(!app.ui.dialog.as_ref().unwrap().fields.contains_key("_fontKey"));
        assert!(std::sync::Arc::ptr_eq(&doc, &app.session.doc().unwrap().doc));
        assert_eq!(app.session.doc().unwrap().revision, revision);
        assert!(!app.sync_font_discovery(12, true));
    }
}
