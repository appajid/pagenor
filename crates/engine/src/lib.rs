//! The Pagenor engine façade.
//!
//! Every user-visible action is a command with a stable id (`frame.create`, `text.insert`,
//! `layout.pages.insert`…) and JSON parameters. The egui UI, the CLI, the control channel and MCP
//! all go through [`Session::execute`]. Tools (pointer gestures) are hosted here and reduce to
//! commands, so every gesture is journaled and replayable.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod cmd;
pub mod cover;
mod disk_version;
pub mod dtd;
pub mod guard;
pub mod links;
pub mod math;
#[cfg(not(target_arch = "wasm32"))]
mod native_save;
pub mod plugins;
pub mod recovery;
#[cfg(not(target_arch = "wasm32"))]
mod recovery_runs;
pub mod sample;
pub mod script;
mod tooling;
pub mod ui_commands;

use std::sync::Arc;

use pagenor_compose::{Cache, ComposedStory};
use pagenor_doc::{Document, LayerId, Selection, Story, StoryId};
use serde_json::Value;

#[cfg(not(target_arch = "wasm32"))]
pub use native_save::{replace_with as write_atomic_with, write as write_atomic};

pub use cmd::export::{PdfExportProgress, PdfExportReport, pdf_export_report};
pub use cmd::output_preview::{OutputPreview, output_preview_report};
pub use cmd::{CommandInfo, CommandSpec, command_specs, find_command};
pub use pagenor_compose as compose;
pub use pagenor_doc as doc;
pub use pagenor_tools as tools;
pub use tooling::{SnapView, UiRequest, ViewInfo};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("unknown command `{0}`")]
    UnknownCommand(String),
    #[error("command `{0}` is not available right now: {1}")]
    Disabled(String, String),
    #[error("invalid parameters for `{cmd}`: {msg}")]
    BadParams { cmd: String, msg: String },
    #[error("no active document")]
    NoDocument,
    #[error("{0}")]
    Other(String),
    /// A command panicked; the guard kept the document (a bug: please report it).
    #[error("internal error in `{0}` (the document was kept as it was): {1}")]
    Internal(String, String),
}

