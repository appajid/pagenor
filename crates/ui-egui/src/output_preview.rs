//! A bounded, latest-request-only native output-preview worker. No composition runs in painting.
use crate::{DesignApp, dialogs::Dialog};
use serde_json::Value;
#[derive(Default)]
pub(crate) struct State {
    #[cfg(not(target_arch = "wasm32"))]
    native: Native,
}
pub(crate) fn show(app: &mut DesignApp, ui: &mut egui::Ui, d: &Dialog, params: Result<Value, String>) {
    if d.fields.get("uid").and_then(Value::as_u64).is_some_and(|uid| app.session.active().is_none_or(|st| st.uid != uid)) {
        #[cfg(not(target_arch = "wasm32"))]
        app.output_preview.native.clear();
        ui.label("Select the source document to preview this export.");
        return;
    }
    if d.id == "bookPdfExport" || d.fields.contains_key("bookIdentity") || d.b("bookMultiple") {
        #[cfg(not(target_arch = "wasm32"))]
        app.output_preview.native.clear();
        ui.label("Output preview is unavailable for book exports.");
        return;
    }
    egui::CollapsingHeader::new("Output Preview").default_open(true).show(ui, |ui| {
        ui.small("Exported sheet; printer paper placement is not simulated.");
        #[cfg(not(target_arch = "wasm32"))]
        app.output_preview.native.show(&app.session, ui, d.id.as_str(), params);
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (app, params);
            ui.label("Preview is unavailable in this browser. Export remains available.");
        }
    });
}
pub(crate) fn poll(app: &mut DesignApp, ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    app.output_preview.native.poll(&app.session, app.ui.dialog.as_ref().map(|d| d.id.as_str()), app.pdf_export_job.busy(), ctx);
    #[cfg(target_arch = "wasm32")]
    let _ = (&app.output_preview, ctx);
}
#[cfg(not(target_arch = "wasm32"))]
use std::{
    sync::{
        Arc, Weak,
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
#[cfg(not(target_arch = "wasm32"))]
type Done = (u64, Result<pagenor_engine::OutputPreview, String>);
#[cfg(not(target_arch = "wasm32"))]
struct Key {
    doc: Weak<pagenor_doc::Document>,
    uid: u64,
    fonts: u64,
    dialog: String,
    params: Value,
}
#[cfg(not(target_arch = "wasm32"))]
impl Key {
    fn same_request(&self, other: &Self) -> bool {
        self.doc.ptr_eq(&other.doc) && self.uid == other.uid && self.dialog == other.dialog && self.params == other.params
    }
    fn same(&self, other: &Self) -> bool {
        self.same_request(other) && self.fonts == other.fonts
    }
    fn same_document(&self, s: &pagenor_engine::Session) -> bool {
        s.active().is_some_and(|st| st.uid == self.uid && Weak::ptr_eq(&self.doc, &Arc::downgrade(&st.doc)))
    }
    fn current(&self, s: &pagenor_engine::Session) -> bool {
        self.same_document(s) && self.fonts == pagenor_fonts::FontDb::global().scan_generation()
    }
}
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Native {
    key: Option<Key>,
    sheet: usize,
    sheets: usize,
    requested: Option<Instant>,
    rx: Option<mpsc::Receiver<Done>>,
    epoch: Arc<AtomicU64>,
    alive: Arc<AtomicUsize>,
    texture: Option<egui::TextureHandle>,
    size: egui::Vec2,
    status: String,
}
#[cfg(not(target_arch = "wasm32"))]
type Render = Box<dyn FnOnce(&pagenor_engine::Session, &Value, &mut dyn FnMut() -> bool) -> Result<pagenor_engine::OutputPreview, String> + Send>;
#[cfg(not(target_arch = "wasm32"))]
struct Alive(Arc<AtomicUsize>);
#[cfg(not(target_arch = "wasm32"))]
impl Drop for Alive {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Drop for Native {
    fn drop(&mut self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Native {
    fn invalidate(&mut self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
        self.rx = None;
        self.texture = None;
        self.status = "Preparing preview…".into();
        self.requested = Some(Instant::now());
    }
    fn clear(&mut self) {
        if self.key.is_some() || self.rx.is_some() || self.texture.is_some() {
            self.invalidate();
        }
        self.key = None;
        self.requested = None;
        self.status.clear();
        self.sheets = 0;
        self.sheet = 1;
    }
    fn poll(&mut self, s: &pagenor_engine::Session, dialog: Option<&str>, exporting: bool, ctx: &egui::Context) {
        if exporting
            || !matches!(dialog, Some("pdfExport" | "print"))
            || self.key.as_ref().is_some_and(|key| !key.same_document(s) || Some(key.dialog.as_str()) != dialog)
        {
            self.clear();
            return;
        }
        if self.key.as_ref().is_some_and(|key| !key.current(s)) {
            self.invalidate();
            return;
        }
        let done = self.rx.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(done) => Some(Some(done)),
            Err(mpsc::TryRecvError::Disconnected) => Some(None),
            Err(mpsc::TryRecvError::Empty) => None,
        });
        if let Some(done) = done {
            self.rx = None;
            match done {
                Some((id, Ok(r))) if id == self.epoch.load(Ordering::Acquire) => {
                    self.sheet = r.sheet;
                    self.sheets = r.sheets;
                    self.size = egui::vec2(r.image.width as f32, r.image.height as f32);
                    let image = egui::ColorImage::from_rgba_unmultiplied([r.image.width as usize, r.image.height as usize], &r.image.pixels);
                    self.texture = Some(ctx.load_texture("pagenor-output-preview", image, egui::TextureOptions::LINEAR));
                    self.status = if r.warnings.is_empty() { String::new() } else { format!("{} export warning(s).", r.warnings.len()) };
                }
                Some((id, Err(error))) if id == self.epoch.load(Ordering::Acquire) => self.status = format!("Preview unavailable: {error}"),
                None => self.status = "Preview worker unavailable. Export remains available.".into(),
                _ => {}
            }
        }
    }
    fn show(&mut self, s: &pagenor_engine::Session, ui: &mut egui::Ui, dialog: &str, params: Result<Value, String>) {
        let Some(st) = s.active() else {
            self.clear();
            ui.label("No document.");
            return;
        };
        let mut params = match params {
            Ok(p) => p,
            Err(e) => {
                self.clear();
                ui.label(e);
                return;
            }
        };
        if let Some(m) = params.as_object_mut() {
            for k in ["path", "_pdfFileName", "printer", "copies", "collate", "duplex", "driverOptions", "scaling"] {
                m.remove(k);
            }
        }
        let key = Key {
            doc: Arc::downgrade(&st.doc),
            uid: st.uid,
            fonts: pagenor_fonts::FontDb::global().scan_generation(),
            dialog: dialog.to_owned(),
            params,
        };
        if self.key.as_ref().is_none_or(|old| !old.same(&key)) {
            let reset = self.key.as_ref().is_none_or(|old| !old.same_request(&key));
            self.key = Some(key);
            if reset {
                self.sheet = 1;
                self.sheets = 0;
            }
            self.invalidate();
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(self.sheet > 1, egui::Button::new("Previous Sheet")).clicked() {
                self.sheet = self.sheet.saturating_sub(1).max(1);
                self.invalidate();
            }
            ui.label(format!("Sheet {} of {}", self.sheet.max(1), if self.sheets == 0 { "…".to_owned() } else { self.sheets.to_string() }));
            if ui.add_enabled(self.sheet < self.sheets, egui::Button::new("Next Sheet")).clicked() {
                self.sheet = self.sheet.saturating_add(1);
                self.invalidate();
            }
        });
        if let Some(at) = self.requested {
            if at.elapsed() >= Duration::from_millis(150) && self.alive.load(Ordering::Acquire) == 0 {
                self.start(s, ui.ctx());
            }
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        if let Some(texture) = &self.texture {
            let scale = (ui.available_width().min(280.0) / self.size.x).min(180.0 / self.size.y).min(1.0);
            ui.add(
                egui::Image::new((texture.id(), self.size))
                    .fit_to_exact_size(self.size * scale)
                    .alt_text(format!("Output preview, sheet {}", self.sheet)),
            );
        } else {
            ui.label("No preview yet.");
        }
        if !self.status.is_empty() {
            ui.label(&self.status);
        }
    }
    fn start(&mut self, s: &pagenor_engine::Session, ctx: &egui::Context) {
        self.start_with(s, ctx, Box::new(|s, p, current| pagenor_engine::output_preview_report(s, p, current).map_err(|e| e.to_string())));
    }
    fn start_with(&mut self, s: &pagenor_engine::Session, ctx: &egui::Context, render: Render) {
        if self.alive.load(Ordering::Acquire) != 0 {
            return;
        }
        let Some(key) = &self.key else { return };
        if !key.same_document(s) {
            self.clear();
            return;
        }
        let Some(mut snapshot) = s.active().cloned() else {
            return;
        };
        snapshot.history = Default::default();
        snapshot.saved_doc = snapshot.doc.clone();
        snapshot.interaction = None;
        snapshot.preview_stash = None;
        let mut params = key.params.clone();
        params["sheet"] = serde_json::json!(self.sheet.max(1));
        params["maxSide"] = serde_json::json!(600);
        let id = self.epoch.load(Ordering::Acquire);
        let epoch = self.epoch.clone();
        let wake = ctx.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        self.alive.fetch_add(1, Ordering::AcqRel);
        let guard = Alive(self.alive.clone());
        self.requested = None;
        match std::thread::Builder::new().name("pagenor-output-preview".into()).spawn(move || {
            let _guard = guard;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut session = pagenor_engine::Session::new();
                session.add_document(snapshot);
                render(&session, &params, &mut || epoch.load(Ordering::Acquire) == id)
            }))
            .unwrap_or_else(|_| Err("preview could not be rendered".into()));
            if epoch.load(Ordering::Acquire) == id {
                let _ = tx.send((id, result));
            }
            wake.request_repaint();
        }) {
            Ok(_) => self.rx = Some(rx),
            Err(error) => self.status = format!("Preview worker unavailable: {error}"),
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn rapid_requests_never_overlap_workers_and_close_releases_the_snapshot() {
        let ctx = egui::Context::default();
        let mut s = pagenor_engine::Session::new();
        s.execute("file.new", &serde_json::json!({})).unwrap();
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Original.ttf"), include_bytes!("../../../assets/fonts/SourceSerif4-Regular.ttf")).unwrap();
        let loaded = pagenor_fonts::FontDb::global().load_document_fonts(folder.path());
        assert_ne!(loaded.scope, 0);
        let guard = Arc::new(pagenor_engine::FontScope(loaded.scope));
        let fonts = Arc::downgrade(&guard);
        {
            let st = s.active_mut().unwrap();
            Arc::make_mut(&mut st.doc).font_scope = loaded.scope;
            st.fonts = Some(guard);
        }
        let doc = Arc::downgrade(&s.active().unwrap().doc);
        let uid = s.active().unwrap().uid;
        let mut state = Native::default();
        let _ = state.key.insert(Key {
            doc: doc.clone(),
            uid,
            fonts: pagenor_fonts::FontDb::global().scan_generation(),
            dialog: "pdfExport".into(),
            params: serde_json::json!({}),
        });
        let (started, ready) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        state.start_with(
            &s,
            &ctx,
            Box::new(move |_, _, current| {
                started.send(()).unwrap();
                blocked.recv().unwrap();
                assert!(!current());
                Err("cancelled".into())
            }),
        );
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(state.alive.load(Ordering::Acquire), 1);
        let overlapping = Arc::new(AtomicUsize::new(0));
        for _ in 0..100 {
            let count = overlapping.clone();
            state.invalidate();
            state.start_with(
                &s,
                &ctx,
                Box::new(move |_, _, _| {
                    count.fetch_add(1, Ordering::AcqRel);
                    Err("unexpected worker".into())
                }),
            );
        }
        assert_eq!(overlapping.load(Ordering::Acquire), 0);
        assert_eq!(state.alive.load(Ordering::Acquire), 1);
        state.clear();
        drop(s);
        assert!(doc.upgrade().is_some() && fonts.upgrade().is_some());
        release.send(()).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while state.alive.load(Ordering::Acquire) != 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(state.alive.load(Ordering::Acquire), 0);
        assert!(doc.upgrade().is_none() && fonts.upgrade().is_none());
        assert!(state.rx.is_none() && state.texture.is_none() && state.key.is_none());
    }
}
#[cfg(all(test, not(target_arch = "wasm32")))]
mod interaction_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    fn settle(h: &mut egui_kittest::Harness<'static, crate::test_window::Window>, sheet: usize) {
        eprintln!("preview settle: dialog={:?}, requested sheet={sheet}", h.state().app.ui.dialog.as_ref().map(|dialog| dialog.id.as_str()));
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if h.state().app.output_preview.native.requested.is_some() {
                h.state_mut().app.output_preview.native.requested = Some(Instant::now() - Duration::from_secs(1));
            }
            h.run_steps(2);
            if h.state().app.output_preview.native.texture.is_some() && h.state().app.output_preview.native.sheet == sheet {
                // Uploading the image changes the centered dialog's measured height, which moves
                // the button over several frames: click only once it has stopped.
                let button = |h: &egui_kittest::Harness<'static, crate::test_window::Window>| h.get_by_label("Next Sheet").rect();
                h.run_steps(3);
                let mut at = button(h);
                loop {
                    h.run_steps(1);
                    let now = button(h);
                    if now == at {
                        break;
                    }
                    assert!(Instant::now() < until, "the dialog did not stop moving: {at:?} {now:?}");
                    at = now;
                }
                if h.state().app.output_preview.native.texture.is_some() && h.state().app.output_preview.native.sheet == sheet {
                    return;
                }
            }
            let state = &h.state().app.output_preview.native;
            assert!(
                Instant::now() < until,
                "preview did not settle: status={} sheet={} sheets={} alive={} requested={} receiver={} key={}",
                state.status,
                state.sheet,
                state.sheets,
                state.alive.load(Ordering::Acquire),
                state.requested.is_some(),
                state.rx.is_some(),
                state.key.is_some()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn print_and_pdf_preview_page_through_without_changing_the_preset() {
        // Other tests add/remove document font scopes. A real UI session must react
        // to those generations; isolate this paging assertion from unrelated tests.
        const CHILD: &str = "PAGENOR_TEST_OUTPUT_PREVIEW_UI_ISOLATED";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "output_preview::interaction_tests::print_and_pdf_preview_page_through_without_changing_the_preset", "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            return;
        }
        pagenor_fonts::FontDb::global().load_system_fonts();
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", serde_json::json!({"pages":3,"facingPages":false})).unwrap();
        // Warm the real export/font pipeline before measuring asynchronous UI settling.
        // No output path is supplied and no native dialog or printer is involved.
        app.session.execute("file.exportPdf", &serde_json::json!({})).unwrap();
        crate::dialogs::open_pdf_export(&mut app);
        let mut h = crate::test_window::open_with_step_dt(app, egui::vec2(1440.0, 900.0), 0.25);
        settle(&mut h, 1);
        assert_eq!(h.state().app.output_preview.native.sheets, 3);
        let preset = h.state().app.ui.dialog.as_ref().unwrap().s("preset");
        h.get_by_label("Next Sheet").click();
        h.run_steps(3);
        assert_eq!(h.state().app.output_preview.native.sheet, 2, "Next Sheet must advance the selected sheet");
        settle(&mut h, 2);
        assert_eq!(h.state().app.ui.dialog.as_ref().unwrap().s("preset"), preset);
        // Simulate an outdated font generation without changing system fonts or global state.
        let current = pagenor_fonts::FontDb::global().scan_generation();
        h.state_mut().app.output_preview.native.key.as_mut().unwrap().fonts = current.wrapping_sub(1);
        h.run_steps(2);
        settle(&mut h, 2);
        crate::dialogs::cancel(&mut h.state_mut().app);
        h.run_steps(3);
        assert!(h.state().app.output_preview.native.texture.is_none());
        let uid = h.state().app.session.active().unwrap().uid;
        h.state_mut().app.ui.dialog = Some(Dialog::new(
            "print",
            serde_json::json!({"uid":uid,"copies":1,"collate":true,"range":"all","pages":"1","sequence":"all","reverseOrder":false,"spreads":false,"scaling":"shrinkToFit","duplex":"default","bleed":false,"marksWeight":"0.25 pt","marksOffset":"6 pt","standard":"none"}),
        ));
        h.run_steps(3);
        settle(&mut h, 1);
        h.get_by_label("Next Sheet").click();
        h.run_steps(3);
        assert_eq!(h.state().app.output_preview.native.sheet, 2, "Next Sheet must advance the selected sheet");
        settle(&mut h, 2);
        assert_eq!(h.state().app.output_preview.native.sheets, 3);
        h.state_mut().app.run("file.new", serde_json::json!({"title":"Other"})).unwrap();
        h.run_steps(4);
        assert!(h.state().app.output_preview.native.texture.is_none());
        assert!(h.state().app.output_preview.native.key.is_none(), "a dialog bound to another document cannot show this document's preview");
    }
}