impl From<pagenor_doc::DocError> for EngineError {
    fn from(e: pagenor_doc::DocError) -> Self {
        EngineError::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;

mod history_stack;
pub use history_stack::HistoryStack;

#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub label: String,
    pub doc: Arc<Document>,
    pub selection: Selection,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    /// Command rollback snapshots share history; read-only panel queries must not
    /// clone every undo entry in every open document on each pointer repaint.
    pub undo: Arc<HistoryStack>,
    pub redo: Arc<HistoryStack>,
    pub limit: usize,
}

#[derive(Clone, Debug)]
pub struct Interaction {
    pub label: String,
    pub doc: Arc<Document>,
    pub selection: Selection,
    pub preview: Option<(String, Value)>,
}

#[derive(Clone, Debug)]
pub struct DocState {
    pub doc: Arc<Document>,
    pub selection: Selection,
    pub history: History,
    pub path: Option<String>,
    pub revision: u64,
    pub saved_revision: u64,
    /// The document as last saved (dirty = the current document is a different allocation).
    pub saved_doc: Arc<Document>,
    pub(crate) disk_version: disk_version::DiskVersion,
    pub active_layer: LayerId,
    pub interaction: Option<Interaction>,
    /// Editing parent spreads (Pages panel double-click on a parent).
    pub editing_parents: bool,
    pub uid: u64,
    /// Unfilled document while data-merge preview is showing a record. Not saved.
    pub preview_stash: Option<Arc<Document>>,
    /// 1-based record currently previewed.
    pub preview_record: Option<u32>,
    /// The fonts the document brought (`doc.font_scope`), found while it is open.
    pub fonts: Option<Arc<FontScope>>,
    /// Recovery keys are independent of runtime UIDs and shared with state snapshots.
    pub(crate) recovery_entries: Arc<recovery::Entries>,
}

/// A document's font scope ([`pagenor_fonts::FontDb::load_document_fonts`]): its fonts are
/// found until the document's state (with every copy of it) is gone — closed, reverted, or its
/// session ended.
#[derive(Debug)]
pub struct FontScope(pub u32);

impl Drop for FontScope {
    fn drop(&mut self) {
        pagenor_fonts::FontDb::global().close_scope(self.0);
    }
}

static NEXT_UID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl DocState {
    pub fn new(doc: Document, path: Option<String>) -> Self {
        let active_layer = doc.default_layer();
        let doc = Arc::new(doc);
        DocState {
            saved_doc: doc.clone(),
            disk_version: Default::default(),
            doc,
            selection: Selection::default(),
            history: History { limit: 1000, ..Default::default() },
            path,
            revision: 1,
            saved_revision: 1,
            active_layer,
            interaction: None,
            editing_parents: false,
            uid: NEXT_UID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            preview_stash: None,
            preview_record: None,
            fonts: None,
            recovery_entries: Arc::default(),
        }
    }
    pub fn is_dirty(&self) -> bool {
        !Arc::ptr_eq(&self.doc, &self.saved_doc)
    }
    pub fn title(&self) -> String {
        self.path
            .as_deref()
            .and_then(|p| std::path::Path::new(p).file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.doc.title.clone())
    }
}

/// Preferences that the engine needs (UI keeps its own).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub show_hidden_characters: bool,
    pub typographers_quotes: bool,
    /// Polygon Settings (double-click the Polygon tool): number of sides, star inset (0–1).
    pub polygon_sides: u32,
    pub star_inset: f64,
    /// Scaling objects scales their stroke weights (Preferences › General › When Scaling).
    pub scale_strokes: bool,
    /// X/Y/W/H in the Control and Properties panels measure the stroke's outer edge.
    pub dimensions_include_stroke: bool,
    /// Preferences › General › Transformations are Totals: rotation, shear and scale of nested
    /// objects (a graphic in a frame, objects in groups) are measured on the pasteboard rather
    /// than relative to their container.
    pub transformations_are_totals: bool,
    /// Preferences › General › Page Numbering View: Absolute (1, 2, 3… from the first page) instead
    /// of section numbering (the page names, e.g. "iv", "A-3").
    pub absolute_page_numbers: bool,
    /// Preferences › Composition › Highlight: H&J violations, custom tracking/kerning, substituted
    /// fonts (screen only).
    pub highlight_hj: bool,
    pub highlight_keeps: bool,
    pub highlight_custom_tracking: bool,
    pub highlight_substituted_fonts: bool,
    /// Preferences › Appearance of Black › Printing / Exporting: 100% K as rich (pure) black in
    /// RGB output (PNG) instead of the accurate dark grey.
    pub rich_black_output: bool,
    /// Font menu favourites (family names).
    pub favorite_fonts: Vec<String>,
    /// Fonts picked in the font menus, most recent first (shown at the menus' top).
    pub recent_fonts: Vec<String>,
    /// Preferences › Type › Show Font Names in English: the font menus show CJK families by their
    /// English names instead of their native ones. Documents store the English name either way.
    pub show_font_names_in_english: bool,
    /// Preferences › Type › Smart Text Reflow: pages follow the primary text frame's story
    /// (added when an edit makes it overset, empty ones at the end removed; deleted pages and
    /// frames are not put back).
    pub smart_text_reflow: bool,
    /// Preferences › Autocorrect: typing a space or punctuation after a listed word replaces it.
    pub autocorrect: bool,
    /// Misspelled word → correction (lowercase; the correction follows the typed capitalisation).
    pub autocorrect_list: Vec<(String, String)>,
    /// Preferences › Track Changes › Show: added text highlighted on screen.
    pub show_added_text: bool,
    /// Preferences › Notes: note anchors shown in layout view.
    pub show_note_anchors: bool,
    /// Preferences › File Handling: minutes between document recovery saves.
    pub recovery_minutes: f64,
    /// File › New › Document › Save Document Preset: saved document presets, by name (`title`).
    pub document_presets: Vec<pagenor_doc::build::NewDocument>,
}

/// A starter autocorrect list (common English typing slips).
pub fn default_autocorrect() -> Vec<(String, String)> {
    [
        ("teh", "the"),
        ("adn", "and"),
        ("taht", "that"),
        ("recieve", "receive"),
        ("seperate", "separate"),
        ("occured", "occurred"),
        ("untill", "until"),
        ("wich", "which"),
        ("becuase", "because"),
        ("definately", "definitely"),
        ("thier", "their"),
        ("alot", "a lot"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect()
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            document_presets: Vec::new(),
            show_hidden_characters: false,
            typographers_quotes: true,
            polygon_sides: 6,
            star_inset: 0.0,
            scale_strokes: true,
            dimensions_include_stroke: true,
            transformations_are_totals: true,
            absolute_page_numbers: false,
            highlight_hj: false,
            highlight_keeps: false,
            highlight_custom_tracking: false,
            highlight_substituted_fonts: true,
            rich_black_output: false,
            favorite_fonts: Vec::new(),
            recent_fonts: Vec::new(),
            show_font_names_in_english: false,
            smart_text_reflow: true,
            autocorrect: false,
            autocorrect_list: default_autocorrect(),
            show_added_text: true,
            show_note_anchors: true,
            recovery_minutes: 0.5,
        }
    }
}

pub struct Session {
    docs: Vec<DocState>,
    active: Option<usize>,
    /// An undoable command is running: the commands it runs are part of its undo step.
    in_undo_step: bool,
    pub prefs: Prefs,
    pub cache: Arc<Cache>,
    pub(crate) tool: Box<dyn pagenor_tools::Tool>,
    pub(crate) tool_doc: Option<(u64, bool)>,
    pub journal: Vec<(String, Value)>,
    pub clipboard: Option<Arc<Document>>,
    /// The x the clipboard's objects are measured from on their spread: its spine, or the left edge of
    /// single-sided pages. Paste keeps their distance from it.
    pub clipboard_origin: f64,
    /// Crash-recovery folder (the app sets it; saving or closing a document removes its entry).
    pub recovery_dir: Option<std::path::PathBuf>,
    /// Copied text with its formatting (a frameless story slice) and its plain text.
    pub text_clipboard: Option<(Arc<pagenor_doc::Story>, String)>,
    /// Where `text_clipboard` was copied from.
    pub(crate) text_clipboard_source: Option<cmd::edit::TextSource>,
    /// The document (`DocState::uid`) the object clipboard was copied in.
    pub(crate) clipboard_source: Option<u64>,
    /// Exact system text emitted for the current object clipboard; never document state.
    pub(crate) object_clipboard_marker: Option<String>,
    /// Random namespace for object ownership, initialized before the first successful Copy/Cut.
    pub(crate) object_clipboard_nonce: Option<[u8; 16]>,
    /// Requests for the UI (dialogs, view changes) produced by tools/commands.
    pub ui_requests: Vec<UiRequest>,
    /// Graphic loaded in the place cursor: (asset, natural size in points).
    pub loaded: Option<(pagenor_doc::AssetId, (f64, f64))>,
    pub loaded_queue: std::collections::VecDeque<(pagenor_doc::AssetId, (f64, f64))>,
    pub(crate) untitled: u32,
    /// Transforms applied to the current selection, oldest first (Transform Again / Sequence
    /// Again), with the selection they were applied to and whether the last one came from a
    /// tool interaction (its previews replace each other).
    pub(crate) transforms: (Vec<(String, Value)>, Vec<pagenor_doc::ItemId>, bool),
    /// Drag and drop text editing: the press landed in the selected text.
    pub(crate) text_drag: bool,
    /// Character formatting chosen at a bare caret, for the text typed there next.
    pub(crate) typing_format: Option<cmd::text::TypingFormat>,
    /// The open Object Library (File › New / Open Library).
    pub library: Option<cmd::library::Library>,
    /// The open book (File › Open Book).
    pub book: Option<cmd::book::Book>,
    /// Content Collector conveyor: collected objects as snippets (name, bytes).
    pub conveyor: Vec<(String, Vec<u8>)>,
    pub(crate) find_context: Option<cmd::find::FindContext>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    /// The name `file.new` gives the next document without a title (New Document shows it).
    /// Turns parent page editing on or off to show text Find Next found there, keeping that text
    /// selected and the search where it is: the next Find Next goes on after the match instead of
    /// starting again from it.
    pub fn edit_parents_keeping_find(&mut self, on: bool) -> Result<()> {
        let st = self.doc()?;
        let selection = st.selection.clone();
        let current = self.find_context.as_ref().is_some_and(|c| c.is_current(st));
        let context = self.find_context.take().filter(|_| current);
        self.execute("layout.parents.edit", &serde_json::json!({"on": on}))?;
        let st = self.doc_mut()?;
        st.selection = selection;
        st.revision = st.revision.saturating_add(1);
        if let Some(mut c) = context {
            c.acknowledge(st);
            self.find_context = Some(c);
        }
        Ok(())
    }

    pub fn reset_find_scope(&mut self) {
        self.find_context = None;
    }

    pub fn next_untitled_title(&self) -> String {
        format!("Untitled-{}", self.untitled.saturating_add(1))
    }

    pub fn new() -> Self {
        guard::install_panic_hook();
        Session {
            docs: vec![],
            active: None,
            in_undo_step: false,
            prefs: Prefs::default(),
            cache: Arc::new(Cache::new()),
            tool: pagenor_tools::create("selection"),
            tool_doc: None,
            journal: vec![],
            clipboard: None,
            clipboard_origin: 0.0,
            recovery_dir: None,
            text_clipboard: None,
            text_clipboard_source: None,
            clipboard_source: None,
            object_clipboard_marker: None,
            object_clipboard_nonce: None,
            ui_requests: vec![],
            loaded: None,
            loaded_queue: Default::default(),
            transforms: Default::default(),
            text_drag: false,
            typing_format: None,
            library: None,
            conveyor: Vec::new(),
            find_context: None,
            book: None,
            untitled: 0,
        }
    }

    pub fn documents(&self) -> &[DocState] {
        &self.docs
    }
    pub fn active_index(&self) -> Option<usize> {
        self.active
    }
    /// A page's label as the UI shows it (Page Numbering View).
    pub fn page_label(&self, abs: usize) -> String {
        match self.active() {
            Some(d) if !self.prefs.absolute_page_numbers => d.doc.page_name(abs),
            _ => (abs + 1).to_string(),
        }
    }

    /// The page a typed page reference means: `+n` is always absolute; otherwise a section page
    /// name (section numbering) or a position (absolute numbering, or no page has that name).
    pub fn resolve_page(&self, s: &str) -> Option<usize> {
        let d = self.active()?;
        let n = d.doc.page_count();
        let s = s.trim();
        let pos = |t: &str| t.parse::<usize>().ok().filter(|k| (1..=n).contains(k)).map(|k| k - 1);
        if let Some(t) = s.strip_prefix('+') {
            return pos(t);
        }
        if !self.prefs.absolute_page_numbers
            && let Some(i) = (0..n).find(|i| d.doc.page_name(*i).eq_ignore_ascii_case(s))
        {
            return Some(i);
        }
        pos(s)
    }

    pub fn active(&self) -> Option<&DocState> {
        self.active.and_then(|i| self.docs.get(i))
    }

    /// Apply unfinished OS text to an isolated copy for inline composition display.
    /// The live document, selection, typing format, history and recovery are untouched.
    pub fn transient_text_insertion(&self, text: &str) -> Result<(Arc<Document>, Selection)> {
        let source = self.doc()?;
        let mut state = DocState::new((*source.doc).clone(), None);
        state.uid = source.uid; // The pending typing format is addressed by document UID.
        state.selection = source.selection.clone();
        state.fonts = source.fonts.clone();
        let mut transient = Self::new();
        transient.add_document(state);
        transient.typing_format = self.typing_format.clone();
        transient.prefs = self.prefs.clone();
        // Preedit does not add/delete pages or apply substitutions before OS commit.
        transient.prefs.smart_text_reflow = false;
        transient.execute("text.insert", &serde_json::json!({"text": text, "raw": true}))?;
        let result = transient.doc()?;
        Ok((result.doc.clone(), result.selection.clone()))
    }
    pub fn active_mut(&mut self) -> Option<&mut DocState> {
        self.active.and_then(|i| self.docs.get_mut(i))
    }
    pub fn doc(&self) -> Result<&DocState> {
        self.active().ok_or(EngineError::NoDocument)
    }
    pub fn doc_mut(&mut self) -> Result<&mut DocState> {
        self.active_mut().ok_or(EngineError::NoDocument)
    }
    pub fn set_active(&mut self, i: usize) {
        if i < self.docs.len() && self.active != Some(i) {
            self.stop_data_preview();
            self.loaded = None;
            self.loaded_queue.clear();
            self.active = Some(i);
        }
    }
    pub fn add_document(&mut self, d: DocState) -> usize {
        self.stop_data_preview();
        self.loaded = None;
        self.loaded_queue.clear();
        self.docs.push(d);
        self.active = Some(self.docs.len() - 1);
        self.docs.len() - 1
    }
    /// Put the unfilled template back. Preview is session state and must not be saved.
    pub fn stop_data_preview(&mut self) {
        let Some(st) = self.active_mut() else { return };
        st.preview_record = None;
        let Some(stash) = st.preview_stash.take() else { return };
        st.doc = stash;
        st.revision = st.revision.saturating_add(1);
        self.release_cache();
    }
    pub fn close_document(&mut self, i: usize) {
        if self.active == Some(i) {
            self.stop_data_preview();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(d) = self.docs.get(i) {
            recovery::discard_document(d);
        }
        if i < self.docs.len() {
            self.loaded = None;
            self.loaded_queue.clear();
            self.docs.remove(i);
            self.active = if self.docs.is_empty() { None } else { Some(i.min(self.docs.len() - 1)) };
            if self.docs.is_empty() {
                // Jobs already drawing retain their old Arc; they cannot refill this idle cache.
                self.cache = Arc::new(Cache::new());
            } else {
                self.release_cache();
            }
        }
    }

    /// Release only states no open document can return to. Do not flush other documents' warm
    /// compositions, and do not scan history on ordinary edits or saves.
    pub(crate) fn release_cache(&self) {
        let mut seen = std::collections::HashSet::new();
        let mut live = Vec::new();
        for state in &self.docs {
            let snapshots = [Some(&state.doc), Some(&state.saved_doc), state.preview_stash.as_ref(), state.interaction.as_ref().map(|i| &i.doc)];
            let history = state.history.undo.iter().chain(state.history.redo.iter()).map(|h| &h.doc);
            for document in snapshots.into_iter().flatten().chain(history) {
                if seen.insert(Arc::as_ptr(document)) {
                    live.push(document.as_ref());
                }
            }
        }
        self.cache.retain_live(live);
    }

    /// Run a command by id. Edits push one undo step (unless inside an interaction).
    /// Run command `id`. A panic inside it becomes [`EngineError::Internal`] and leaves the
    /// document as it was (see [`guard`]).
    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value> {
        let result = self.guarded(id, |s| s.execute_unguarded(id, params));
        cmd::text::retain_pending_typing_format(self);
        if self.find_context.as_ref().is_some_and(|context| self.active().is_none_or(|st| !context.is_current(st))) {
            self.reset_find_scope();
        }
        result
    }

    fn execute_unguarded(&mut self, id: &str, params: &Value) -> Result<Value> {
        let spec = find_command(id).ok_or_else(|| EngineError::UnknownCommand(id.into()))?;
        if !matches!(id, "find.find" | "find.next" | "find.change") && (spec.undoable || spec.journal) {
            self.reset_find_scope();
        }
        if matches!(id, "find.next" | "find.change") {
            self.stop_data_preview();
        }
        if self.find_context.as_ref().is_some_and(|context| self.active().is_none_or(|st| !context.is_current(st))) {
            self.reset_find_scope();
        }

        if let Err(e) = (spec.enabled)(self) {
            // A command that takes `ids` acts on the objects the call names, so the selection
            // doesn't matter: with a text caret, nothing selected, or a selection the command
            // can't act on, `{"ids": [5]}` still runs.
            let named = if cmd::selection_reason(&e) { cmd::named_targets(spec, params) } else { None };
            let Some(ids) = named else { return Err(EngineError::Disabled(id.into(), e)) };
            let st = self.doc()?;
            if let Some(gone) = ids.iter().find(|i| st.doc.item(**i).is_none()) {
                return Err(EngineError::Disabled(id.into(), format!("no object with id {}", gone.0)));
            }
        }
        // Preview is temporary. Save, merge, and every other edit restore the template first.
        // Queries stay read-only so the panel can poll fields during a preview. `data.preview`
        // itself is the one command that fills the live document.
        if id != "data.preview" && (spec.undoable || spec.journal) {
            self.stop_data_preview();
        }
        let before = self.active().map(|d| (d.uid, d.doc.clone(), d.selection.clone()));
        // What an undoable command runs is part of its undo step.
        let nested = self.in_undo_step;
        self.in_undo_step = nested || spec.undoable;
        let ran = (spec.run)(self, params);
        self.in_undo_step = nested;
        let mut r = match ran {
            Ok(r) => r,
            Err(e) => {
                // What it did before it failed can be undone too.
                self.record_undo_step(spec, before, nested);
                return Err(e);
            }
        };
        // Undo, redo or deleting layers can take the active layer away: new objects would land on
        // a layer that isn't there (invisible, not exported). Fall back to the top layer.
        if let Some(st) = self.active_mut()
            && st.doc.layer(st.active_layer).is_none()
        {
            st.active_layer = st.doc.default_layer();
        }
        self.record_transform(id, params);
        // Deleting only the return beside a table moves the caret and edits nothing: running the
        // layout passes on that unchanged document would turn a caret step into an undo step.
        let caret_step = matches!(id, "text.delete" | "edit.cut" | "edit.clear")
            && before.as_ref().is_some_and(|(uid, doc, _)| self.active().is_some_and(|st| st.uid == *uid && Arc::ptr_eq(doc, &st.doc)));
        if self.prefs.smart_text_reflow && spec.undoable && !caret_step {
            self.smart_reflow(before.as_ref().map(|(uid, doc, _)| (*uid, doc)));
        }
        // Text deleted, replaced or cut with a text frame anchored in it takes the frame out of
        // its story's thread, as deleting a frame from the page does.
        if spec.undoable
            && !nested
            && let Some((uid, before, _)) = &before
            && let Some(st) =
                self.active_mut().filter(|st| st.uid == *uid && !Arc::ptr_eq(&st.doc, before) && st.doc.may_lose_anchored_frames(before))
        {
            let mut d = (*st.doc).clone();
            if d.settle_anchored_frames(before) {
                st.doc = Arc::new(d);
                st.revision = st.revision.saturating_add(1);
            }
        }
        // Live captions follow their sources.
        if spec.undoable
            && !caret_step
            && let Some(st) = self.active_mut()
            && st.interaction.is_none()
            && cmd::captions::has_live(&st.doc)
        {
            let mut d = (*st.doc).clone();
            if cmd::captions::refresh_live(&mut d) {
                st.doc = Arc::new(d);
                st.revision = st.revision.saturating_add(1);
            }
        }
        if matches!(id, "file.open" | "file.openIdml" | "file.openBytes")
            && let Some(st) = self.active()
        {
            cmd::add_open_font_warnings(&st.doc, &mut r);
        }
        self.record_undo_step(spec, before, nested);
        if spec.journal {
            self.journal.push((id.to_string(), params.clone()));
        }
        Ok(r)
    }

    /// Record undo if the document changed (and we're not previewing an interaction). A command
    /// run by an undoable one leaves the step to it: one command is one undo step.
    fn record_undo_step(&mut self, spec: &CommandSpec, before: Option<(u64, Arc<Document>, Selection)>, nested: bool) {
        if let (Some((uid, old, selection)), Some(st)) = (before, self.active_mut())
            && st.uid == uid
            && !Arc::ptr_eq(&old, &st.doc)
            && st.interaction.is_none()
            && spec.undoable
            && !nested
        {
            let entry = HistoryEntry { label: spec.label.to_string(), doc: old, selection };
            push_undo(st, entry);
        }
    }

    /// Smart Text Reflow for the primary story after a command (`before`: the document's uid and
    /// the document as it was): add threaded pages when [`reflow_adds_pages`] says so; remove
    /// trailing pages whose only object is an empty frame of it.
    fn smart_reflow(&mut self, before: Option<(u64, &Arc<Document>)>) {
        let Some(st) = self.active() else { return };
        if st.interaction.is_some() {
            return;
        }
        let Some(sid) = st.doc.settings.primary_story else { return };
        let Some(story) = st.doc.story(sid) else { return };
        // The same document before the command (none: the command made or opened it) and the
        // story's layout in it, composed first so that the cache ends up with the layout as it is.
        let before = before.filter(|(uid, _)| *uid == st.uid).map(|(_, doc)| (doc, self.cache.get(doc, sid, None)));
        if let Some((old, _)) = &before
            && old.settings.primary_story == Some(sid)
            && (st.doc.page_count() < old.page_count()
                || old.story(sid).is_some_and(|previous| previous.frames.iter().any(|id| !story.frames.contains(id))))
        {
            return;
        }
        let cs = self.cache.get(&st.doc, sid, None);
        let overset = cs.overset_at.is_some();
        let empty_tail = story.frames.len() > 1 && story.frames.last().is_some_and(|f| cs.frame(*f).is_none_or(|ft| ft.range.is_empty()));
        if !overset && !empty_tail {
            return;
        }
        if overset
            && let Some((old, was)) = &before
            && !reflow_adds_pages(old, &st.doc, sid, was, &cs)
        {
            return;
        }
        let mut d = (*st.doc).clone();
        if overset {
            let _ = cmd::place_text_autoflow_primary(&mut d, sid, 500);
        }
        // Drop empty trailing frames on the last pages (one frame, nothing else there).
        while let Some(story) = d.story(sid) {
            if story.frames.len() < 2 {
                break;
            }
            let Some(&last) = story.frames.last() else { break };
            let cs = pagenor_compose::compose_story(&d, sid, &Default::default());
            if cs.frame(last).is_some_and(|ft| !ft.range.is_empty()) {
                break;
            }
            let Some(page) = d.page_of_item(last) else { break };
            let alone =
                d.spreads.iter().flat_map(|sp| &sp.items).filter(|i| d.page_of_item(i.id) == Some(page)).map(|i| i.id).eq(std::iter::once(last));
            if page + 1 != d.page_count() || !alone || d.page_count() < 2 {
                break;
            }
            if d.remove_item(last).is_err() || d.delete_pages(&[page]).is_err() {
                break;
            }
        }
        if let Some(st) = self.active_mut() {
            st.doc = Arc::new(d);
            st.revision += 1;
        }
    }

    /// Remember a move/rotate/scale/shear/flip for Transform Again.
    fn record_transform(&mut self, id: &str, params: &Value) {
        if !matches!(id, "transform.move" | "transform.rotate" | "transform.scale" | "transform.shear" | "transform.flip") {
            return;
        }
        let Some(st) = self.active() else { return };
        let sel = st.selection.items.clone();
        let live = st.interaction.is_some();
        let mut p = params.clone();
        if let Some(o) = p.as_object_mut() {
            o.remove("ids");
            o.remove("id");
        }
        let (list, on, was_live) = &mut self.transforms;
        if *on != sel {
            list.clear();
            *on = sel;
        } else if *was_live && live && list.last().is_some_and(|l| l.0 == id) {
            list.pop();
        }
        list.push((id.to_string(), p));
        *was_live = live;
    }

    /// Whether system text still identifies the current internal object clipboard.
    pub fn matches_object_clipboard(&self, text: &str) -> bool {
        self.clipboard.is_some() && self.object_clipboard_marker.as_deref() == Some(text)
    }

    pub fn commands(&self) -> Vec<CommandInfo> {
        command_specs().iter().map(|c| c.info(self)).collect()
    }

    /// Mutate the active document (copy-on-write) and bump the revision.
    pub fn edit<T>(&mut self, f: impl FnOnce(&mut Document, &mut Selection) -> Result<T>) -> Result<T> {
        let st = self.doc_mut()?;
        let mut doc = (*st.doc).clone();
        let mut sel = st.selection.clone();
        let r = f(&mut doc, &mut sel)?;
        crate::cmd::sync_placeholders(&mut doc);
        doc.sync_endnote_story();
        // Guide references are transient page indices. A page insertion/deletion/move
        // must not retarget them to a different page that happens to have that index.
        if !sel.items.is_empty() || sel.text.is_some() || sel.cells.is_some() {
            sel.guides.clear();
        }
        sel.guides.retain(|g| {
            let before = st.doc.spread(g.spread).and_then(|s| s.pages.get(g.page));
            let after = doc.spread(g.spread).and_then(|s| s.pages.get(g.page));
            before.zip(after).is_some_and(|(before, after)| before.id == after.id && after.guides.get(g.index).is_some())
        });
        st.doc = Arc::new(doc);
        st.selection = sel;
        st.revision += 1;
        Ok(r)
    }
}

/// Does Smart Text Reflow add pages for the command that turned `old` into `new` and left the
/// primary story `sid` overset (`was`, `now`: its layout in each)? Not when the command removed
/// pages or frames of the story (they would only come back), and not when the story was overset
/// already and the command didn't edit it.
fn reflow_adds_pages(old: &Document, new: &Document, sid: StoryId, was: &ComposedStory, now: &ComposedStory) -> bool {
    let (Some(a), Some(b)) = (old.story(sid), new.story(sid)) else { return true };
    // A story that just became the primary one is reflowed.
    if old.settings.primary_story != Some(sid) {
        return true;
    }
    let kept: std::collections::HashSet<_> = b.frames.iter().copied().collect();
    if new.page_count() < old.page_count() || a.frames.iter().any(|f| !kept.contains(f)) {
        return false;
    }
    // It fitted: the command made it overset.
    was.overset_at.is_none()
        || story_edited(a, b, was.overset_at != now.overset_at)
        || !reflow_formats_same(old, new, a, b, &old.footnote_options.ref_char_style, 0)
        || b.frames.iter().any(|id| match (old.item(*id), new.item(*id)) {
            (Some(before), Some(after)) => {
                before.path != after.path
                    || before.xf != after.xf
                    || before.text_frame().map(|f| &f.options) != after.text_frame().map(|f| &f.options)
            }
            _ => false,
        })
}

/// Did the command edit the story: change its text (in cells and footnotes too), or anything
/// else in it so that more or less of it fits (`refit`)? The frames it flows through don't count,
/// nor do rewrites that change nothing: a style rename touches every story that uses the style
/// and bumps the revision of every text.
fn story_edited(was: &Story, now: &Story, refit: bool) -> bool {
    if std::ptr::eq(was, now) {
        return false;
    }
    if was.text != now.text {
        return true;
    }
    let (mut a, mut b) = (was.clone(), now.clone());
    let mut texts = [Vec::new(), Vec::new()];
    for (st, texts) in [&mut a, &mut b].into_iter().zip(&mut texts) {
        st.frames.clear();
        st.for_each_text_mut(&mut |t| {
            t.rev = 0;
            texts.push(t.text.clone());
        });
    }
    a != b && (refit || texts[0] != texts[1])
}

fn reflow_composite_same(a: &pagenor_doc::Styles, b: &pagenor_doc::Styles, chars: &pagenor_doc::CharProps) -> bool {
    a.composite_font(&chars.font_family) == b.composite_font(&chars.font_family)
}

// Resolve formatting used or referenced by the primary story, including its invisible tail.
// Walk paragraph/run boundaries together; an unused definition must not resume page generation.
// Story comparison has already checked matching text, run lengths and child structure.
fn reflow_formats_same(
    before: &Document,
    after: &Document,
    story: &pagenor_doc::Story,
    current: &pagenor_doc::Story,
    note_style: &str,
    depth: usize,
) -> bool {
    let (a, b) = (&before.styles, &after.styles);
    if Arc::ptr_eq(a, b) && std::ptr::eq(story, current) && before.conditions == after.conditions {
        return true;
    }
    if depth >= 64 {
        return false;
    }
    // A condition-bank edit can change visibility while style/story Arcs stay shared.
    // Compare effective consumers only after the conservative format/dependency checks.
    let condition_bank_changed = before.conditions != after.conditions;
    let conditions_same = |chars: &pagenor_doc::CharProps| before.conditions_hide(&chars.conditions) == after.conditions_hide(&chars.conditions);
    let mut runs = story.runs().zip(current.runs()).peekable();
    for ((range, para), current_para) in story.para_ranges().into_iter().zip(&story.paras).zip(&current.paras) {
        let old = a.resolve_para(para);
        let new = b.resolve_para(current_para);
        if old != new || !reflow_composite_same(a, b, &old.1) {
            return false;
        }
        // These rules inject character styles without recording them in the story's runs.
        // Compare their resolved dependencies even in paragraphs not reached by composition.
        let mut may_change_visibility = !conditions_same(&old.1);
        if range.is_empty() && may_change_visibility {
            return false;
        }
        let mut condition_runs = Vec::new();
        for name in old
            .0
            .nested_styles
            .iter()
            .map(|rule| rule.style.as_str())
            .chain(old.0.grep_styles.iter().map(|rule| rule.style.as_str()))
            .chain(old.0.nested_line_styles.iter().map(|rule| rule.style.as_str()))
            .chain((old.0.drop_cap_lines > 1).then_some(old.0.drop_cap_style.as_str()))
            .chain((!story.notes.is_empty()).then_some(note_style))
            .filter(|name| !name.is_empty() && *name != pagenor_doc::NO_CHAR_STYLE)
        {
            // Referenced definitions can change without being renamed. Their override
            // masks must remain equal even when plain-base defaults hide a layered change.
            if a.char_style_attrs(name) != b.char_style_attrs(name) {
                return false;
            }
            let format = pagenor_doc::CharFormat { style: name.into(), ..Default::default() };
            let chars = a.resolve_char(&old.1, &format);
            if chars != b.resolve_char(&old.1, &format) || !reflow_composite_same(a, b, &chars) {
                return false;
            }
            if !conditions_same(&chars) {
                // Line ranges depend on layout; note markers also inject their style separately.
                if old.0.nested_line_styles.iter().any(|rule| rule.style == name)
                    || (old.0.drop_cap_lines > 1 && old.0.drop_cap_style == name)
                    || (!story.notes.is_empty() && name == note_style)
                {
                    return false;
                }
                may_change_visibility = true;
            }
        }
        while let Some(((run, format), (_, current_format))) = runs.peek() {
            if run.start > range.end {
                break;
            }
            // Equal plain-base properties do not prove equal behavior over overlays or
            // at a staged blank EOF, where the run's direct overrides are not consumed.
            if a.char_style_attrs(&format.style) != b.char_style_attrs(&current_format.style) {
                return false;
            }
            let chars = a.resolve_char(&old.1, format);
            if chars != b.resolve_char(&new.1, current_format) || !reflow_composite_same(a, b, &chars) {
                return false;
            }
            let visibility_changed = !conditions_same(&chars);
            if range.is_empty() && visibility_changed {
                return false;
            }
            may_change_visibility |= visibility_changed;
            if condition_bank_changed && run.end > range.start && run.start < range.end {
                condition_runs.push((run.start.max(range.start) - range.start..run.end.min(range.end) - range.start, *format));
            }
            if run.end > range.end {
                break;
            }
            runs.next();
        }
        if may_change_visibility && !range.is_empty() {
            let Some(paragraph) = story.text.get(range.clone()) else { return false };
            // Whole-paragraph consumers use shaping's winner plus the run's own style/overrides.
            if !compose::paragraph_conditions_same(before, after, paragraph, &old.0, &old.1, condition_runs.into_iter()) {
                return false;
            }
        }
    }
    story.tables.values().zip(current.tables.values()).all(|(old, new)| {
        old.cells.iter().zip(&new.cells).all(|(old, new)| reflow_formats_same(before, after, &old.text, &new.text, note_style, depth + 1))
    }) && story
        .notes
        .iter()
        .chain(&story.endnotes)
        .zip(current.notes.iter().chain(&current.endnotes))
        .all(|(old, new)| reflow_formats_same(before, after, &old.text, &new.text, note_style, depth + 1))
}

fn push_undo(st: &mut DocState, e: HistoryEntry) {
    Arc::make_mut(&mut st.history.undo).push(e);
    st.history.redo = Arc::default();
    if st.history.undo.len() > st.history.limit.max(1) {
        Arc::make_mut(&mut st.history.undo).discard_oldest();
    }
}

pub(crate) use push_undo as record_undo;

#[cfg(test)]
mod reflow_review8_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_idml;
#[cfg(test)]
mod tests_table;

#[cfg(test)]
mod resize_pointer_tests;

#[cfg(test)]
mod reflow_removal_tests;
