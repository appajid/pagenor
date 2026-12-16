//! Pagenor's egui frontend: an InDesign-style UI over `pagenor-engine`.
//!
//! The UI is thin: every action goes through [`DesignApp::run`], which dispatches UI commands
//! (view/window) here and everything else to the engine. Menus, shortcuts, the ⌘K palette and
//! the control channel ([`control`]) share that entry point.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod about;
pub mod ai;
pub mod appearance;
pub mod canvas;
mod canvas_ime;
pub mod chrome;
pub mod control;
pub mod credits;
pub mod cursors;
pub mod dialogs;
pub mod dock;
pub mod effects_dialog;
mod export_warnings;
mod font_discovery;
pub mod i18n;
pub mod icons;
#[cfg(not(target_arch = "wasm32"))]
mod links_worker;
pub mod menus;
mod new_document;
mod object_control;
mod page_history;
mod page_thumbnails;
mod panel_docking;
pub mod panels;
mod pdf_export_job;
mod pdf_export_names;
mod preflight_worker;
mod prefs;
pub mod recent_documents;
mod recent_previews;
pub mod render_worker;
mod rtl;
mod section_options;
mod startup;
pub mod story_editor;
pub mod taskbar;
pub mod theme;
mod theme_favorites;
pub mod title_bar;
pub mod toolbar;
pub mod widgets;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};

use pagenor_engine::{Session, SnapView, UiRequest, ViewInfo};
use pagenor_geom::{Point, Unit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use control::{ControlRequest, ControlResponse};

pub type ReadFn = Box<dyn Fn(&str) -> Result<Vec<u8>, String>>;
/// Optional native writer invoked on the PDF worker; must preserve atomic-save semantics.
pub type BackgroundWriteFn = std::sync::Arc<dyn Fn(&str, &[u8]) -> Result<(), String> + Send + Sync>;
pub type WriteFn = Box<dyn FnMut(&str, &[u8]) -> Result<(), String>>;
pub type PickFn = Box<dyn FnMut(&str) -> Option<String>>;
/// Context captured before any host file-picker or read await.
#[derive(Clone, Debug)]
pub struct ImportRequest {
    pub purpose: String,
    pub target: Option<u64>,
}
pub struct ImportedFile {
    pub request: ImportRequest,
    pub name: String,
    pub bytes: Vec<u8>,
}
/// The document and text selection that requested an asynchronous menu Paste.
/// Hosts return this opaque context with the clipboard text; stale requests are cancelled.
pub struct PasteRequest {
    target: u64,
    document: std::sync::Arc<pagenor_doc::Document>,
    selection: pagenor_doc::Selection,
    story_editor: Option<pagenor_doc::StoryId>,
    was_text: bool,
    layer: pagenor_doc::LayerId,
    parent_mode: bool,
    image_placement: Value,
}

pub type OpenAsyncFn = Box<dyn FnMut(ImportRequest)>;
pub type DownloadFn = Box<dyn FnMut(&str, &[u8])>;
pub type ClipboardTextFn = Box<dyn FnMut() -> Option<String>>;
/// Files delivered asynchronously with their original operation and document identity.
pub type Inbox = std::sync::Arc<std::sync::Mutex<Vec<ImportedFile>>>;

pub type SystemThemeFn = Box<dyn Fn(&egui::Context) -> Option<egui::Theme>>;

/// Platform services injected by the host (desktop or web).
#[derive(Default)]
pub struct Services {
    /// Native monitor bounds in current egui points, including nonzero/negative origins.
    pub monitor_bounds: Option<Box<dyn Fn(f32) -> Option<egui::Rect>>>,
    /// Select a linked source in the native file manager.
    pub reveal: Option<Box<dyn FnMut(&str) -> Result<(), String>>>,
    /// Optional desktop appearance reader (Linux portal). Native hosts otherwise use egui input.
    pub system_theme: Option<SystemThemeFn>,
    /// Open-file dialog for a purpose (`open`, `place`) → path.
    pub pick_open: Option<PickFn>,
    /// Save dialog with a suggested name → path.
    pub pick_save: Option<PickFn>,
    pub read: Option<ReadFn>,
    pub write: Option<WriteFn>,
    pub background_write: Option<BackgroundWriteFn>,
    /// Asynchronous open dialog for a purpose (`open`, `place`); the chosen file arrives later
    /// through [`Services::inbox`]. Used when `pick_open` is unset (web).
    pub open_async: Option<OpenAsyncFn>,
    /// Hand bytes to the user as a named file (browser download). When set, Save uses it
    /// instead of writing to a path.
    pub download: Option<DownloadFn>,
    /// Read plain Unicode text from the host system clipboard.
    pub clipboard_text: Option<ClipboardTextFn>,
    /// Files delivered asynchronously, drained every frame with their captured request context.
    pub inbox: Option<Inbox>,
    /// Read the host clipboard and return its text through [`DesignApp::receive_clipboard_paste`].
    /// Without a host reader, use the native integration's `RequestPaste` command.
    pub request_paste: Option<Box<dyn FnMut(PasteRequest)>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScreenMode {
    #[default]
    Normal,
    Preview,
    Bleed,
    Slug,
    Presentation,
}

/// Where the Control panel docks in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ControlBarDock {
    #[default]
    Top,
    Bottom,
}

impl ControlBarDock {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "top" => Some(Self::Top),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }
}

/// A saved workspace: which bars show and where the panels are.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedWorkspace {
    pub name: String,
    pub control_bar: bool,
    pub control_bar_dock: ControlBarDock,
    pub task_bar: bool,
    pub task_bar_pin: Option<[f32; 2]>,
    pub tools_double_column: bool,
    pub panels_double_column: bool,
    pub dock_tab: String,
    pub dock_expanded: bool,
    pub open_panel: Option<String>,
    pub floating: Vec<(String, [f32; 2])>,
    /// Custom panel membership and placement; absent in older workspace files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docking: Option<craft_ui::docking::Layout<String>>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub docking_hidden: std::collections::BTreeMap<String, craft_ui::docking::Location<String>>,
}

/// A missing on-by-default bool stays on. `bool::default` is false.
fn default_true() -> bool {
    true
}

/// A missing snap zone stays at the factory width, in screen pixels.
fn default_zone() -> f64 {
    4.0
}

/// File › Export PDF… options: the values persisted in `UiState.pdf_export` and used as the
/// dialog's defaults. Serialised as `pdfExport` with camelCase field names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PdfExportSettings {
    /// Preset (one of the five presets, or "Custom" after a manual edit).
    pub preset: String,
    /// PDF standard (`none`, `x4`, `a2b`).
    pub standard: String,
    /// Compression › Compress images (JPEG).
    pub compress_images: bool,
    /// Transparency flattener preset (`""` = none, `high`, `medium`, `low`).
    pub flatten: String,
    pub spreads: bool,
    pub bleed: bool,
    pub marks_crop: bool,
    pub marks_bleed: bool,
    pub marks_page_info: bool,
    pub marks_weight: String,
    pub marks_offset: String,
    /// File › Export PDF › Advanced › Tagged PDF.
    pub tagged: bool,
}

impl Default for PdfExportSettings {
    fn default() -> Self {
        PdfExportSettings {
            preset: "High Quality Print".into(),
            standard: "none".into(),
            compress_images: false,
            flatten: "".into(),
            spreads: false,
            bleed: true,
            marks_crop: false,
            marks_bleed: false,
            marks_page_info: false,
            marks_weight: "0.25".into(),
            marks_offset: "6".into(),
            tagged: true,
        }
    }
}

/// Persisted UI state.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UiState {
    pub last_save_folder: Option<String>,
    /// Recent local files; unsaved/open document identities last only for this session.
    pub recent_documents: recent_documents::RecentDocuments,
    /// Bounded first-page images for local recent files (not full documents).
    pub recent_thumbnails: recent_previews::SavedThumbnails,
    /// Welcome screen without closing the active document.
    #[serde(skip)]
    pub home: bool,
    pub ai: ai::WindowState,
    pub brightness: theme::Brightness,
    pub theme_favorites: crate::theme_favorites::Favorites,
    pub screen_mode: ScreenMode,
    /// Mode restored when leaving Presentation.
    pub presentation_return: ScreenMode,
    pub frame_edges: bool,
    pub rulers: bool,
    pub guides: bool,
    pub baseline_grid: bool,
    pub document_grid: bool,
    pub text_threads: bool,
    pub hidden_characters: bool,
    /// View › Structure › Show Tagged Frames.
    pub tagged_frames: bool,
    /// Edit › Menus: hidden menu items (`menu/label`), and Show Full Menus.
    pub hidden_menu_items: Vec<String>,
    pub show_full_menus: bool,
    /// Scripts panel: saved scripts (name, text).
    pub scripts: Vec<(String, String)>,
    /// View › Structure › Show Tag Markers.
    pub tag_markers: bool,
    /// View › Flattener Preview: objects that involve transparency highlighted in red.
    #[serde(skip)]
    pub flattener_preview: bool,
    /// Tab / Shift+Tab: 1 = every panel hidden, 2 = all but the Tools panel (0 = shown).
    pub hidden_panels: u8,
    /// "Don't show again" in the warning before deleting pages that contain objects.
    pub skip_delete_pages_warning: bool,
    pub pages_parents_height: Option<[f32; 2]>,
    pub pages_panel: panels::pages::PanelOptions,
    #[serde(skip)]
    pub(crate) page_selections: std::collections::BTreeMap<u64, panels::pages::PageSelection>,
    pub icon_groups: Option<Vec<Vec<String>>>,
    pub page_edit: Option<(u64, usize)>,
    /// Edit › Color Settings (re-applied at start).
    pub color_settings: Option<pagenor_color::cms::ColorSettings>,
    /// View › Proof Colors and View › Proof Setup.
    pub proof_colors: bool,
    pub proof_setup: pagenor_color::cms::ProofSetup,
    /// Edit › Spelling › Dynamic Spelling: misspelled words underlined on the canvas.
    pub dynamic_spelling: bool,
    /// Persisted application-wide live background checking preference.
    #[serde(default = "default_true")]
    pub live_preflight: bool,
    /// Preferences › Story Editor Display: text size (points).
    pub story_editor_size: f32,
    /// Edit › Interface Language: supported codes are listed in `i18n::LANGUAGES`.
    pub color_picker_component: String,
    pub language: String,
    /// Edit › Transparency Flattener Presets: "" (none), "high", "medium" or "low" for PDF export.
    pub flattener: String,
    /// File › Export PDF… options (persisted; see `PdfExportSettings`).
    pub pdf_export: PdfExportSettings,
    /// The Preview checkbox of Paragraph/Character Style Options, remembered between openings.
    pub style_preview: bool,
    /// View › Separations Preview: a process plate (0–3) and/or an ink limit (total, 0–4).
    #[serde(skip)]
    pub separation: Option<u8>,
    #[serde(skip)]
    pub ink_limit: Option<f32>,
    /// View › Display Performance.
    pub display_quality: pagenor_render::DisplayQuality,
    /// Preferences › Interface › UI scaling (1 = 100%).
    pub ui_scale: f32,
    /// Preferences › Appearance of Black: 100% K on screen as rich black.
    pub rich_black: bool,
    /// View › Overprint Preview.
    pub overprint_preview: bool,
    /// Edit › Keyboard Shortcuts: command id → shortcut ("" = none), over the defaults.
    pub shortcuts: std::collections::BTreeMap<String, String>,
    pub control_bar: bool,
    pub control_bar_dock: ControlBarDock,
    pub tools_double_column: bool,
    pub panels_double_column: bool,
    /// Expanded right-dock panel group tab.
    pub dock_tab: String,
    /// Panel opened from the collapsed icon column (flyout).
    pub open_panel: Option<String>,
    /// Panels torn off the dock into their own floating windows: (panel id, top-left position).
    pub floating: Vec<(String, [f32; 2])>,
    /// Shared panel layout after the user customizes the legacy dock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docking: Option<craft_ui::docking::Layout<String>>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub docking_hidden: std::collections::BTreeMap<String, craft_ui::docking::Location<String>>,
    /// Invalidates in-flight gestures when a workspace is replaced.
    #[serde(skip)]
    pub docking_generation: u64,
    /// One-frame reveal request; z-order is never persisted.
    #[serde(skip)]
    pub docking_raise: Option<String>,
    /// Last explicitly revealed customized panel, for the legacy closePanel control.
    #[serde(skip)]
    pub docking_opened: Option<String>,
    pub dock_expanded: bool,
    pub units: Unit,
    pub workspace: String,
    /// Window › Workspace › New Workspace: saved panel arrangements.
    pub custom_workspaces: Vec<SavedWorkspace>,
    /// Font menu sample choice and size.
    pub font_sample: String,
    pub font_preview_size: u8,
    /// File › New › Document: the units of the last print document made, which the window and its
    /// built-in print presets show next time (`None`: each preset's own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_document_units: Option<Unit>,
    /// File › New › Document › Recent: the settings of the last documents made, newest first.
    pub recent_new_documents: Vec<pagenor_doc::build::NewDocument>,
    /// Transform reference point (0..8, row-major; 0 = top-left).
    pub ref_point: u8,
    /// Align To target (`selection`, `keyObject`, `margins`, `page`, `spread`).
    pub align_to: String,
    /// Properties > Text Style tab: 0 = Paragraph Styles, 1 = Character Styles.
    pub text_style_tab: u8,
    pub guides_locked: bool,
    pub smart_guides: bool,
    #[serde(default = "default_true")]
    pub snap_to_guides: bool,
    pub snap_to_document_grid: bool,
    #[serde(default = "default_true")]
    pub align_edges: bool,
    #[serde(default = "default_true")]
    pub align_centers: bool,
    #[serde(default = "default_true")]
    pub smart_dimensions: bool,
    #[serde(default = "default_true")]
    pub smart_spacing: bool,
    #[serde(default = "default_zone")]
    pub snap_zone: f64,
    /// Tools panel: Formatting Affects Text (J): with text frames selected, colour edits go to
    /// their text instead of the frames.
    pub formatting_affects_text: bool,
    /// Window > Contextual Task Bar.
    pub task_bar: bool,
    /// Where the Contextual Task Bar is pinned: its top-left, in points from the canvas's top-left
    /// (`None`: it follows the selection).
    pub task_bar_pin: Option<[f32; 2]>,
    /// Where the Contextual Task Bar was last shown, like [`Self::task_bar_pin`].
    #[serde(skip)]
    pub task_bar_at: Option<[f32; 2]>,
    /// Help › About Pagenor is open.
    pub about: bool,
    /// The About window's tab: 0 About, 1 Contributors, 2 Models (`about::ABOUT_TABS`).
    #[serde(skip)]
    pub about_tab: u8,
    /// URLs to open in the browser on the next frame (Help links, About, start screen).
    pub pending_urls: Vec<String>,
    #[serde(skip)]
    pub status: String,
    #[serde(skip)]
    pub dialog: Option<dialogs::Dialog>,
    #[serde(skip)]
    pub palette: Option<String>,
    #[serde(skip)]
    pub flyout: Option<usize>,
    /// Type › Tabs: the selected stop and where the panel sits.
    #[serde(skip)]
    pub tabs_panel: panels::tabs::PanelState,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            last_save_folder: None,            recent_documents: Default::default(),
            recent_thumbnails: Default::default(),
            home: false,
            ai: ai::WindowState::default(),
            brightness: theme::Brightness::MediumDark,
            theme_favorites: Default::default(),
            screen_mode: ScreenMode::Normal,
            presentation_return: ScreenMode::Normal,
            frame_edges: true,
            rulers: true,
            guides: true,
            baseline_grid: false,
            document_grid: false,
            text_threads: false,
            hidden_characters: false,
            tagged_frames: false,
            hidden_menu_items: Vec::new(),
            show_full_menus: false,
            story_editor_size: 14.0,
            scripts: vec![
                ("Number the pages".into(), "# A page-number frame at the bottom of the current page.\nframe.create {\"rect\": [288, 740, 324, 760], \"content\": \"text\", \"text\": \"\"}\ntext.select {\"story\": \"$0.story\", \"anchor\": 0, \"focus\": 0}\ntext.insert {\"text\": \"\\ue000\", \"raw\": true}".into()),
                ("Two-column grid".into(), "# Four text frames in a 2 × 2 grid.\nframe.grid {\"rect\": [36, 36, 576, 756], \"cols\": 2, \"rows\": 2, \"gutter\": 12}".into()),
            ],
            tag_markers: false,
            flattener_preview: false,
            hidden_panels: 0,
            skip_delete_pages_warning: false,
            pages_parents_height: None,
            pages_panel: Default::default(),
            page_selections: Default::default(),
            icon_groups: None,
            page_edit: None,
            color_settings: None,
            proof_colors: false,
            proof_setup: Default::default(),
            dynamic_spelling: false,
            live_preflight: true,
            color_picker_component: "r".into(),
            language: String::new(),
            flattener: String::new(),
            pdf_export: PdfExportSettings::default(),
            style_preview: false,
            separation: None,
            ink_limit: None,
            display_quality: pagenor_render::DisplayQuality::High,
            ui_scale: 1.0,
            rich_black: false,
            overprint_preview: false,
            shortcuts: Default::default(),
            control_bar: false,
            control_bar_dock: ControlBarDock::Top,
            tools_double_column: false,
            panels_double_column: false,
            dock_tab: "properties".into(),
            open_panel: None,
            floating: Vec::new(),
            docking: None,
            docking_hidden: Default::default(),
            docking_generation: 0,
            docking_raise: None,
            docking_opened: None,
            dock_expanded: true,
            units: Unit::Picas,
            workspace: "Essentials".into(),
            custom_workspaces: Vec::new(),
            font_sample: "selected".into(),
            font_preview_size: 1,
            new_document_units: None,
            recent_new_documents: Vec::new(),
            ref_point: 0,
            align_to: "selection".into(),
            text_style_tab: 0,
            guides_locked: false,
            smart_guides: true,
            snap_to_guides: true,
            snap_to_document_grid: false,
            align_edges: true,
            align_centers: true,
            smart_dimensions: true,
            smart_spacing: true,
            snap_zone: 4.0,
            formatting_affects_text: false,
            task_bar: true,
            task_bar_pin: None,
            task_bar_at: None,
            about: false,
            about_tab: 0,
            pending_urls: Vec::new(),
            status: String::new(),
            dialog: None,
            palette: None,
            flyout: None,
            tabs_panel: Default::default(),
        }
    }
}

impl UiState {
    /// Copies the live view switches into the snap engine's view.
    pub fn snap_view(&self) -> SnapView {
        SnapView {
            snap_to_guides: self.snap_to_guides,
            snap_to_document_grid: self.snap_to_document_grid,
            show_guides: self.guides,
            smart_guides: self.smart_guides,
            align_edges: self.align_edges,
            align_centers: self.align_centers,
            smart_dimensions: self.smart_dimensions,
            smart_spacing: self.smart_spacing,
            zone_px: self.snap_zone,
        }
    }
}

/// Per-document view: zoom (screen points per document point) and the canvas point at the
/// top-left of the canvas area.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct View {
    pub zoom: f64,
    pub origin: Point,
    pub fitted: bool,
    /// View › Rotate Spread: quarter turns clockwise (0–3).
    pub rotation: u8,
    /// Custom ruler zero point (canvas space), dragged from the ruler corner crosshair.
    /// `None` means the default: the current spread's first page's top-left corner.
    pub ruler_origin: Option<Point>,
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 0.5, origin: Point::new(-100.0, -100.0), fitted: false, rotation: 0, ruler_origin: None }
    }
}

/// What the canvas texture currently shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub images: u64,
    /// (doc uid, doc pointer, revision, preview).
    pub doc: (u64, u64, u64, bool),
    /// Canvas point at the texture's top-left, zoom, and texture size in screen points.
    pub origin: Point,
    pub zoom: f64,
    pub size: (f32, f32),
}

impl CanvasCache {
    pub fn new() -> Self {
        let mut renderer = pagenor_render::Renderer::new();
        renderer.threads = pagenor_render::default_threads();
        CanvasCache {
            renderer,
            texture: None,
            shown: None,
            pending: None,
            token: 0,
            #[cfg(not(target_arch = "wasm32"))]
            worker: None,
            worker_started: false,
            last_ms: 0.0,
            shown_doc: None,
            pending_doc: None,
            patcher: pagenor_render::Renderer::new(),
            patches: 0,
        }
    }
}

impl Default for CanvasCache {
    fn default() -> Self {
        Self::new()
    }
}

pub struct CanvasCache {
    pub renderer: pagenor_render::Renderer,
    pub texture: Option<egui::TextureHandle>,
    pub shown: Option<Shown>,
    /// The request in flight on the worker.
    pub pending: Option<(u64, Shown)>,
    pub token: u64,
    #[cfg(not(target_arch = "wasm32"))]
    pub worker: Option<render_worker::Worker>,
    pub worker_started: bool,
    pub last_ms: f64,
    /// The document the texture shows (to repaint only what an edit changed).
    pub shown_doc: Option<std::sync::Arc<pagenor_doc::Document>>,
    /// Document of the request in flight.
    pub pending_doc: Option<std::sync::Arc<pagenor_doc::Document>>,
    /// Renders damaged regions (its own context: region sizes vary).
    pub patcher: pagenor_render::Renderer,
    /// Partial repaints / full renders since start (perf readout).
    pub patches: u64,
}

#[derive(Default, Clone, Copy, Debug, Serialize)]
pub struct Perf {
    pub frame_ms: f64,
    pub render_ms: f64,
    pub fps: f64,
}

mod file_dialogs;

pub struct DesignApp {
    #[cfg(not(target_arch = "wasm32"))]
    file_dialogs: file_dialogs::Dialogs,
    #[cfg(not(target_arch = "wasm32"))]
    asked: Vec<file_dialogs::AskKey>,
    #[cfg(not(target_arch = "wasm32"))]
    held_answers: Vec<file_dialogs::Held>,
    #[cfg(not(target_arch = "wasm32"))]
    dialog_wake: std::sync::Arc<std::sync::OnceLock<egui::Context>>,
    canvas_ime: canvas_ime::Composition,
    recent_previews: recent_previews::Previews,
    pending_pdf: Option<ImportedFile>,
    pdf_export_job: pdf_export_job::State,
    output_preview: output_preview::State,
    pdf_export_names: pdf_export_names::Names,
    pub ai: ai::Assistant,
    pub session: Session,
    pub ui: UiState,
    pub services: Services,
    pub views: HashMap<u64, View>,
    pub(crate) page_histories: HashMap<u64, page_history::PageHistory>,
    pub(crate) replaying_page_history: bool,
    pub(crate) page_thumbnails: page_thumbnails::Thumbnails,
    pub(crate) preflight: preflight_worker::State,
    /// The canvas cache and rect of the pane in `pane` (the other pane's are in `other_pane`).
    pub canvas: CanvasCache,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) links_worker: links_worker::State,
    pub canvas_rect: Option<egui::Rect>,
    /// Window › Arrange › Split Window: two views of the document side by side.
    pub split: bool,
    /// Window › Arrange › New Window: the second view in its own window (pane 1).
    pub second_window: bool,
    second_window_place: Option<second_window::Placement>,
    /// The current pane (0 or 1): views, cache and rect refer to it.
    pub pane: u8,
    /// The pane last clicked (menu zoom and scroll go there).
    pub focus_pane: u8,
    pub other_pane: Option<(CanvasCache, Option<egui::Rect>)>,
    /// Power Zoom in progress: the zoom to return to and the canvas point it will centre on.
    pub power_zoom: Option<(f64, pagenor_geom::Point)>,
    /// The persisted colour settings have been applied this session.
    pub color_applied: bool,
    pub perf: Perf,
    pub synthetic: Vec<egui::Event>,
    /// Physical modifiers restored after scripted pointer gestures.
    native_modifiers: egui::Modifiers,
    /// Latest successful Copy/Cut output, delivered through the shared egui frame.
    pending_clipboard_text: Option<String>,
    /// A user menu Paste waits for the integration to return an actual clipboard payload.
    pending_clipboard_paste: Option<PasteRequest>,
    /// Story open in the Story Editor.
    pub story_editor: Option<pagenor_doc::StoryId>,
    control_rx: Option<Receiver<ControlRequest>>,
    pending_shots: Vec<(u64, Option<String>, Sender<ControlResponse>, f64)>,
    queued_shots: Vec<(u64, f64, u32)>,
    shot_token: u64,
    styled: bool,
    /// The interface language the UI fonts were installed for (it orders the CJK fallbacks).
    fonts_lang: String,
    ui_font_generation: Option<u64>,
    pub restyle: bool,
    /// Resolved interface palette; never serialized over the saved choice.
    resolved_brightness: Option<theme::Brightness>,
    fonts_ready: bool,
    /// Text copied through any command route, awaiting the host's egui output pass.
    /// Transient desktop launch artwork; never persisted with preferences/documents.
    startup_splash: Option<startup::Splash>,
    font_generation: u64,
    font_catalogued: bool,
    pub integrated_titlebar: bool,
    /// The desktop host requests custom Windows caption controls.
    pub custom_titlebar: bool,
    pub(crate) window_maximized: bool,
    window_fitted: bool,
    pending_window_commands: Vec<egui::ViewportCommand>,
    /// The host installed a native menu bar (macOS): don't draw menus in the window.
    pub native_menu: bool,
    /// Shortcuts the native menu handles (skip them in the egui shortcut handler).
    pub native_shortcuts: std::collections::HashSet<String>,
    last_time: f64,
    /// Last automatic recovery attempt (seconds, egui time), including failed attempts.
    pub last_recovery: f64,
    pub cursors: cursors::Images,
    #[cfg(not(target_arch = "wasm32"))]
    recovery_failed: bool,
    #[cfg(not(target_arch = "wasm32"))]
    quit_requested: bool,
    #[cfg(not(target_arch = "wasm32"))]
    quit_confirming: bool,
    #[cfg(not(target_arch = "wasm32"))]
    closing: bool,
    #[cfg(not(target_arch = "wasm32"))]
    window_close_frame: Option<u64>,
}

impl DesignApp {
    pub fn new(session: Session, services: Services) -> Self {
        // The font menus and the first file opened need the installed fonts: catalog them now.
        pagenor_fonts::FontDb::global().scan_in_background();
        #[cfg(not(target_arch = "wasm32"))]
        let dialog_wake = std::sync::Arc::new(std::sync::OnceLock::new());
        DesignApp {
            #[cfg(not(target_arch = "wasm32"))]
            file_dialogs: file_dialogs::new_dialogs(dialog_wake.clone()),
            #[cfg(not(target_arch = "wasm32"))]
            asked: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            held_answers: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            dialog_wake,
            canvas_ime: Default::default(),
            recent_previews: Default::default(),
            pending_pdf: None,
            pdf_export_job: Default::default(),
            output_preview: Default::default(),
            pdf_export_names: Default::default(),
            ai: ai::Assistant::default(),
            session,
            ui: UiState::default(),
            services,
            views: HashMap::new(),
            page_histories: HashMap::new(),
            replaying_page_history: false,
            page_thumbnails: page_thumbnails::Thumbnails::default(),
            preflight: preflight_worker::State::default(),
            canvas: CanvasCache::new(),
            #[cfg(not(target_arch = "wasm32"))]
            links_worker: links_worker::State::default(),
            canvas_rect: None,
            split: false,
            second_window: false,
            second_window_place: None,
            pane: 0,
            focus_pane: 0,
            other_pane: None,
            power_zoom: None,
            color_applied: false,
            perf: Perf::default(),
            synthetic: vec![],
            native_modifiers: egui::Modifiers::NONE,
            pending_clipboard_text: None,
            pending_clipboard_paste: None,
            story_editor: None,
            control_rx: None,
            pending_shots: vec![],
            queued_shots: vec![],
            shot_token: 0,
            styled: false,
            fonts_lang: String::new(),
            ui_font_generation: None,
            restyle: false,
            resolved_brightness: None,
            fonts_ready: false,
            startup_splash: None,
            font_generation: 0,
            font_catalogued: false,
            integrated_titlebar: false,
            custom_titlebar: false,
            window_maximized: false,
            window_fitted: false,
            pending_window_commands: Vec::new(),
            native_menu: false,
            native_shortcuts: Default::default(),
            last_time: 0.0,
            last_recovery: 0.0,
            cursors: cursors::Images::default(),
            #[cfg(not(target_arch = "wasm32"))]
            recovery_failed: false,
            #[cfg(not(target_arch = "wasm32"))]
            quit_requested: false,
            #[cfg(not(target_arch = "wasm32"))]
            quit_confirming: false,
            #[cfg(not(target_arch = "wasm32"))]
            closing: false,
            #[cfg(not(target_arch = "wasm32"))]
            window_close_frame: None,
        }
    }

    pub fn with_control(mut self, rx: Receiver<ControlRequest>) -> Self {
        self.control_rx = Some(rx);
        self
    }

    /// Show the supplied artwork briefly on launch, even when opening/restoring
    /// documents. Desktop hosts opt in; the web keeps its existing loader.
    pub fn with_startup_splash(mut self) -> Self {
        self.startup_splash = Some(startup::Splash::default());
        self
    }

    /// The view key of the active document in the current pane.
    fn view_key(&self) -> Option<u64> {
        let st = self.session.active()?;
        let uid = st.uid ^ if st.editing_parents { 1 << 62 } else { 0 };
        Some(if self.pane == 1 { uid ^ (1 << 63) } else { uid })
    }
    pub fn view(&self) -> Option<&View> {
        self.views.get(&self.view_key()?)
    }
    pub fn view_mut(&mut self) -> Option<&mut View> {
        let k = self.view_key()?;
        Some(self.views.entry(k).or_default())
    }
    /// Make `pane` current: its canvas cache and rect move in.
    pub fn switch_pane(&mut self, pane: u8) {
        if pane == self.pane {
            return;
        }
        let (c, r) = self.other_pane.take().unwrap_or_default();
        let old = (std::mem::replace(&mut self.canvas, c), std::mem::replace(&mut self.canvas_rect, r));
        self.other_pane = Some(old);
        self.pane = pane;
    }
    pub fn view_info(&self) -> ViewInfo {
        ViewInfo {
            zoom: self.view().map(|v| v.zoom).unwrap_or(1.0),
            snap: self.ui.snap_view(),
            unit: self.session.active().map_or(self.ui.units, |st| st.doc.settings.horizontal_units),
        }
    }

    pub fn status(&mut self, s: impl Into<String>) {
        self.ui.status = s.into();
    }

    /// THE entry point for every action (menus, shortcuts, palette, panels, control channel).
    pub fn run(&mut self, id: &str, params: Value) -> Result<Value, String> {
        if matches!(
            id,
            "file.new"
                | "file.newCover"
                | "file.newSample"
                | "file.activate"
                | "file.close"
                | "file.open"
                | "file.openIdml"
                | "file.openBytes"
                | "file.recovery.open"
        ) && self
            .ui
            .dialog
            .as_ref()
            .is_some_and(|d| d.id == crate::effects_dialog::ID || matches!(d.id.as_str(), "paragraphStyleOptions" | "characterStyleOptions"))
            && let Some(mut dialog) = self.ui.dialog.take()
        {
            if dialog.id == crate::effects_dialog::ID {
                crate::effects_dialog::suspend(self, &mut dialog);
            } else {
                dialogs::suspend_style_preview(self, &mut dialog);
            }
            self.ui.dialog = Some(dialog);
        }
        // Pagenor external clipboard bridge. Native menus/accelerators can invoke Paste
        // without an egui Paste event, so fetch Unicode text from the host in that case.
        let mut params = params;
        if matches!(id, "edit.paste" | "edit.pasteWithoutFormatting")
            && params.get("text").is_none()
            // A Copy followed by Paste in the same command batch precedes platform output.
            && let Some(text) = self.pending_clipboard_text.clone().or_else(|| self.services.clipboard_text.as_mut().and_then(|read| read()))
        {
            if let Some(obj) = params.as_object_mut() {
                obj.insert("text".into(), Value::String(text));
            } else {
                params = json!({"text": text});
            }
        }

        if ai::busy(self)
            && matches!(id, "ai.suggestion.accept" | "ai.suggestion.acceptAll" | "ai.suggestion.reject" | "ai.records.clear" | "ai.chat.clear")
        {
            return Err("Stop the current AI task first.".into());
        }
        if let Some(r) = menus::run_ui(self, id, &params) {
            return r;
        }
        // Copied objects paste on the spread in view.
        if matches!(id, "edit.paste" | "edit.pasteInPlace")
            && let Some(spread) = canvas::current_spread(self)
            && let Some(p) = params.as_object_mut()
        {
            p.entry("spread").or_insert(json!(spread));
        }
        // Layout dialogs operate on the master in view while editing masters.
        if self.session.active().is_some_and(|st| st.editing_parents)
            && let Some(pagenor_doc::SpreadRef::Parent(index)) = canvas::current_spread(self)
            && let Some(p) = params.as_object_mut()
        {
            if matches!(id, "layout.createGuides" | "guide.deleteAll") {
                p.entry("spread").or_insert(json!({"kind":"parent", "index":index}));
            }
            if id == "layout.marginsAndColumns"
                && let Some(prefix) =
                    self.session.active().and_then(|st| st.doc.parents.get(index)).and_then(|sp| sp.parent.as_ref()).map(|p| p.prefix.clone())
            {
                p.entry("parent").or_insert(json!(prefix));
                if let Some((_, pi)) = canvas::current_master_page(self)
                    && let Some(side) = self.session.active().and_then(|st| st.doc.parents.get(index)).and_then(|sp| sp.pages.get(pi)).map(|p| p.side)
                {
                    p.entry("side").or_insert(json!(side));
                }
            }
        }
        let typing = self.session.active().is_some_and(|d| d.selection.text.is_some()) || self.story_editor.is_some();
        let (id, params) = match params.get("text").and_then(Value::as_str) {
            Some(text) if id == "edit.paste" && !typing && pagenor_engine::cmd::is_svg_markup(text) => {
                let mut p = json!({"svg":text});
                for key in ["spread", "at"] {
                    if let Some(v) = params.get(key) {
                        p[key] = v.clone();
                    }
                }
                if p.get("at").is_none()
                    && let Some(rect) = self.canvas_rect
                    && let Some(view) = self.view()
                {
                    let at = crate::canvas::Xf::new(rect, view).to_canvas(rect.center());
                    if let Some((spread, at)) = self.session.layout().spread_at(at) {
                        p["spread"] = json!(spread);
                        p["at"] = json!([at.x, at.y]);
                    }
                }
                ("edit.pasteSvg", p)
            }
            _ => (id, params),
        };
        let pdf_source = self.session.active().map(|st| st.uid);
        let r = self.session.execute(id, &params).map_err(|e| e.to_string());
        if id == "file.exportPdf"
            && let (Some(uid), Ok(result)) = (pdf_source, &r)
            && let Some(path) = result.get("path").and_then(Value::as_str)
        {
            pdf_export_names::remember(self, uid, path);
        }
        self.after_engine();
        if r.is_ok() && matches!(id, "file.open" | "file.openBytes" | "file.openIdml" | "file.save" | "file.saveAs" | "file.revert") {
            pdf_export_names::settle_source(self);
        }
        if id == "find.next" && r.as_ref().is_ok_and(|v| !v.is_null()) {
            self.show_found_text();
        } else if id == "links.goTo"
            && r.is_ok()
            && let Some(item) = self.session.active().and_then(|st| st.selection.items.first().copied())
        {
            canvas::go_to_item(self, item);
        }
        if r.is_ok() {
            if id == "file.close" && self.session.active().is_none() {
                self.ui.home = true;
            }
            if matches!(
                id,
                "file.new"
                    | "file.newCover"
                    | "file.newSample"
                    | "file.open"
                    | "file.openIdml"
                    | "file.openBytes"
                    | "file.activate"
                    | "file.recovery.open"
            ) {
                self.ui.home = false;
                if id == "file.recovery.open" {
                    self.sync_recent_documents();
                }
                if let Some(doc) = self.session.active() {
                    self.ui.recent_documents.remember(doc, params.get("path").and_then(Value::as_str));
                }
            } else if matches!(id, "file.save" | "file.saveAs")
                && let Some(doc) = self.session.active()
            {
                self.ui.recent_documents.remember(doc, None);
            }
        }
        if r.is_ok() && matches!(id, "file.close" | "file.revert") {
            self.page_thumbnails.retain_documents(self.session.documents().iter().map(|st| st.uid));
        }
        if r.is_ok() && matches!(id, "file.open" | "file.openIdml" | "file.openBytes") {
            if self.ui.dialog.as_ref().is_some_and(|d| d.id == "findFont") {
                self.ui.dialog = None;
            }
            match self.session.execute("font.list", &json!({})) {
                Ok(fonts) if fonts.as_array().is_some_and(|fonts| fonts.iter().any(|f| f["missing"] == true || f["styleMissing"] == true)) => {
                    self.ui.dialog = Some(dialogs::Dialog::new("findFont", json!({"_fonts": fonts, "onOpen": true})));
                }
                Err(e) => self.status(e.to_string()),
                _ => {}
            }
        }
        if let Ok(result) = &r
            && matches!(id, "file.open" | "file.openIdml" | "file.openBytes")
        {
            let warnings: Vec<_> = result["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|w| !w.is_empty()).collect();
            let general: Vec<_> =
                result["importWarnings"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|w| !w.is_empty()).collect();
            if !warnings.is_empty() || !general.is_empty() {
                let message = warnings.iter().chain(&general).copied().collect::<Vec<_>>().join("\n");
                self.status(&message);
                let items = result["warningItems"].as_array();
                let lines: Vec<_> = warnings
                    .iter()
                    .enumerate()
                    .map(|(i, w)| json!({"text":w,"item":items.and_then(|a|a.get(i)).cloned().unwrap_or(Value::Null)}))
                    .chain(general.iter().map(|w| json!({"text":w,"item":null})))
                    .collect();
                if let Some(dialog) = self.ui.dialog.as_mut() {
                    dialog.fields.insert("importWarnings".into(), json!(message));
                } else {
                    self.ui.dialog = Some(dialogs::Dialog::new(
                        "alert",
                        json!({"title":"Import Warnings","message":message,"lines":lines,"documentUid":self.session.active().map(|d|d.uid)}),
                    ));
                }
            }
        }
        if r.is_ok()
            && matches!(id, "font.replace" | "edit.undo" | "edit.redo" | "font.rescan")
            && let Some(dialog) = self.ui.dialog.as_mut().filter(|d| d.id == "findFont")
        {
            dialog.fields.remove("_fonts");
            dialog.fields.remove("_fontKey");
        }
        if matches!(id, "edit.copy" | "edit.cut")
            && let Ok(result) = &r
            && let Some(text) = result.get("clipboardText").and_then(Value::as_str).or_else(|| result.get("text").and_then(Value::as_str))
        {
            self.pending_clipboard_text = Some(text.to_string());
        }
        if let Err(e) = &r {
            self.status(e.clone());
            if matches!(id, "file.save" | "file.saveAs" | "file.saveACopy" | "file.exportIdml") {
                self.ui.dialog = Some(dialogs::Dialog::new(
                    "alert",
                    json!({
                        "title":if id == "file.exportIdml" { "Can't Export the File" } else { "Can't Save the File" }, "message":e,
                        "file":params.get("path").and_then(Value::as_str)
                        .and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned())
                            .or_else(|| self.session.active().map(|d| d.title())).unwrap_or_default()
                    }),
                ));
            }
        } else if matches!(id, "file.save" | "file.saveAs" | "file.saveACopy") {
            self.ui.status.clear();
        } else if id == "font.rescan"
            && let Ok(report) = &r
        {
            self.status(format!("Font scan complete: {} families, {} faces", report["families"], report["faces"]));
        }
        r
    }

    fn image_paste_placement(&self) -> Value {
        let fallback = if self.session.active().is_some_and(|st| st.editing_parents) {
            pagenor_doc::SpreadRef::Parent(0)
        } else {
            pagenor_doc::SpreadRef::Doc(0)
        };
        let (spread, page) = crate::canvas::current_spread_page(self).unwrap_or((fallback, 0));
        let center = self.session.active().and_then(|st| st.doc.spread(spread)).and_then(|sp| sp.pages.get(page)).map(|pg| pg.bounds().center());
        match center {
            Some(c) => json!({"spread":spread,"at":[c.x,c.y]}),
            None => json!({"spread":spread}),
        }
    }

    fn queue_clipboard_paste(&mut self) {
        let was_text = self.session.wants_text();
        let image_placement = self.image_paste_placement();
        self.pending_clipboard_paste = self.session.active().map(|state| PasteRequest {
            target: state.uid,
            document: state.doc.clone(),
            selection: state.selection.clone(),
            story_editor: self.story_editor,
            was_text,
            layer: state.active_layer,
            parent_mode: state.editing_parents,
            image_placement,
        });
    }

    fn paste_target_matches(&mut self, ctx: &egui::Context, request: &PasteRequest) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.closing {
            return false;
        }
        self.session.wants_text() == request.was_text
            && !ctx.text_edit_focused()
            && self.ui.dialog.is_none()
            && self.story_editor == request.story_editor
            && self.session.active().is_some_and(|state| {
                state.uid == request.target
                    && state.editing_parents == request.parent_mode
                    && state.active_layer == request.layer
                    && std::sync::Arc::ptr_eq(&state.doc, &request.document)
                    && state.selection == request.selection
            })
    }

    /// Complete a host clipboard read only while its original editing context is current.
    /// Apply immediately so later input cannot route a delayed paste event to another target.
    pub fn receive_clipboard_paste(&mut self, ctx: &egui::Context, request: PasteRequest, text: String) -> bool {
        if !self.paste_target_matches(ctx, &request) {
            return false;
        }
        if !request.was_text && !self.session.matches_object_clipboard(&text) {
            if pagenor_engine::cmd::is_svg_markup(&text) {
                let mut params = request.image_placement;
                params["svg"] = json!(text);
                return self.run("edit.pasteSvg", params).is_ok();
            }
            self.status("The clipboard contains no image or Pagenor objects to paste.");
            return false;
        }
        self.run("edit.paste", json!({"text": text})).is_ok()
    }

    /// Deliver a native image only to the exact document and selection that requested it.
    pub fn receive_clipboard_image(&mut self, ctx: &egui::Context, request: PasteRequest, name: &str, bytes: &[u8]) -> bool {
        if !self.paste_target_matches(ctx, &request) {
            return false;
        }
        let mut params = request.image_placement;
        params["base64"] = json!(pagenor_engine::cmd::base64_encode(bytes));
        params["name"] = json!(name);
        self.run("edit.pasteImage", params).is_ok()
    }

    // Called only at frame start, before publishing any queued Copy/Cut. A menu request
    // made during a frame is read on the next frame, after that frame's writes were delivered.
    fn flush_clipboard_request(&mut self, ctx: &egui::Context) {
        if self.pending_clipboard_text.is_none()
            && let Some(request) = self.pending_clipboard_paste.take()
        {
            if !self.paste_target_matches(ctx, &request) {
                return;
            }
            if let Some(request_paste) = &mut self.services.request_paste {
                request_paste(request);
            } else if let Some(text) = self.services.clipboard_text.as_mut().and_then(|read| read()) {
                self.receive_clipboard_paste(ctx, request, text);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
        }
    }

    fn flush_clipboard_output(&mut self, ctx: &egui::Context) {
        if let Some(text) = self.pending_clipboard_text.take() {
            ctx.copy_text(text);
        }
        if self.pending_clipboard_paste.is_some() {
            ctx.request_repaint();
        }
    }

    /// Handle requests produced by tools/commands (dialogs, view changes, file pickers).
    /// Scroll to the frame Find Next found its text in. A match on a parent page turns parent
    /// editing on, one on a document page turns it off; the found text stays selected for Change
    /// and the search keeps its place.
    fn show_found_text(&mut self) {
        let Some(st) = self.session.active() else { return };
        let Some(frame) = st.selection.text.and_then(|t| t.frame) else { return };
        let on_parent = st.doc.find(frame).is_some_and(|l| matches!(l.spread, pagenor_doc::SpreadRef::Parent(_)));
        if st.editing_parents != on_parent {
            if let Err(e) = self.session.edit_parents_keeping_find(on_parent) {
                self.status(e.to_string());
            }
            self.after_engine();
        }
        canvas::go_to_item(self, frame);
    }

    pub fn after_engine(&mut self) {
        pdf_export_names::retain_open(self);
        let reqs = std::mem::take(&mut self.session.ui_requests);
        for r in reqs {
            match r {
                UiRequest::Dialog { id, params } if id == "colorTheme" => dialogs::open_color_theme(self, params),
                UiRequest::Dialog { id, params } => {
                    self.ui.dialog = Some(if id == "textFrameOptions" {
                        dialogs::text_frame_options_dialog(self, params)
                    } else if id == "frameSize" {
                        dialogs::frame_size_dialog(self, params)
                    } else {
                        dialogs::Dialog::new(&id, params)
                    });
                }
                UiRequest::View { params } => canvas::apply_view_request(self, &params),
                UiRequest::Pick { purpose, params } => {
                    let _ = params;
                    let _ = self.pick_and_open(&purpose);
                }
            }
        }
        // New documents get a fitted view.
        if let Some(key) = self.view_key() {
            self.views.entry(key).or_default();
        }
    }

    /// Ask the host for a file to open (`open`) or place (`place`). Synchronous pickers run the
    /// command right away; asynchronous ones (web) deliver the file through the inbox.
    pub fn pick_and_open(&mut self, purpose: &str) -> Result<Value, String> {
        let target = self.session.active().map(|d| d.uid);
        let cmd = if purpose == "place" { "file.place" } else { "file.open" };
        if let Some(pick) = self.services.pick_open.as_mut() {
            return match pick(purpose) {
                // Image Import Options: a multi-page PDF asks which page.
                Some(path) if purpose == "place" && path.to_ascii_lowercase().ends_with(".pdf") => {
                    let pages = self.services.read.as_mut().and_then(|r| r(&path).ok()).and_then(|b| pagenor_render::pdf_page_count(&b)).unwrap_or(1);
                    if pages > 1 {
                        self.ui.dialog =
                            Some(dialogs::Dialog::new("pdfImport", json!({"path": path, "page": "1", "pages": pages, "target": target})));
                        Ok(Value::Null)
                    } else {
                        self.open_file(cmd, json!({"path": path}))
                    }
                }
                Some(path) => self.open_file(cmd, json!({"path": path})),
                None => Ok(Value::Null),
            };
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.services.open_async.is_none() {
            if purpose == "place" {
                return self.ask_open_many(purpose, file_dialogs::Bound::Document, |app, paths| app.place_paths(paths));
            }
            return self.ask_open(purpose, file_dialogs::Bound::App, move |app, path| app.open_file(cmd, json!({"path":path})));
        }
        let request = self.import_request(purpose);
        if let Some(open) = self.services.open_async.as_mut() {
            open(request);
        }
        Ok(Value::Null)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn place_paths(&mut self, paths: Vec<String>) -> Result<Value, String> {
        if paths.is_empty() {
            return Ok(Value::Null);
        }
        if paths.len() > 1000 {
            return Err("Select at most 1000 images".into());
        }
        if paths.len() > 1 {
            if !paths.iter().all(|p| is_graphic_path(p)) {
                return Err("Select only graphics for multi-image placement; place text or layout documents separately".into());
            }
            return self.run("place.load", json!({"files":paths.into_iter().map(|path|json!({"path":path})).collect::<Vec<_>>()}));
        }
        let Some(path) = paths.into_iter().next() else { return Ok(Value::Null) };
        if path.to_ascii_lowercase().ends_with(".pdf") {
            let pages = self.services.read.as_mut().and_then(|read| read(&path).ok()).and_then(|b| pagenor_render::pdf_page_count(&b)).unwrap_or(1);
            if pages > 1 {
                self.ui.dialog = Some(dialogs::Dialog::new(
                    "pdfImport",
                    json!({"path":path,"page":"1","pages":pages,"target":self.session.active().map(|d|d.uid)}),
                ));
                return Ok(Value::Null);
            }
        }
        let selected_frame = self.session.active().is_some_and(|d| {
            d.selection
                .items
                .iter()
                .any(|id| d.doc.item(*id).is_some_and(|i| matches!(i.content, pagenor_doc::Content::Graphic(_) | pagenor_doc::Content::Unassigned)))
        });
        if is_graphic_path(&path) && !selected_frame {
            self.run("place.load", json!({"path":path}))
        } else {
            self.open_file("file.place", json!({"path":path}))
        }
    }

    pub fn import_request(&self, purpose: &str) -> ImportRequest {
        ImportRequest { purpose: purpose.into(), target: self.session.active().map(|d| d.uid) }
    }

    pub(crate) fn activate_import_target(&mut self, request: &ImportRequest) -> Result<(), String> {
        let Some(index) = request.target.and_then(|uid| self.session.documents().iter().position(|d| d.uid == uid)) else {
            let message = "Import cancelled: the originating document has closed";
            self.status(message);
            return Err(message.into());
        };
        self.run("file.activate", json!({"index": index}))?;
        Ok(())
    }

    pub(crate) fn cancel_pdf_import(&mut self) {
        self.pending_pdf = None;
    }

    pub(crate) fn confirm_pdf_import(&mut self, page: u64, crop: String) -> Result<Value, String> {
        let file = self.pending_pdf.take().ok_or("PDF import cancelled: no pending file")?;
        self.activate_import_target(&file.request)?;
        self.run(
            "file.place",
            json!({"name": file.name, "base64": pagenor_engine::cmd::base64_encode(&file.bytes), "pdfPage": page, "pdfCrop": crop}),
        )
    }

    /// A single unresolved PDF owns its bytes. Later deliveries cancel explicitly rather than
    /// replacing its options. Cancellation, replacement and target closure release its payload.
    fn drain_inbox(&mut self) {
        if let Some(file) = &self.pending_pdf {
            let target_exists = self.session.documents().iter().any(|d| Some(d.uid) == file.request.target);
            let owns_dialog =
                self.ui.dialog.as_ref().is_some_and(|d| d.id == "pdfImport" && d.fields.get("async").and_then(Value::as_bool) == Some(true));
            if !target_exists || !owns_dialog {
                self.pending_pdf = None;
                if !target_exists {
                    if owns_dialog {
                        self.ui.dialog = None;
                    }
                    self.status("PDF import cancelled: the originating document has closed");
                }
            }
        }
        let Some(inbox) = self.services.inbox.clone() else { return };
        let files = std::mem::take(&mut *inbox.lock().unwrap_or_else(|e| e.into_inner()));
        for file in files {
            if self.ui.dialog.is_some() {
                self.status(format!("{}: import cancelled while a dialog is open; choose the file again", file.name));
                continue;
            }
            let name = file.name.clone();
            if let Err(e) = self.import_file(file) {
                self.status(format!("{name}: {e}"));
            }
        }
    }

    fn import_file(&mut self, file: ImportedFile) -> Result<Value, String> {
        let name = file.name.clone();
        let place = file.request.purpose == "place" || (file.request.purpose == "drop" && !opens_as_document(&name));
        let result = self.import_file_inner(file);
        if let Err(error) = &result {
            let title = if place { "Can't Place the File" } else { "Can't Open the File" };
            self.ui.dialog = Some(dialogs::Dialog::new("alert", json!({"title": title, "file": name, "message": error})));
        }
        result
    }

    fn import_file_inner(&mut self, file: ImportedFile) -> Result<Value, String> {
        let lower = file.name.to_ascii_lowercase();
        let layout = opens_as_document(&file.name);
        let place =
            file.request.purpose == "place" || (matches!(file.request.purpose.as_str(), "drop" | "open") && !layout && !lower.ends_with(".ase"));
        if place || lower.ends_with(".ase") || file.request.purpose == "swatches" {
            self.activate_import_target(&file.request)?;
        }
        if place && lower.ends_with(".pdf") {
            let pages = pagenor_render::pdf_page_count(&file.bytes).unwrap_or(1);
            if pages > 1 {
                self.ui.dialog =
                    Some(dialogs::Dialog::new("pdfImport", json!({"async": true, "name": file.name.clone(), "page": "1", "pages": pages})));
                self.pending_pdf = Some(file);
                return Ok(Value::Null);
            }
        }
        let b64 = pagenor_engine::cmd::base64_encode(&file.bytes);
        if lower.ends_with(".ase") || file.request.purpose == "swatches" {
            self.run("swatch.load", json!({"base64": b64}))
        } else if place {
            self.run("file.place", json!({"name": file.name, "base64": b64}))
        } else {
            let title = if pagenor_engine::cmd::is_pagemaker_name(&file.name) {
                file.name.as_str()
            } else {
                file.name.rsplit_once('.').map_or(file.name.as_str(), |(stem, _)| stem)
            };
            self.run("file.openBytes", json!({"name": title, "base64": b64}))
        }
    }

    pub fn select_tool(&mut self, id: &str) {
        let _ = self.run("tool.select", json!({"tool": id}));
        self.ui.flyout = None;
    }

    /// Per-frame logic before layout.
    pub fn logic(&mut self, ctx: &egui::Context) {
        output_preview::poll(self, ctx);
        #[cfg(not(target_arch = "wasm32"))]
        pdf_export_job::poll(self);
        #[cfg(not(target_arch = "wasm32"))]
        if self.closing {
            self.handle_close_request(ctx);
            return;
        }
        self.window_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        self.fit_window_once(ctx);
        ai::poll(self, ctx);
        if self.session.active().is_none() {
            // Closing the last document releases cached reports and the worker's cache.
            self.preflight.clear(ctx);
        }
        if !self.color_applied {
            self.color_applied = true;
            if let Some(cs) = self.ui.color_settings.clone() {
                let _ = pagenor_color::cms::set_active(&cs);
            }
        }
        let scale = self.ui.ui_scale.clamp(0.5, 3.0);
        if (ctx.zoom_factor() - scale).abs() > 1e-3 {
            ctx.set_zoom_factor(scale);
        }
        if !self.styled {
            self.ui_font_generation = theme::install_fonts(ctx, &self.ui.language);
            self.fonts_lang = self.ui.language.clone();
            self.styled = true;
            self.restyle = true;
        } else {
            if self.fonts_lang != self.ui.language || self.ui_font_generation != theme::system_font_generation(&self.ui.language) {
                self.ui_font_generation = theme::install_fonts(ctx, &self.ui.language);
                self.fonts_lang = self.ui.language.clone();
            }
            self.fonts_ready = true;
        }
        if self.ui_font_generation.is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let system = self.services.system_theme.as_ref().map_or_else(|| ctx.system_theme(), |read| read(ctx));
        let resolved = self.ui.brightness.resolved(system);
        if self.resolved_brightness != Some(resolved) {
            self.resolved_brightness = Some(resolved);
            self.restyle = true;
        }
        if self.restyle {
            theme::apply(ctx, &theme::Tokens::for_brightness(resolved));
            self.restyle = false;
        }
        let now = ctx.input(|i| i.time);
        #[cfg(not(target_arch = "wasm32"))]
        self.recovery_tick(ctx, now);
        let dt = now - self.last_time;
        if dt > 0.0 {
            self.perf.fps = self.perf.fps * 0.9 + (1.0 / dt).min(240.0) * 0.1;
        }
        self.last_time = now;
        self.drain_control(ctx);
        if self.fonts_ready {
            self.drain_inbox();
        }
        if !self.synthetic.is_empty() {
            ctx.request_repaint();
        }
        self.collect_screenshots(ctx);
        self.issue_screenshots(ctx);
        if self.fonts_ready {
            self.validate_canvas_composition(ctx);
            menus::shortcuts(self, ctx);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let paths: Vec<_> = ctx
                .input(|i| i.raw.dropped_files.iter().take(1001).map(|f| f.path().to_string_lossy().to_string()).filter(|p| !p.is_empty()).collect());
            if paths.len() > 1 && paths.iter().all(|p| is_graphic_path(p)) {
                if let Err(error) = self.place_paths(paths) {
                    self.status(error);
                }
            } else {
                for path in paths {
                    let _ = self.open_dropped(&path);
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.handle_close_request(ctx);
        self.flush_window_commands(ctx);
        self.flush_clipboard_output(ctx);
    }

    pub(crate) fn queue_window_command(&mut self, command: egui::ViewportCommand) -> Result<(), String> {
        if self.pending_window_commands.len() >= 64 {
            return Err("too many pending window actions".into());
        }
        self.pending_window_commands.push(command);
        Ok(())
    }

    pub(crate) fn flush_window_commands(&mut self, ctx: &egui::Context) {
        for command in std::mem::take(&mut self.pending_window_commands) {
            ctx.send_viewport_cmd(command);
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.handle_close_request(ctx);
    }

    /// Flush current edits before desktop shutdown, without marking documents saved.
    /// Hosts also call this as a last-chance fallback when termination cannot be cancelled.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn prepare_shutdown(&mut self) -> Result<(), String> {
        if !pagenor_engine::recovery::needs_save(&self.session) {
            return Ok(());
        }
        let result = if self.session.recovery_dir.is_some() {
            self.session.execute("file.recovery.save", &json!({})).map(|_| ()).map_err(|e| e.to_string())
        } else {
            Err("No recovery folder is configured for unsaved documents.".into())
        };
        match result {
            Ok(()) => {
                if self.recovery_failed {
                    self.status("Recovery is up to date.");
                }
                self.recovery_failed = false;
                Ok(())
            }
            Err(e) => {
                self.recovery_failed = true;
                let message = format!("Couldn't write recovery data: {e}");
                self.status(&message);
                Err(message)
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn request_quit(&mut self) -> Result<Value, String> {
        if self.pdf_export_job.busy() {
            self.status("Wait for PDF export to finish, or cancel it before quitting.");
            return Ok(Value::Null);
        }
        if self.quit_confirming || self.quit_requested || self.closing || self.file_dialogs_pending() {
            return Ok(Value::Null);
        }
        if self
            .ui
            .dialog
            .as_ref()
            .is_some_and(|d| d.id == crate::effects_dialog::ID || matches!(d.id.as_str(), "paragraphStyleOptions" | "characterStyleOptions"))
        {
            dialogs::cancel(self);
        }
        // Control callers receive write failures immediately. Close generates a cancellable
        // viewport event on the next pass, where any intervening edits are checkpointed again.
        self.quit_requested = false;
        if let Err(e) = self.prepare_shutdown() {
            self.status(format!("{e} Pagenor will stay open."));
            return Err(e);
        }
        self.quit_confirming = true;
        self.continue_quit();
        Ok(Value::Null)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn cancel_quit(&mut self) {
        self.quit_confirming = false;
        self.quit_requested = false;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn continue_quit(&mut self) {
        if !self.quit_confirming {
            return;
        }
        if let Some(doc) = self.session.documents().iter().find(|d| d.is_dirty() || d.path.is_none()) {
            self.ui.dialog =
                Some(dialogs::Dialog::new("closeDocument", json!({"uid": doc.uid, "title": doc.title(), "discard": false, "quitting": true})));
        } else {
            self.quit_confirming = false;
            self.quit_requested = true;
        }
    }

    /// Run in logic (including occluded windows) and again after host UI processing, so
    /// commands later in a closing frame cannot leave newer edits outside the checkpoint.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn handle_close_request(&mut self, ctx: &egui::Context) {
        if self.pdf_export_job.busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.status("Wait for PDF export to finish, or cancel it before quitting.");
            return;
        }
        if ctx.viewport_id() != egui::ViewportId::ROOT {
            return;
        }
        // Closing the document window keeps the workspace available. Only explicit Quit
        // enters shutdown; otherwise the last document returns to Welcome.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit_requested && !self.quit_confirming && !self.closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            let frame = ctx.cumulative_frame_nr();
            // Logic, UI and the host's final guard all see the same viewport event.
            if self.window_close_frame == Some(frame) || self.ui.dialog.as_ref().is_some_and(|d| d.id == "closeDocument") {
                return;
            }
            self.window_close_frame = Some(frame);
            self.finish_canvas_input_before_quit(ctx);
            if let Err(e) = self.prepare_shutdown() {
                self.status(format!("{e} Pagenor will stay open."));
                return;
            }
            menus::close_document(self, None);
            self.validate_canvas_composition(ctx);
            if self.session.active().is_none() {
                self.ui.home = true;
            }
            ctx.request_repaint();
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.session.documents().iter().any(|d| d.is_dirty() || d.path.is_none()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.quit_confirming {
                let _ = self.request_quit();
            }
        }
        if ctx.input(|i| i.viewport().close_requested())
            && let Err(e) = self.prepare_shutdown()
        {
            self.status(format!("{e} Pagenor will stay open."));
            self.quit_requested = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if std::mem::take(&mut self.quit_requested) {
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if ctx.input(|i| i.viewport().close_requested())
            && !self.quit_confirming
            && !self.recovery_failed
            && !self.session.documents().iter().any(|d| d.is_dirty() || d.path.is_none())
        {
            self.closing = true;
        }
        if self.closing {
            self.cancel_canvas_composition(ctx);
            ctx.output_mut(|o| o.ime = None);
            ctx.send_viewport_cmd(egui::ViewportCommand::IMEAllowed(false));
        }
    }

    /// Save dirty documents and remove obsolete owned checkpoints on the same schedule.
    /// Schedule our own wakeup: recovery must not depend on caret animation or font refresh.
    #[cfg(not(target_arch = "wasm32"))]
    fn recovery_tick(&mut self, ctx: &egui::Context, now: f64) {
        use std::time::Duration;
        if self.session.recovery_dir.is_none() || !pagenor_engine::recovery::needs_save(&self.session) {
            return;
        }
        if !now.is_finite() {
            ctx.request_repaint_after(Duration::from_secs(5));
            return;
        }
        // Match the preferences dialog's one-hour maximum; clamp before multiplication so
        // large finite preferences cannot overflow to infinity and silently disable recovery.
        let minutes = self.session.prefs.recovery_minutes;
        let interval = if minutes.is_finite() { minutes.clamp(5.0 / 60.0, 60.0) * 60.0 } else { 30.0 };
        if !self.last_recovery.is_finite() || now < self.last_recovery {
            self.last_recovery = now;
        }
        if now - self.last_recovery >= interval {
            // Throttle failures too: a full or unavailable disk must not retry every frame.
            self.last_recovery = now;
            match self.session.execute("file.recovery.save", &json!({})) {
                Ok(_) => {
                    if self.recovery_failed {
                        self.status("Recovery is up to date.");
                    }
                    self.recovery_failed = false;
                }
                Err(e) => {
                    self.recovery_failed = true;
                    self.status(format!("Couldn't write recovery data: {e}"));
                }
            }
        }
        if pagenor_engine::recovery::needs_save(&self.session) {
            let remaining = (interval - (now - self.last_recovery)).clamp(0.001, interval);
            ctx.request_repaint_after(Duration::try_from_secs_f64(remaining).unwrap_or(Duration::from_secs(5)));
        }
    }

    /// A file dropped on the window: documents open, anything else is placed.
    pub fn open_dropped(&mut self, path: &str) -> Result<Value, String> {
        let cmd = if opens_as_document(path) { "file.open" } else { "file.place" };
        self.open_file(cmd, json!({"path": path}))
    }

    /// Open (`file.open`, `file.openBytes`) or place (`file.place`) a file the user chose. A file
    /// that can't be opened or placed gets an alert with the reason, as well as the status line.
    pub fn open_file(&mut self, cmd: &str, params: Value) -> Result<Value, String> {
        let file = match params.get("path").and_then(Value::as_str) {
            Some(path) => std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().to_string()),
            None => params.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
        };
        let r = self.run(cmd, params);
        if let Err(e) = &r {
            let title = if cmd == "file.place" { "Can't Place the File" } else { "Can't Open the File" };
            self.ui.dialog = Some(dialogs::Dialog::new("alert", json!({"title": title, "file": file, "message": e})));
        }
        r
    }

    /// Inject synthetic events (one pointer event per frame).
    pub fn raw_input_hook(&mut self, raw: &mut egui::RawInput) {
        // Read only incoming native events, before any synthetic modifier injection.
        for event in &raw.events {
            match event {
                egui::Event::ModifiersChanged(modifiers) => self.native_modifiers = *modifiers,
                egui::Event::WindowFocused(false) => self.native_modifiers = egui::Modifiers::NONE,
                _ => {}
            }
        }
        if !raw.focused {
            self.native_modifiers = egui::Modifiers::NONE;
        }
        if self.synthetic.is_empty() {
            return;
        }
        // Restore the current native baseline on the following frame. Drain only this
        // marker, and let any physical modifier changes in that frame take precedence.
        if let Some(egui::Event::ModifiersChanged(modifiers)) = self.synthetic.first_mut() {
            *modifiers = self.native_modifiers;
            raw.events.splice(0..0, self.synthetic.drain(..1));
            return;
        }
        let n = match self.synthetic[0] {
            egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } => 1,
            // Keep key pairs together, but leave a following pointer gesture for its
            // own frames. In particular, a ui.key text tail must precede the next click.
            _ => self
                .synthetic
                .iter()
                .enumerate()
                .find_map(|(i, e)| match e {
                    egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::ModifiersChanged(_) => Some(i),
                    egui::Event::Key { pressed: false, .. } => Some(i + 1),
                    _ => None,
                })
                .unwrap_or(self.synthetic.len()),
        };
        let reset_modifiers = matches!(self.synthetic.first(), Some(egui::Event::PointerButton { pressed: false, modifiers, .. })
            if *modifiers != self.native_modifiers);
        if let Some(egui::Event::PointerMoved(p) | egui::Event::PointerButton { pos: p, .. }) = self.synthetic.first() {
            raw.events.push(egui::Event::PointerMoved(*p));
            // egui 0.36 ignores button-local modifiers for InputState.modifiers. The next
            // button also carries the gesture's modifiers during its intervening moves.
            if let Some(modifiers) = self.synthetic.iter().find_map(|e| match e {
                egui::Event::PointerButton { modifiers, .. } => Some(*modifiers),
                _ => None,
            }) {
                raw.events.push(egui::Event::ModifiersChanged(modifiers));
            }
        }
        raw.events.extend(self.synthetic.drain(..n));
        if reset_modifiers {
            // Keep Alt/Shift through the release handler, then end the synthetic gesture.
            self.synthetic.insert(0, egui::Event::ModifiersChanged(self.native_modifiers));
        }
    }

    /// Lay out the whole window.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = self.dialog_wake.set(ctx.clone());
            self.handle_file_dialog_answers();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.closing {
            self.handle_close_request(&ctx);
            return;
        }
        self.flush_clipboard_request(&ctx);
        self.flush_clipboard_output(&ctx);
        let db = pagenor_fonts::FontDb::global();
        db.refresh_in_background();
        #[cfg(not(target_arch = "wasm32"))]
        ctx.request_repaint_after(std::time::Duration::from_secs(3));
        // Capture readiness first: publication during paint must not mark fallback pixels complete.
        let catalogued = db.system_fonts_cataloged();
        let generation = db.scan_generation();
        self.sync_font_discovery(generation, catalogued);
        if let Some(splash) = &mut self.startup_splash {
            if splash.show(ui) {
                return;
            }
            self.startup_splash = None;
        }
        if !self.fonts_ready {
            ctx.request_repaint();
            return;
        }
        let t0 = now_ms();
        let t = theme::Tokens::get(&ctx);
        let welcome = self.ui.home || self.session.active().is_none();
        if welcome {
            self.canvas_rect = None;
            self.cancel_canvas_composition(&ctx);
            ctx.output_mut(|o| o.ime = None);
            ctx.send_viewport_cmd(egui::ViewportCommand::IMEAllowed(false));
        }
        let presenting = !welcome && self.ui.screen_mode == ScreenMode::Presentation;
        if welcome || presenting || self.ui.hidden_panels != 0 {
            panel_docking::cancel_gesture(self, &ctx);
        }
        canvas::begin_frame(&ctx);
        let dbg = std::env::var_os("PAGENOR_DEBUG_LAYOUT").is_some();
        if dbg {
            eprintln!("root start {:?}", ui.available_rect_before_wrap());
        }
        if !presenting {
            chrome::app_bar(self, ui);
            if dbg {
                eprintln!("after app bar {:?}", ui.available_rect_before_wrap());
            }
            let control_bar = self.ui.control_bar && !self.ui.home && self.session.active().is_some() && self.ui.hidden_panels == 0;
            if !welcome {
                chrome::control_bar(self, ui, control_bar);
                chrome::status_bar(self, ui);
            }
            if dbg {
                eprintln!("after status {:?}", ui.available_rect_before_wrap());
            }
            if !welcome && self.ui.hidden_panels != 1 {
                toolbar::show(self, ui);
            }
            if !welcome && self.ui.hidden_panels == 0 {
                ai::docked(self, ui);
                dock::show(self, ui);
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.pasteboard)).show(ui, |ui| {
            if self.ui.home || self.session.active().is_none() {
                chrome::start_screen(self, ui);
                return;
            }
            if !presenting {
                chrome::doc_tabs(self, ui);
            }
            if self.session.active().is_none() {
                ctx.request_discard("last document tab closed: show Welcome");
                ctx.request_repaint();
                chrome::start_screen(self, ui);
                return;
            }
            let split_layout = (self.split && !presenting)
                .then(|| {
                    craft_ui::layout::split_rect(
                        ui.available_rect_before_wrap(),
                        craft_ui::layout::SplitAxis::Horizontal,
                        craft_ui::layout::SplitSize::Ratio(0.5),
                        2.0,
                        0.0,
                    )
                })
                .flatten();
            if let Some(layout) = split_layout {
                // Two panes with a divider; each has its own view (zoom, scroll) and render cache.
                ui.painter().rect_filled(layout.divider, 0.0, t.border);
                canvas::show_split(self, ui, [layout.first, layout.second]);
            } else {
                self.switch_pane(0);
                // With a second window, the main one takes the focus back when clicked.
                if !self.second_window || (ui.input(|i| i.pointer.any_pressed()) && ui.ui_contains_pointer()) {
                    self.focus_pane = 0;
                }
                canvas::show(self, ui);
            }
        });
        // New Window: pane 1 in a window of its own.
        if !self.second_window {
            self.second_window_place = None;
        }
        if self.second_window
            && !welcome
            && !presenting
            && let Some(title) = self.session.active().map(|d| format!("{} — 2", d.doc.title))
        {
            let fill = t.pasteboard;
            let ctx = ui.ctx().clone();
            if self.second_window_place.is_none() {
                let (parent, frame) = ctx.input(|i| {
                    let v = i.viewport();
                    let frame =
                        v.outer_rect.zip(v.inner_rect).map_or(egui::Vec2::ZERO, |(outer, inner)| (outer.size() - inner.size()).max(egui::Vec2::ZERO));
                    (v.outer_rect, frame)
                });
                let area = self.services.monitor_bounds.as_ref().and_then(|read| read(ctx.pixels_per_point()));
                self.second_window_place = Some(second_window::place(parent, frame, area));
            }
            let mut builder = egui::ViewportBuilder::default().with_title(title).with_clamp_size_to_monitor_size(true);
            if let Some(place) = self.second_window_place {
                builder = builder.with_inner_size(place.size);
                if let Some(at) = place.at {
                    builder = builder.with_position(at);
                }
            }
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("pagenor_second_window"), builder, |ui, _class| {
                egui::CentralPanel::default().frame(egui::Frame::NONE.fill(fill)).show(ui, |ui| {
                    self.switch_pane(1);
                    if self.view().is_none() {
                        self.switch_pane(0);
                        let v = self.view().copied();
                        self.switch_pane(1);
                        if let (Some(mut v), Some(m)) = (v, self.view_mut()) {
                            v.fitted = false;
                            *m = v;
                        }
                    }
                    if ui.input(|i| i.pointer.any_pressed()) {
                        self.focus_pane = 1;
                    }
                    canvas::show(self, ui);
                });
                if ui.input(|i| i.viewport().close_requested()) {
                    self.second_window = false;
                    self.focus_pane = 0;
                }
            });
            self.switch_pane(self.focus_pane);
        }
        if !welcome {
            if !presenting && self.ui.hidden_panels == 0 {
                dock::flyout(self, &ctx);
                dock::floating(self, &ctx);
                ai::floating(self, &ctx);
            }
            story_editor::show(self, &ctx);
        }
        dialogs::show(self, &ctx);
        about::show(self, &ctx);
        menus::palette(self, &ctx);
        if self.custom_titlebar {
            chrome::resize_borders(self, ui);
        }
        self.flush_clipboard_output(&ctx);
        for url in std::mem::take(&mut self.ui.pending_urls) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        self.flush_clipboard_output(&ctx);
        self.perf.frame_ms = now_ms() - t0;
    }

    fn drain_control(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.control_rx.take() else { return };
        while let Ok(req) = rx.try_recv() {
            let reply = req.reply.clone();
            match control::handle(self, ctx, &req) {
                control::Outcome::Done(v) => {
                    let _ = reply.send(v);
                }
                control::Outcome::Screenshot { path } => {
                    self.shot_token += 1;
                    let token = self.shot_token;
                    self.queued_shots.push((token, now_ms() + 120.0, 0));
                    self.pending_shots.push((token, path, reply, now_ms() + 8000.0));
                }
            }
        }
        self.control_rx = Some(rx);
    }

    fn issue_screenshots(&mut self, ctx: &egui::Context) {
        let now = now_ms();
        self.queued_shots.retain_mut(|(token, at, frames)| {
            *frames += 1;
            if now >= *at && *frames >= 3 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(*token)));
                false
            } else {
                true
            }
        });
        if !self.queued_shots.is_empty() || !self.pending_shots.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn collect_screenshots(&mut self, ctx: &egui::Context) {
        if self.pending_shots.is_empty() {
            return;
        }
        let events: Vec<_> = ctx.input(|i| {
            i.raw
                .events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Screenshot { user_data, image, .. } => {
                        let token = user_data.data.as_ref().and_then(|d| d.downcast_ref::<u64>()).copied()?;
                        Some((token, image.clone()))
                    }
                    _ => None,
                })
                .collect()
        });
        for (token, image) in events {
            if let Some(i) = self.pending_shots.iter().position(|(t, ..)| *t == token) {
                let (_, path, reply, _) = self.pending_shots.remove(i);
                let _ = reply.send(control::save_screenshot(self, &image, path.as_deref()));
            }
        }
        let now = now_ms();
        self.pending_shots.retain(|(_, _, reply, deadline)| {
            if now < *deadline {
                return true;
            }
            let _ = reply.send(json!({"ok": false, "error": "no frame was presented (screen locked or window hidden); use ui.render"}));
            false
        });
    }
}

/// Files that open as documents (when dropped or picked) rather than being placed: Pagenor
/// and the supported desktop interchange formats.
pub fn opens_as_document(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    pagenor_doc::file_type::is_native_name(name) || n.ends_with(".idml") || n.ends_with(".indd") || pagenor_engine::cmd::is_pagemaker_name(name)
}

pub fn now_ms() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        0.0
    }
}

/// Is `text` the name of a key ("AltGraph", "Dead", "AudioVolumeUp") instead of typed text?
/// Filter explicit browser key names rather than capitalized words: text/IME events can
/// contain whole words, including English names and Unicode strings.
pub fn is_key_name(text: &str) -> bool {
    matches!(
        text,
        "AltGraph"
            | "Dead"
            | "Unidentified"
            | "AudioVolumeUp"
            | "AudioVolumeDown"
            | "AudioVolumeMute"
            | "MediaTrackNext"
            | "MediaTrackPrevious"
            | "MediaPlayPause"
            | "MediaStop"
            | "MediaFastForward"
            | "MediaRewind"
            | "CapsLock"
            | "NumLock"
            | "ScrollLock"
            | "Fn"
            | "FnLock"
            | "SymbolLock"
            | "Hyper"
            | "Super"
            | "Compose"
    )
}

/// Drop text events that are key names. eframe's web backend sends the name of every key it
/// doesn't know as text, so AltGr typed "AltGraph" into the story. `text_field_focused`: an
/// egui text field has the keyboard; its text comes from the browser's input events, which can
/// hold whole words, and is left alone.
pub fn drop_key_name_text(raw: &mut egui::RawInput, text_field_focused: bool) {
    if !text_field_focused {
        raw.events.retain(|e| !matches!(e, egui::Event::Text(t) if is_key_name(t)));
    }
}

mod second_window;

mod output_preview;

#[cfg(test)]
mod tests {
    use super::*;

    /// Tool readouts measured in picas whatever the document's units (the UI's unit is never set):
    /// they follow the active document's ruler units.
    #[test]
    fn tool_readouts_measure_in_the_documents_units() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Services::default());
        assert_eq!(app.view_info().unit, Unit::Picas, "no document: the UI's default");
        app.run("file.new", json!({})).unwrap();
        app.run("document.preferences", json!({"horizontalUnits": "inches", "verticalUnits": "millimeters"})).unwrap();
        assert_eq!(app.view_info().unit, Unit::Inches);
    }

    /// An app with one document that has an unsaved edit.
    fn app_with_unsaved_document() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        assert!(!app.session.documents()[0].is_dirty(), "a new document has nothing to save");
        app.run("frame.create", json!({"rect": [36, 36, 136, 136]})).unwrap();
        assert!(app.session.documents()[0].is_dirty());
        app
    }

    /// File ▸ Close (and its shortcut) closed a document with unsaved changes without asking, and
    /// closing discards the document's recovery data too.
    #[test]
    fn closing_an_unsaved_document_asks_first() {
        let mut app = app_with_unsaved_document();
        menus::activate(&mut app, "file.close", &Value::Null);
        assert_eq!(app.session.documents().len(), 1, "the document stays open until the user answers");
        assert_eq!(app.ui.dialog.as_ref().map(|d| d.id.as_str()), Some("closeDocument"));
        // Cancel: nothing happens.
        app.ui.dialog = None;
        assert!(app.session.documents()[0].is_dirty());
        // The tab's × asks too.
        menus::close_document(&mut app, Some(0));
        assert_eq!(app.ui.dialog.as_ref().map(|d| d.id.as_str()), Some("closeDocument"));
        assert_eq!(app.session.documents().len(), 1);
    }

    #[test]
    fn closing_without_saving_discards_the_document() {
        let mut app = app_with_unsaved_document();
        app.services.pick_save = Some(Box::new(|_| None));
        menus::close_document(&mut app, None);
        app.ui.dialog.as_mut().unwrap().fields.insert("discard".into(), json!(true));
        dialogs::confirm(&mut app).unwrap();
        assert!(app.session.documents().is_empty());
        assert!(app.ui.dialog.is_none());
    }

    #[test]
    fn closing_with_save_writes_the_file_then_closes() {
        let mut app = app_with_unsaved_document();
        let path = std::env::temp_dir().join(format!("pagenor-close-test-{}.pgnr", std::process::id()));
        app.run("file.saveAs", json!({"path": path})).unwrap();
        let saved = std::fs::metadata(&path).unwrap().len();
        app.run("frame.create", json!({"rect": [200, 200, 300, 300]})).unwrap();
        menus::close_document(&mut app, None);
        dialogs::confirm(&mut app).unwrap();
        assert!(app.session.documents().is_empty());
        let written = std::fs::metadata(&path).unwrap().len();
        std::fs::remove_file(&path).unwrap();
        assert!(written > saved, "the second frame was saved ({saved} → {written} bytes)");
    }

    /// Save on a document that has no file opens the file picker; cancelling it must not close the
    /// document. The picker explicitly answers Cancel.
    #[test]
    fn a_cancelled_save_keeps_the_document_open() {
        let mut app = app_with_unsaved_document();
        menus::close_document(&mut app, None);
        dialogs::confirm(&mut app).unwrap();
        assert_eq!(app.session.documents().len(), 1);
        assert!(app.session.documents()[0].is_dirty());
    }

    #[test]
    fn closing_a_saved_document_does_not_ask() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        menus::activate(&mut app, "file.close", &Value::Null);
        assert!(app.session.documents().is_empty());
        assert!(app.ui.dialog.is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_save_and_copy_dialogs_use_pgnr_and_keep_copy_state() {
        let dir = std::env::temp_dir().join(format!("pagenor-ui-pgnr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let names = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = names.clone();
        let folder = dir.clone();
        let services = Services {
            pick_save: Some(Box::new(move |name| {
                seen.borrow_mut().push(name.to_string());
                Some(folder.join(name).to_string_lossy().to_string())
            })),
            ..Default::default()
        };
        let mut app = DesignApp::new(Session::new(), services);
        app.run("file.new", json!({"title": "தமிழ் Brochure"})).unwrap();
        app.run("app.save", json!({})).unwrap();
        assert_eq!(names.borrow().as_slice(), ["தமிழ் Brochure.pgnr"]);
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        let before = (app.session.doc().unwrap().path.clone(), app.session.doc().unwrap().is_dirty(), app.session.doc().unwrap().history.undo.len());
        app.run("app.saveCopyDialog", json!({})).unwrap();
        assert_eq!(names.borrow().as_slice(), ["தமிழ் Brochure.pgnr", "தமிழ் Brochure copy.pgnr"]);
        let after = (app.session.doc().unwrap().path.clone(), app.session.doc().unwrap().is_dirty(), app.session.doc().unwrap().history.undo.len());
        assert_eq!(before, after);
        let copy = pagenor_engine::cmd::from_bytes(&std::fs::read(dir.join("தமிழ் Brochure copy.pgnr")).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(copy).unwrap(), serde_json::to_value(&app.session.doc().unwrap().doc).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn inbox_opens_new_uppercase_and_legacy_native_documents() {
        let mut source = Session::new();
        source.execute("file.new", &json!({})).unwrap();
        source.execute("frame.create", &json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Imported தமிழ்"})).unwrap();
        let bytes = pagenor_engine::cmd::to_bytes(&source.doc().unwrap().doc).unwrap();
        let inbox = Inbox::default();
        for name in ["New.pgnr", "Upper.PGNR", "Legacy.pagenor"] {
            inbox.lock().unwrap().push(ImportedFile {
                request: ImportRequest { purpose: "drop".into(), target: None },
                name: name.into(),
                bytes: bytes.clone(),
            });
        }
        let mut app = DesignApp::new(Session::new(), Services { inbox: Some(inbox), ..Default::default() });
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.logic(ui.ctx()));
            output.textures_delta.clear();
        }
        assert_eq!(app.session.documents().len(), 3);
        for doc in app.session.documents() {
            assert_eq!(doc.doc.stories.values().next().unwrap().text, "Imported தமிழ்");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn desktop_drop_opens_pgnr_and_legacy_documents() {
        #[derive(Debug)]
        struct Drop(std::path::PathBuf);
        impl egui::DroppedFile for Drop {
            fn path(&self) -> &std::path::Path {
                &self.0
            }
            fn bytes(&self) -> Result<Vec<u8>, String> {
                std::fs::read(&self.0).map_err(|e| e.to_string())
            }
        }
        let dir = std::env::temp_dir().join(format!("pagenor-drop-extensions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut source = Session::new();
        source.execute("file.new", &json!({"title": "Dropped"})).unwrap();
        let bytes = pagenor_engine::cmd::to_bytes(&source.doc().unwrap().doc).unwrap();
        let mut app = DesignApp::new(Session::new(), Services::default());
        let ctx = egui::Context::default();
        for ext in ["pgnr", "PGNR", "pagenor"] {
            let path = dir.join(format!("Doc.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            let raw = egui::RawInput { dropped_files: vec![std::sync::Arc::new(Drop(path.clone()))], ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| app.logic(ui.ctx()));
            output.textures_delta.clear();
            assert_eq!(app.session.doc().unwrap().path.as_deref(), path.to_str());
        }
        assert_eq!(app.session.documents().len(), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launch_splash_appears_with_or_without_documents_then_finishes_once() {
        for has_document in [false, true] {
            let ctx = egui::Context::default();
            let mut app = DesignApp::new(Session::new(), Services::default()).with_startup_splash();
            if has_document {
                app.run("file.new", json!({})).unwrap();
                app.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": "தமிழ் café"})).unwrap();
                app.session.doc_mut().unwrap().path = Some("/local/தமிழ்.pagenor".into());
            }
            let before: Vec<_> = app
                .session
                .documents()
                .iter()
                .map(|d| (serde_json::to_value(&d.doc).unwrap(), d.path.clone(), d.is_dirty(), d.history.undo.len()))
                .collect();
            // The first visible frame can arrive long after process start.
            for (time, visible) in [(20.0, true), (20.8, true), (21.21, false), (22.0, false)] {
                let raw = egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 560.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(raw, |ui| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                });
                assert_eq!(app.startup_splash.is_some(), visible);
                assert!(!output.shapes.is_empty());
                output.textures_delta.clear();
            }
            let after: Vec<_> = app
                .session
                .documents()
                .iter()
                .map(|d| (serde_json::to_value(&d.doc).unwrap(), d.path.clone(), d.is_dirty(), d.history.undo.len()))
                .collect();
            assert_eq!(before, after);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn launch_splash_preserves_recovered_document_and_shutdown_checkpoint() {
        let (mut old, _, dir) = recovery_app("startup-splash");
        old.run("file.new", json!({})).unwrap();
        old.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Recovered தமிழ் café"})).unwrap();
        old.session.doc_mut().unwrap().path = Some("/local/recovered.pagenor".into());
        old.prepare_shutdown().unwrap();
        let mut session = Session::new();
        session.recovery_dir = Some(dir.clone());
        session.execute("file.recovery.open", &json!({})).unwrap();
        let mut app = DesignApp::new(session, Services::default()).with_startup_splash();
        let before = serde_json::to_value(&app.session.doc().unwrap().doc).unwrap();
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.logic(ui.ctx());
            app.ui(ui);
        });
        output.textures_delta.clear();
        assert!(app.startup_splash.is_some());
        app.prepare_shutdown().unwrap();
        let mut recovered = Session::new();
        recovered.recovery_dir = Some(dir.clone());
        recovered.execute("file.recovery.open", &json!({})).unwrap();
        assert_eq!(serde_json::to_value(&recovered.doc().unwrap().doc).unwrap(), before);
        assert_eq!(recovered.doc().unwrap().path.as_deref(), Some("/local/recovered.pagenor"));
        assert!(recovered.doc().unwrap().is_dirty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn recovery_app(name: &str) -> (DesignApp, egui::Context, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("pagenor-ui-recovery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut session = Session::new();
        session.recovery_dir = Some(dir.clone());
        (DesignApp::new(session, Services::default()), egui::Context::default(), dir)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn logic_at(app: &mut DesignApp, ctx: &egui::Context, time: f64) {
        let mut output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| app.logic(ui.ctx()));
        output.textures_delta.clear();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn close_frame(app: &mut DesignApp, ctx: &egui::Context) -> egui::FullOutput {
        let mut raw = egui::RawInput { time: Some(1.0), ..Default::default() };
        raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        let mut output = ctx.run_ui(raw, |ui| app.logic(ui.ctx()));
        output.textures_delta.clear();
        output
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn window_close_checkpoints_edits_before_timer_deadline() {
        let (mut app, ctx, dir) = recovery_app("close-before-timer");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        let output = close_frame(&mut app, &ctx);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "closeDocument");
        let mut restarted = Session::new();
        assert_eq!(pagenor_engine::recovery::open(&mut restarted, &dir).unwrap().len(), 1);
        assert_eq!(restarted.doc().unwrap().doc.as_ref(), app.session.doc().unwrap().doc.as_ref());
        assert!(app.session.doc().unwrap().is_dirty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn window_close_closes_one_document_once_per_frame_then_keeps_welcome_alive() {
        let mut app = DesignApp::new(Session::new(), Services::default());
        let ctx = egui::Context::default();
        for title in ["First", "Second"] {
            app.run("file.new", json!({"title": title})).unwrap();
        }
        let mut raw = egui::RawInput::default();
        raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        let mut output = ctx.run_ui(raw, |ui| {
            for _ in 0..3 {
                app.handle_close_request(ui.ctx());
            }
        });
        output.textures_delta.clear();
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        assert_eq!(app.session.documents().len(), 1);
        assert_eq!(app.session.doc().unwrap().doc.title, "First");
        assert!(!app.closing && !app.quit_confirming && !app.quit_requested);
        close_frame(&mut app, &ctx);
        assert!(app.session.documents().is_empty());
        assert!(app.ui.home);
        assert!(!app.closing);
        let output = close_frame(&mut app, &ctx);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(!app.closing);
        app.run("file.new", json!({})).unwrap();
        assert!(!app.ui.home, "creating a document still restores its editor");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn document_window_close_asks_only_for_active_document_and_cancel_keeps_it() {
        let (mut app, ctx, dir) = recovery_app("window-close-active");
        for title in ["First", "Second"] {
            app.run("file.new", json!({"title": title})).unwrap();
            app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        }
        let uid = app.session.doc().unwrap().uid;
        close_frame(&mut app, &ctx);
        let dialog = app.ui.dialog.as_ref().unwrap();
        assert_eq!(dialog.fields["uid"], uid);
        assert_ne!(dialog.fields.get("quitting"), Some(&json!(true)));
        assert!(!app.closing && !app.quit_confirming);
        app.ui.dialog = None; // Cancel.
        assert_eq!(app.session.documents().len(), 2);
        assert_eq!(app.session.doc().unwrap().uid, uid);
        close_frame(&mut app, &ctx);
        app.ui.dialog.as_mut().unwrap().fields.insert("discard".into(), json!(true));
        dialogs::confirm(&mut app).unwrap();
        assert_eq!(app.session.documents().len(), 1);
        assert_eq!(app.session.doc().unwrap().doc.title, "First");
        assert!(app.session.doc().unwrap().is_dirty());
        assert!(!app.closing && !app.quit_confirming && !app.quit_requested);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn quit_saves_or_discards_each_unsaved_document_before_closing() {
        let (mut app, ctx, dir) = recovery_app("quit-save-all");
        let first = dir.join("first.pgnr");
        app.run("file.new", json!({"title": "First"})).unwrap();
        app.run("file.saveAs", json!({"path": first})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        let first_uid = app.session.doc().unwrap().uid;
        app.run("file.new", json!({"title": "Second"})).unwrap();
        let second_uid = app.session.doc().unwrap().uid;
        // A never-saved blank document also offers Save before quitting.
        app.run("app.home", json!({})).unwrap();
        app.run("app.quit", json!({})).unwrap();
        assert_eq!(app.ui.dialog.as_ref().unwrap().fields["uid"], first_uid);
        assert!(!app.quit_requested);
        dialogs::confirm(&mut app).unwrap();
        let mut reopened = Session::new();
        reopened.execute("file.open", &json!({"path": first})).unwrap();
        assert_eq!(reopened.doc().unwrap().doc.spreads[0].items.len(), 1);
        assert_eq!(app.ui.dialog.as_ref().unwrap().fields["uid"], second_uid);
        assert!(!app.quit_requested);
        app.ui.dialog.as_mut().unwrap().fields.insert("discard".into(), json!(true));
        dialogs::confirm(&mut app).unwrap();
        assert!(app.session.documents().is_empty());
        assert!(app.quit_requested);
        let output = close_frame(&mut app, &ctx);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::Close));
        assert!(pagenor_engine::recovery::list(&dir).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn cancelled_save_or_failed_save_stops_quitting_without_losing_document() {
        let (mut app, _, dir) = recovery_app("quit-save-cancel");
        app.services.pick_save = Some(Box::new(|_| None));
        app.run("file.new", json!({})).unwrap();
        let uid = app.session.doc().unwrap().uid;
        app.run("app.quit", json!({})).unwrap();
        dialogs::confirm(&mut app).unwrap(); // Save picker cancelled, including a blank new doc.
        assert!(!app.quit_requested && !app.quit_confirming);
        assert_eq!(app.session.doc().unwrap().uid, uid);
        let bad_path = dir.join("missing").join("no.pgnr");
        app.services.pick_save = Some(Box::new(move |_| Some(bad_path.to_string_lossy().into_owned())));
        app.run("app.quit", json!({})).unwrap();
        assert!(dialogs::confirm(&mut app).is_err());
        assert!(!app.quit_requested && !app.quit_confirming);
        assert_eq!(app.session.doc().unwrap().uid, uid);
        assert!(app.ui.dialog.is_some(), "failed save retains the question");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn escape_cancels_quit_and_saved_clean_documents_need_no_prompt() {
        let (mut app, ctx, dir) = recovery_app("quit-escape");
        theme::install_fonts(&ctx, "");
        app.run("file.new", json!({})).unwrap();
        app.run("app.quit", json!({})).unwrap();
        let mut output = ctx.run_ui(
            egui::RawInput {
                max_texture_side: Some(8192),
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| dialogs::show(&mut app, ui.ctx()),
        );
        output.textures_delta.clear();
        assert!(app.ui.dialog.is_none());
        assert!(!app.quit_requested && !app.quit_confirming);
        assert_eq!(app.session.documents().len(), 1);
        app.run("file.saveAs", json!({"path": dir.join("saved.pgnr")})).unwrap();
        app.run("app.quit", json!({})).unwrap();
        assert!(app.ui.dialog.is_none());
        assert!(app.quit_requested);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn window_close_is_cancelled_on_recovery_failure() {
        let (mut app, ctx, dir) = recovery_app("close-failure");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        let blocked = dir.join("blocked");
        std::fs::write(&blocked, b"fixture").unwrap();
        app.session.recovery_dir = Some(blocked);
        let output = close_frame(&mut app, &ctx);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        assert_eq!(app.session.documents().len(), 1);
        assert!(app.session.doc().unwrap().is_dirty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn shutdown_preserves_old_checkpoint_on_failure_then_retries_all_documents() {
        let (mut app, ctx, dir) = recovery_app("shutdown-retry");
        let path = dir.join("Original café.pagenor");
        app.run("file.new", json!({})).unwrap();
        app.run("file.saveAs", json!({"path": path})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        app.prepare_shutdown().unwrap();
        let uid = pagenor_engine::recovery::list(&dir)[0].0;
        let doc = dir.join(format!("{uid}.pagenor"));
        let meta = dir.join(format!("{uid}.json"));
        let before = std::fs::read(&doc).unwrap();
        app.run("frame.create", json!({"rect": [20, 20, 80, 80]})).unwrap();
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [30, 30, 70, 70]})).unwrap();
        std::fs::remove_file(&meta).unwrap();
        std::fs::create_dir(&meta).unwrap();
        let output = close_frame(&mut app, &ctx);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(app.ui.status.ends_with("Pagenor will stay open."));
        assert_eq!(std::fs::read(&doc).unwrap(), before);
        assert_eq!(app.session.documents().len(), 2);
        std::fs::remove_dir(&meta).unwrap();
        let output = close_frame(&mut app, &ctx);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "closeDocument");
        assert_eq!(app.ui.status, "Recovery is up to date.");
        let mut restarted = Session::new();
        assert_eq!(pagenor_engine::recovery::open(&mut restarted, &dir).unwrap().len(), 2);
        for (actual, expected) in restarted.documents().iter().zip(app.session.documents()) {
            assert_eq!(actual.doc, expected.doc);
            assert_eq!(actual.path, expected.path);
            assert!(expected.is_dirty());
        }
        assert_eq!(app.session.documents()[0].path, Some(path.to_string_lossy().into_owned()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn document_close_rejects_failed_clean_checkpoint_cleanup_and_retries() {
        let (mut app, ctx, dir) = recovery_app("shutdown-cleanup");
        app.run("file.new", json!({})).unwrap();
        app.run("file.saveAs", json!({"path": dir.join("saved.pagenor")})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        app.prepare_shutdown().unwrap();
        let uid = pagenor_engine::recovery::list(&dir)[0].0;
        let doc = dir.join(format!("{uid}.pagenor"));
        app.run("edit.undo", json!({})).unwrap();
        assert!(!app.session.doc().unwrap().is_dirty());
        std::fs::remove_file(&doc).unwrap();
        std::fs::create_dir(&doc).unwrap();
        let output = close_frame(&mut app, &ctx);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(pagenor_engine::recovery::needs_save(&app.session));
        std::fs::remove_dir(&doc).unwrap();
        let output = close_frame(&mut app, &ctx);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(app.session.documents().is_empty() && app.ui.home && !app.closing);
        assert!(!pagenor_engine::recovery::needs_save(&app.session));
        assert!(pagenor_engine::recovery::list(&dir).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn quit_command_and_control_routes_report_failures_before_requesting_close() {
        let (mut app, ctx, dir) = recovery_app("quit-command");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        app.session.recovery_dir = None;
        assert!(control::all_commands(&app).as_array().unwrap().iter().any(|v| v["id"] == "app.quit"));
        for (method, params) in [
            ("app.quit", json!({})),
            ("ui.menu.invoke", json!({"command": "app.quit"})),
            ("engine.execute", json!({"command": "app.quit", "params": {}})),
        ] {
            let (req, _) = ControlRequest::new(method, params);
            let control::Outcome::Done(reply) = control::handle(&mut app, &ctx, &req) else { panic!("expected synchronous quit response") };
            assert_eq!(reply["ok"], false);
            assert!(!app.quit_requested);
        }
        app.session.recovery_dir = Some(dir.clone());
        let (req, _) = ControlRequest::new("app.quit", json!({}));
        let control::Outcome::Done(reply) = control::handle(&mut app, &ctx, &req) else { panic!("expected synchronous quit response") };
        assert_eq!(reply["ok"], true);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.logic(ui.ctx()));
        output.textures_delta.clear();
        assert!(!output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::Close));
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "closeDocument");
        assert_eq!(pagenor_engine::recovery::list(&dir).len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn close_guard_catches_edits_and_write_failures_after_logic() {
        let (mut app, ctx, dir) = recovery_app("late-close-edit");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        app.run("app.quit", json!({})).unwrap();
        // An edit can arrive after the quit command and before its viewport close event.
        app.run("frame.create", json!({"rect": [20, 20, 80, 80]})).unwrap();
        let mut raw = egui::RawInput { time: Some(1.0), ..Default::default() };
        raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        let mut output = ctx.run_ui(raw, |ui| {
            app.logic(ui.ctx());
            let uid = pagenor_engine::recovery::list(&dir)[0].0;
            let meta = dir.join(format!("{uid}.json"));
            std::fs::remove_file(&meta).unwrap();
            std::fs::create_dir(&meta).unwrap();
            app.run("frame.create", json!({"rect": [30, 30, 70, 70]})).unwrap();
            app.handle_close_request(ui.ctx());
        });
        output.textures_delta.clear();
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose));
        let uid = pagenor_engine::recovery::list(&dir)[0].0;
        std::fs::remove_dir(dir.join(format!("{uid}.json"))).unwrap();
        close_frame(&mut app, &ctx);
        let mut restarted = Session::new();
        pagenor_engine::recovery::open(&mut restarted, &dir).unwrap();
        assert_eq!(restarted.doc().unwrap().doc, app.session.doc().unwrap().doc);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn secondary_window_close_does_not_checkpoint_or_cancel() {
        let (mut app, ctx, dir) = recovery_app("secondary-close");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        let secondary = egui::ViewportId::from_hash_of("secondary");
        let mut raw = egui::RawInput { viewport_id: secondary, time: Some(1.0), ..Default::default() };
        raw.viewports.insert(
            secondary,
            egui::ViewportInfo { parent: Some(egui::ViewportId::ROOT), events: vec![egui::ViewportEvent::Close], ..Default::default() },
        );
        let mut output = ctx.run_ui(raw, |ui| app.logic(ui.ctx()));
        output.textures_delta.clear();
        assert!(output.viewport_output.values().all(|v| !v.commands.contains(&egui::ViewportCommand::CancelClose)));
        assert!(pagenor_engine::recovery::list(&dir).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recovery_timer_removes_checkpoint_after_undo_to_saved_state() {
        let (mut app, ctx, dir) = recovery_app("undo-clean");
        app.run("file.new", json!({})).unwrap();
        app.run("file.saveAs", json!({"path": dir.join("saved.pagenor")})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        logic_at(&mut app, &ctx, 31.0);
        assert_eq!(pagenor_engine::recovery::list(&dir).len(), 1);
        app.run("edit.undo", json!({})).unwrap();
        assert!(!app.session.doc().unwrap().is_dirty());
        logic_at(&mut app, &ctx, 62.0);
        assert!(pagenor_engine::recovery::list(&dir).is_empty(), "clean undo must not resurrect an old edit after restart");
        let mut restarted = Session::new();
        assert!(pagenor_engine::recovery::open(&mut restarted, &dir).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recovery_timer_bounds_oversized_interval_from_preferences() {
        let (mut app, ctx, dir) = recovery_app("interval-overflow");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        app.run("prefs.set", json!({"recoveryMinutes": 1e308})).unwrap();
        logic_at(&mut app, &ctx, 3601.0);
        assert_eq!(pagenor_engine::recovery::list(&dir).len(), 1, "finite preferences must not overflow into a disabled timer");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recovery_timer_obeys_default_and_minimum_deadlines() {
        for (name, minutes, deadline) in [("default-deadline", 0.5, 30.0), ("minimum-deadline", 0.0, 5.0)] {
            let (mut app, ctx, dir) = recovery_app(name);
            app.session.prefs.recovery_minutes = minutes;
            app.run("file.new", json!({})).unwrap();
            logic_at(&mut app, &ctx, deadline + 1.0);
            assert!(pagenor_engine::recovery::list(&dir).is_empty(), "clean documents need no snapshot");
            app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
            // Use a fresh clock origin after the clean frame above.
            app.last_recovery = deadline + 1.0;
            logic_at(&mut app, &ctx, 2.0 * deadline + 0.9);
            assert!(pagenor_engine::recovery::list(&dir).is_empty(), "not before the deadline");
            logic_at(&mut app, &ctx, 2.0 * deadline + 1.0);
            assert_eq!(pagenor_engine::recovery::list(&dir).len(), 1, "save exactly at the deadline");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recovery_timer_reports_failure_preserves_checkpoint_and_retries_on_schedule() {
        let (mut app, ctx, dir) = recovery_app("retry");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        logic_at(&mut app, &ctx, 30.0);
        let uid = pagenor_engine::recovery::list(&dir)[0].0;
        let doc = dir.join(format!("{uid}.pagenor"));
        let meta = dir.join(format!("{uid}.json"));
        let previous = std::fs::read(&doc).unwrap();
        let metadata = std::fs::read(&meta).unwrap();
        app.run("frame.create", json!({"rect": [0, 0, 20, 20]})).unwrap();
        std::fs::remove_file(&meta).unwrap();
        std::fs::create_dir(&meta).unwrap();
        logic_at(&mut app, &ctx, 60.0);
        assert!(app.ui.status.starts_with("Couldn't write recovery data:"));
        assert_eq!(std::fs::read(&doc).unwrap(), previous);
        assert!(app.session.doc().unwrap().is_dirty());
        std::fs::remove_dir(&meta).unwrap();
        std::fs::write(&meta, metadata).unwrap();
        logic_at(&mut app, &ctx, 60.1);
        assert_eq!(std::fs::read(&doc).unwrap(), previous, "no busy-loop retry immediately after a failure");
        assert_eq!(app.last_recovery, 60.0);
        logic_at(&mut app, &ctx, 90.0);
        assert_eq!(app.ui.status, "Recovery is up to date.");
        assert_eq!(pagenor_engine::cmd::from_bytes(&std::fs::read(doc).unwrap()).unwrap(), *app.session.doc().unwrap().doc);
        assert_eq!(pagenor_engine::recovery::list(&dir).len(), 1, "retry retains the owned key");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recovery_timer_handles_nonfinite_preferences_and_reset_clocks() {
        for (name, minutes) in [("nan-interval", f64::NAN), ("infinite-interval", f64::INFINITY), ("negative-infinite-interval", f64::NEG_INFINITY)] {
            let (mut app, ctx, dir) = recovery_app(name);
            app.session.prefs.recovery_minutes = minutes;
            app.run("file.new", json!({})).unwrap();
            app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
            app.last_recovery = f64::NAN;
            app.recovery_tick(&ctx, 2.0);
            assert_eq!(app.last_recovery, 2.0);
            app.last_recovery = 100.0;
            app.recovery_tick(&ctx, 3.0);
            assert_eq!(app.last_recovery, 3.0, "reset clocks cannot indefinitely postpone recovery");
            app.recovery_tick(&ctx, f64::INFINITY);
            assert_eq!(app.last_recovery, 3.0);
            app.recovery_tick(&ctx, 32.9);
            assert!(pagenor_engine::recovery::list(&dir).is_empty());
            app.recovery_tick(&ctx, 33.0);
            assert_eq!(pagenor_engine::recovery::list(&dir).len(), 1, "nonfinite intervals fall back to 30 seconds");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recovery_timer_handles_multiple_documents_and_preserves_unclaimed_files() {
        let (mut app, ctx, dir) = recovery_app("multiple");
        for _ in 0..2 {
            app.run("file.new", json!({})).unwrap();
            app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        }
        let unknown = dir.join(format!("{}.pagenor", u64::MAX));
        std::fs::write(&unknown, b"pending unreadable entry").unwrap();
        logic_at(&mut app, &ctx, 30.0);
        assert_eq!(pagenor_engine::recovery::list(&dir).len(), 3);
        app.session.set_active(0);
        app.run("edit.undo", json!({})).unwrap();
        app.run("file.new", json!({})).unwrap(); // Active document is clean; inactive dirty document still needs recovery.
        logic_at(&mut app, &ctx, 60.0);
        assert_eq!(pagenor_engine::recovery::list(&dir).len(), 2);
        assert_eq!(std::fs::read(&unknown).unwrap(), b"pending unreadable entry");
        app.session.set_active(1);
        app.run("edit.undo", json!({})).unwrap();
        logic_at(&mut app, &ctx, 90.0);
        assert_eq!(pagenor_engine::recovery::list(&dir).len(), 1);
        assert!(!pagenor_engine::recovery::needs_save(&app.session), "unclaimed files do not schedule clean-session recovery");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn recovery_timer_schedules_idle_wakeup_and_leaves_disabled_recovery_alone() {
        let (mut app, ctx, dir) = recovery_app("wakeup");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [10, 10, 100, 100]})).unwrap();
        // Settle egui's initial repaints; do not run the font or caret animation logic.
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
            output.textures_delta.clear();
        }
        let mut output = ctx.run_ui(egui::RawInput { time: Some(1.0), ..Default::default() }, |ui| app.recovery_tick(ui.ctx(), 1.0));
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        output.textures_delta.clear();
        assert!(delay.as_secs_f64() > 28.0 && delay.as_secs_f64() <= 29.0, "recovery itself schedules the next frame");
        app.session.recovery_dir = None;
        app.recovery_tick(&ctx, 100.0);
        assert_eq!(app.last_recovery, 0.0);
        assert!(pagenor_engine::recovery::list(&dir).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn host_clipboard_paste_is_one_reversible_edit_and_explicit_text_bypasses_the_host() {
        for command in ["edit.paste", "edit.pasteWithoutFormatting"] {
            let host = "தமிழ் 👩‍💻\r\nاردو";
            let services = Services { clipboard_text: Some(Box::new(move || Some(host.into()))), ..Default::default() };
            let mut app = DesignApp::new(Session::new(), services);
            app.run("file.new", json!({})).unwrap();
            let frame = app.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": "A界B"})).unwrap();
            let story = pagenor_doc::StoryId(frame["story"].as_u64().unwrap());
            app.run("text.select", json!({"story": story.0, "anchor": 1, "focus": 4})).unwrap();
            let selection = app.session.doc().unwrap().selection.clone();
            let undo = app.session.doc().unwrap().history.undo.len();
            app.run(command, json!({})).unwrap();
            let text = format!("A{}B", host.replace("\r\n", "\n"));
            assert_eq!(app.session.doc().unwrap().doc.story(story).unwrap().text, text);
            assert_eq!(app.session.doc().unwrap().history.undo.len(), undo + 1);
            app.run("edit.undo", json!({})).unwrap();
            assert_eq!(app.session.doc().unwrap().doc.story(story).unwrap().text, "A界B");
            assert_eq!(app.session.doc().unwrap().selection, selection);
            app.run("edit.redo", json!({})).unwrap();
            assert_eq!(app.session.doc().unwrap().doc.story(story).unwrap().text, text);
            app.run("edit.undo", json!({})).unwrap();
            app.services.clipboard_text = Some(Box::new(|| panic!("explicit paste text must not read the host")));
            app.run(command, json!({"text": "Explicit हिन्दी"})).unwrap();
            assert_eq!(app.session.doc().unwrap().doc.story(story).unwrap().text, "AExplicit हिन्दीB");
        }
    }

    #[test]
    fn menu_and_control_copy_cut_emit_unicode_to_the_platform_clipboard() {
        for command in ["edit.copy", "edit.cut"] {
            for route in ["menu", "control", "native"] {
                let mut app = DesignApp::new(Session::new(), Services::default());
                let ctx = egui::Context::default();
                app.run("file.new", json!({})).unwrap();
                let text = "café e\u{301} தமிழ் తెలుగు 👩🏽‍💻\nSecond line";
                let frame = app.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": text})).unwrap();
                let story = pagenor_doc::StoryId(frame["story"].as_u64().unwrap());
                app.run("text.select", json!({"story": story.0, "anchor": 0, "focus": text.len()})).unwrap();
                let before = app.session.doc().unwrap().doc.clone();
                let selection = app.session.doc().unwrap().selection.clone();
                let undo = app.session.doc().unwrap().history.undo.len();
                let journal = app.session.journal.len();
                if route == "control" {
                    let (req, _) = ControlRequest::new("engine.execute", json!({"command": command, "params": {}}));
                    let control::Outcome::Done(reply) = control::handle(&mut app, &ctx, &req) else { panic!("expected command result") };
                    assert_eq!(reply["ok"], true);
                } else if route == "native" {
                    menus::activate_native(&mut app, &ctx, command, &Value::Null);
                } else {
                    menus::activate(&mut app, command, &Value::Null);
                }
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.logic(ui.ctx()));
                output.textures_delta.clear();
                let copied: Vec<_> = output
                    .platform_output
                    .commands
                    .iter()
                    .filter_map(|c| match c {
                        egui::OutputCommand::CopyText(t) => Some(t.as_str()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(copied, [text], "{command}, route={route}: all command routes must reach the host clipboard once");
                if command == "edit.copy" {
                    assert_eq!(app.session.doc().unwrap().doc, before);
                    assert_eq!(app.session.doc().unwrap().history.undo.len(), undo);
                } else {
                    assert_eq!(app.session.doc().unwrap().history.undo.len(), undo + 1);
                    assert_eq!(app.session.journal.len(), journal + 1);
                    assert!(app.session.doc().unwrap().doc.story(story).unwrap().text.is_empty());
                    app.run("edit.undo", json!({})).unwrap();
                    assert_eq!(app.session.doc().unwrap().doc, before);
                    assert_eq!(app.session.doc().unwrap().selection, selection);
                }
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.logic(ui.ctx()));
                output.textures_delta.clear();
                assert!(
                    !output.platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(_))),
                    "do not rewrite the clipboard every frame"
                );
            }
        }
    }

    #[test]
    fn canvas_copy_cut_emit_once_through_the_shared_clipboard_bridge() {
        for event in [egui::Event::Copy, egui::Event::Cut] {
            let ctx = egui::Context::default();
            let mut app = DesignApp::new(Session::new(), Services::default());
            app.run("file.new", json!({})).unwrap();
            let text = "Canvas café தமிழ்";
            let frame = app.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": text})).unwrap();
            app.run("text.select", json!({"story": frame["story"], "anchor": 0, "focus": text.len()})).unwrap();
            app.session.set_tool("type");
            let undo = app.session.doc().unwrap().history.undo.len();
            for events in [vec![], vec![], vec![event.clone()]] {
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 750.0))),
                    events,
                    ..Default::default()
                };
                let has_event = !raw.events.is_empty();
                let mut output = ctx.run_ui(raw, |ui| {
                    app.logic(ui.ctx());
                    app.ui(ui);
                });
                output.textures_delta.clear();
                let copied: Vec<_> = output
                    .platform_output
                    .commands
                    .iter()
                    .filter_map(|c| match c {
                        egui::OutputCommand::CopyText(t) => Some(t.as_str()),
                        _ => None,
                    })
                    .collect();
                if has_event {
                    assert_eq!(copied, [text]);
                } else {
                    assert!(copied.is_empty());
                }
            }
            assert_eq!(app.session.doc().unwrap().history.undo.len(), undo + usize::from(matches!(event, egui::Event::Cut)));
        }
    }

    #[test]
    fn queued_copy_is_used_for_same_batch_paste_then_external_clipboard_is_read() {
        let ctx = egui::Context::default();
        let mut app = DesignApp::new(Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        let text = "தமிழ்";
        let frame = app.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": text})).unwrap();
        let story = pagenor_doc::StoryId(frame["story"].as_u64().unwrap());
        app.run("text.select", json!({"story": story.0, "anchor": 0, "focus": text.len()})).unwrap();
        app.run("edit.copy", json!({})).unwrap();
        app.run("text.select", json!({"story": story.0, "anchor": text.len(), "focus": text.len()})).unwrap();
        app.services.clipboard_text = Some(Box::new(|| panic!("same-batch copy must precede stale OS clipboard text")));
        app.run("edit.paste", json!({})).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.story(story).unwrap().text, format!("{text}{text}"));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.logic(ui.ctx()));
        output.textures_delta.clear();
        assert_eq!(output.platform_output.commands.iter().filter(|c| matches!(c, egui::OutputCommand::CopyText(_))).count(), 1);
        app.services.clipboard_text = Some(Box::new(|| Some(" External café".into())));
        app.run("edit.pasteWithoutFormatting", json!({})).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.story(story).unwrap().text, format!("{text}{text} External café"));
    }

    #[test]
    fn object_copy_publishes_ownership_and_failed_copy_cut_leave_it_unchanged() {
        let ctx = egui::Context::default();
        let mut app = DesignApp::new(Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        assert!(app.run("edit.copy", json!({})).is_err());
        assert!(app.run("edit.cut", json!({})).is_err());
        let frame = app.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Text"})).unwrap();
        app.run("text.select", json!({"story": frame["story"], "anchor": 0, "focus": 4})).unwrap();
        app.run("edit.copy", json!({})).unwrap();
        // A newer object copy publishes ownership; its payload stays in the session.
        app.run("frame.create", json!({"rect": [20, 20, 60, 60]})).unwrap();
        app.run("edit.copy", json!({})).unwrap();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.logic(ui.ctx()));
        output.textures_delta.clear();
        assert!(
            output
                .platform_output
                .commands
                .iter()
                .any(|c| matches!(c, egui::OutputCommand::CopyText(text) if text.starts_with("Pagenor object clipboard ")))
        );
        app.run("edit.paste", json!({})).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.spreads.iter().map(|s| s.items.len()).sum::<usize>(), 3);
    }

    /// The Control panel's two-row groups were centred as if they were one row tall, so the second
    /// row hung below the panel and was cut off.
    #[test]
    fn control_bar_shows_its_second_row() {
        use egui_kittest::kittest::Queryable as _;
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Services::default());
        app.run("file.newSample", json!({})).unwrap();
        app.ui.control_bar = true;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        let bar = egui::containers::panel::PanelState::load(&h.ctx, egui::Id::new("control_bar")).unwrap().outer_rect;
        assert!(bar.height() > 40.0, "{bar:?}");
        let rows: Vec<egui::Rect> = h.query_all_by_label("Y:").map(|n| n.rect()).filter(|r| bar.contains(r.left_top())).collect();
        assert_eq!(rows.len(), 1, "the Y: caption of the Control panel");
        assert!(rows[0].bottom() <= bar.bottom(), "Y: caption {:?} hangs below the Control panel {bar:?}", rows[0]);
    }

    #[test]
    fn key_names_sent_as_text_are_dropped() {
        let text = |t: &str| egui::Event::Text(t.to_string());
        let events = || {
            vec![
                text("AltGraph"),
                text("é"),
                text("Dead"),
                text("A"),
                text("Unidentified"),
                text("ß"),
                text("AudioVolumeUp"),
                text("ab"),
                text("Æ"),
                text("Hello"),
                text("Copy"),
                text("Print"),
                text("தமிழ்"),
            ]
        };
        let mut raw = egui::RawInput { events: events(), ..Default::default() };
        drop_key_name_text(&mut raw, false);
        assert_eq!(
            raw.events,
            vec![text("é"), text("A"), text("ß"), text("ab"), text("Æ"), text("Hello"), text("Copy"), text("Print"), text("தமிழ்")]
        );
        // A focused text field gets its text from input events, which can be whole words.
        let mut raw = egui::RawInput { events: events(), ..Default::default() };
        drop_key_name_text(&mut raw, true);
        assert_eq!(raw.events, events());
    }

    #[test]
    fn opening_missing_fonts_offers_repeated_replacement_and_keeps_errors_visible() {
        let mut app = DesignApp::new(Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect":[0,0,200,200], "content":"text", "text":"Sample"})).unwrap();
        let d = std::sync::Arc::make_mut(&mut app.session.doc_mut().unwrap().doc);
        let sid = *d.stories.keys().next().unwrap();
        d.story_mut(sid).unwrap().format_chars(0..6, |f| {
            f.over.font_family = Some("Unavailable Test Family".into());
            f.over.font_style = Some("Regular".into());
        });
        let path = std::env::temp_dir().join(format!("pagenor-font-open-{}.pagenor", std::process::id()));
        app.run("file.save", json!({"path":path})).unwrap();
        app.run("file.open", json!({"path":path})).unwrap();
        let dialog = app.ui.dialog.as_mut().unwrap();
        assert_eq!(dialog.id, "findFont");
        assert_eq!(dialog.fields["onOpen"], true);
        dialog.fields.insert("family".into(), json!("Unavailable Test Family"));
        dialog.fields.insert("style".into(), json!("Regular"));
        dialog.fields.insert("toFamily".into(), json!("Unavailable Target"));
        dialog.fields.insert("toStyle".into(), json!("Regular"));
        assert!(dialogs::confirm(&mut app).is_err());
        assert!(app.ui.dialog.as_ref().unwrap().fields.contains_key("error"));
        app.ui.dialog.as_mut().unwrap().fields.insert("toFamily".into(), json!("Source Sans 3"));
        dialogs::confirm(&mut app).unwrap();
        assert!(!app.ui.dialog.as_ref().unwrap().fields.contains_key("_fonts"));
        assert!(app.run("font.list", json!({})).unwrap().as_array().unwrap().iter().all(|f| f["missing"] == false));
        app.ui.dialog = None;
        app.run("file.save", json!({"path":path})).unwrap();
        app.run("file.open", json!({"path":path})).unwrap();
        assert!(app.ui.dialog.is_none());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn font_replacement_dialog_refreshes_after_catalogue_generation_and_manual_rescan() {
        let mut app = DesignApp::new(Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect":[72,72,200,200], "content":"text", "text":"Sample"})).unwrap();
        let document = app.session.doc().unwrap().doc.clone();
        app.ui.dialog = Some(dialogs::Dialog::new(
            "findFont",
            json!({
                "_fonts":[{"family":"Stale Font","style":"Regular","missing":true}], "_fontKey":"Stale Font\nRegular"
            }),
        ));
        app.font_generation = u64::MAX; // A changed published catalogue; no OS activation changes.
        let mut h = crate::test_window::open(app, egui::vec2(1440.0, 900.0));
        let d = h.state().app.ui.dialog.as_ref().unwrap();
        assert!(d.fields["_fonts"].as_array().unwrap().iter().all(|font| font["family"] != "Stale Font"));
        assert_ne!(d.fields["_fontKey"], "Stale Font\nRegular");
        assert!(std::sync::Arc::ptr_eq(&document, &h.state().app.session.doc().unwrap().doc));
        h.state_mut().app.run("font.rescan", json!({})).unwrap();
        let d = h.state().app.ui.dialog.as_ref().unwrap();
        assert!(!d.fields.contains_key("_fonts"));
        assert!(!d.fields.contains_key("_fontKey"));
        assert!(std::sync::Arc::ptr_eq(&document, &h.state().app.session.doc().unwrap().doc));
    }

    #[test]
    fn snap_view_uses_the_saved_switches() {
        let mut ui = UiState::default();
        assert!(ui.snap_view().snap_to_guides);
        assert!(!ui.snap_view().snap_to_document_grid);
        assert_eq!(ui.snap_view().zone_px, 4.0);
        ui.snap_to_guides = false;
        ui.snap_zone = 0.0;
        assert!(!ui.snap_view().snap_to_guides);
        assert_eq!(ui.snap_view().zone_px, 0.0);
    }

    /// A temporary file named `name` whose bytes aren't a document or a graphic.
    fn unreadable_file(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("pagenor-ui-{}-{name}", std::process::id()));
        std::fs::write(&path, b"neither a document nor a graphic").unwrap();
        path
    }

    /// The open alert dialog: (title, message).
    fn alert(app: &DesignApp) -> (String, String) {
        let d = app.ui.dialog.as_ref().expect("an alert is open");
        assert_eq!(d.id, "alert");
        (d.fields["title"].as_str().unwrap().to_string(), d.fields["message"].as_str().unwrap().to_string())
    }

    #[test]
    fn dropped_documents_open_and_the_rest_is_placed() {
        for name in ["a.pagenor", "B.IDML", "a.indd", "Ramsha.P65", "book.pmd", "template.pmt", "template.t65", "book.PM7"] {
            assert!(opens_as_document(name), "{name}");
        }
        for name in ["a.png", "b.pdf", "idml.txt", "c.idml.zip"] {
            assert!(!opens_as_document(name), "{name}");
        }
    }

    #[test]
    fn dropping_an_unreadable_file_alerts() {
        // A document opens, so it says it can't be opened.
        let path = unreadable_file("broken.pagenor");
        let mut app = DesignApp::new(Session::new(), Services::default());
        let r = app.open_dropped(&path.to_string_lossy());
        let _ = std::fs::remove_file(&path);
        let e = r.unwrap_err();
        let (title, message) = alert(&app);
        assert_eq!(title, "Can't Open the File", "a document opens, it isn't placed");
        assert_eq!(message, e);
        assert!(app.ui.status.contains(&e), "the status line says it too");
        assert!(app.session.documents().is_empty());
        dialogs::confirm(&mut app).unwrap();
        assert!(app.ui.dialog.is_none(), "OK closes the alert");
        // Anything else is placed, so it says it can't be placed.
        app.run("file.new", json!({})).unwrap();
        let path = unreadable_file("notes.xyz");
        let r = app.open_dropped(&path.to_string_lossy());
        let _ = std::fs::remove_file(&path);
        let e = r.unwrap_err();
        assert_eq!(alert(&app), ("Can't Place the File".to_string(), e));
    }

    #[test]
    fn file_open_failures_show_an_alert() {
        let path = unreadable_file("open.pagenor");
        let picked = path.to_string_lossy().to_string();
        let services = Services { pick_open: Some(Box::new(move |_| Some(picked.clone()))), ..Default::default() };
        let mut app = DesignApp::new(Session::new(), services);
        let e = app.run("app.openDialog", json!({})).unwrap_err();
        assert_eq!(alert(&app), ("Can't Open the File".to_string(), e));
        // Placing it says so too.
        app.ui.dialog = None;
        app.run("file.new", json!({})).unwrap();
        let e = app.run("app.placeDialog", json!({})).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert_eq!(alert(&app), ("Can't Place the File".to_string(), e));
    }

    #[test]
    fn other_command_errors_stay_in_the_status_line() {
        let mut app = DesignApp::new(Session::new(), Services::default());
        assert!(app.run("file.open", json!({"path": "/nonexistent/x.pagenor"})).is_err());
        assert!(app.ui.dialog.is_none(), "a scripted file.open doesn't raise an alert");
        assert!(!app.ui.status.is_empty());
    }

    /// Copied objects were pasted on the first spread whatever page was in view.
    #[test]
    fn paste_lands_on_the_spread_in_view() {
        let mut app = DesignApp::new(Session::new(), Services::default());
        app.run("file.new", json!({"pages": 3, "facingPages": false})).unwrap();
        let id = app.run("frame.create", json!({"rect": [36, 36, 136, 136]})).unwrap()["id"].clone();
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        app.run("edit.copy", json!({})).unwrap();
        let pasted_on = |app: &DesignApp| {
            let st = app.session.active().unwrap();
            st.doc.find(st.selection.items[0]).unwrap().spread
        };
        // Nothing is in view before the canvas is laid out: the first spread, as in a script.
        app.run("edit.paste", json!({})).unwrap();
        assert_eq!(pasted_on(&app), pagenor_doc::SpreadRef::Doc(0));
        app.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0)));
        canvas::go_to_page(&mut app, 2);
        menus::activate(&mut app, "edit.pasteInPlace", &Value::Null);
        assert_eq!(pasted_on(&app), pagenor_doc::SpreadRef::Doc(2));
        canvas::go_to_page(&mut app, 1);
        app.run("edit.paste", json!({})).unwrap();
        assert_eq!(pasted_on(&app), pagenor_doc::SpreadRef::Doc(1));
        // A parent spread while parents are edited.
        app.run("layout.parents.edit", json!({"on": true})).unwrap();
        app.run("edit.paste", json!({})).unwrap();
        assert_eq!(pasted_on(&app), pagenor_doc::SpreadRef::Parent(0));
        // With an insertion point Paste still goes into the text, where the object is anchored.
        let story = app.run("frame.create", json!({"rect": [36, 200, 300, 400], "content": "text", "text": "ab"})).unwrap()["story"].clone();
        app.run("text.select", json!({"story": story, "anchor": 2})).unwrap();
        assert_eq!(app.run("edit.paste", json!({})).unwrap()["anchored"], 1);
    }
}

/// The whole window in a headless test harness, at a chosen window size.
#[cfg(test)]
pub(crate) mod test_window {
    use egui_kittest::Harness;

    pub struct Window {
        pub app: crate::DesignApp,
        ready: bool,
    }

    /// The window at `size` with a new document open.
    pub fn open(app: crate::DesignApp, size: egui::Vec2) -> Harness<'static, Window> {
        open_with_step_dt(app, size, 0.25)
    }

    pub fn open_with_step_dt(mut app: crate::DesignApp, size: egui::Vec2, step_dt: f32) -> Harness<'static, Window> {
        if app.session.active().is_none() {
            app.run("file.new", serde_json::json!({})).unwrap();
        }
        let mut h = Harness::builder().with_size(size).with_step_dt(step_dt).with_max_steps(1000).build_ui_state(
            |ui, w: &mut Window| {
                // The builder runs a frame before the texture size can be raised: skip it.
                if !w.ready {
                    return;
                }
                let ctx = ui.ctx().clone();
                w.app.logic(&ctx);
                w.app.ui(ui);
            },
            Window { app, ready: false },
        );
        h.input_mut().max_texture_side = Some(8192);
        h.state_mut().ready = true;
        h.run_steps(6);
        h
    }

    /// A primary click at `pos`, then a few frames.
    pub fn click_at(h: &mut Harness<'static, Window>, pos: egui::Pos2) {
        h.hover_at(pos);
        h.drag_at(pos);
        h.drop_at(pos);
        h.run_steps(4);
    }
    /// The mouse wheel turned over `pos`: positive `delta` moves the content right and down.
    pub fn wheel(h: &mut Harness<'static, Window>, pos: egui::Pos2, delta: egui::Vec2) {
        h.hover_at(pos);
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(10);
    }

    /// The outer rect of a side or top panel, from egui's memory.
    pub fn panel_rect(h: &Harness<'static, Window>, id: &str) -> egui::Rect {
        egui::containers::panel::PanelState::load(&h.ctx, egui::Id::new(id)).map(|s| s.outer_rect).unwrap()
    }
}

#[cfg(test)]
mod browser_import_tests {
    use super::*;

    fn app() -> DesignApp {
        let mut app = DesignApp::new(Session::new(), Services { inbox: Some(Inbox::default()), ..Default::default() });
        app.run("file.new", json!({"title": "A"})).unwrap();
        app
    }
    fn deliver(app: &mut DesignApp, request: ImportRequest, name: &str, bytes: Vec<u8>) {
        app.services.inbox.as_ref().unwrap().lock().unwrap().push(ImportedFile { request, name: name.into(), bytes });
        app.drain_inbox();
    }
    fn image() -> Vec<u8> {
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#ff0000"/></svg>"##.to_vec()
    }
    fn pdf_pages(count: usize) -> Vec<u8> {
        let kids = (0..count).map(|i| format!("{} 0 R", 3 + i * 2)).collect::<Vec<_>>().join(" ");
        let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string(), format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>")];
        for (i, color) in ["1 0 0", "0 1 0", "0 0 1"].iter().take(count).enumerate() {
            let content = format!("{color} rg 0 0 200 200 re f\n");
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents {} 0 R >>", 4 + i * 2));
            objects.push(format!("<< /Length {} >>\nstream\n{content}endstream", content.len()));
        }
        let mut result = "%PDF-1.4\n".to_string();
        let mut offsets = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            offsets.push(result.len());
            result.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
        }
        let xref = result.len();
        result.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1));
        for offset in offsets {
            result.push_str(&format!("{offset:010} 00000 n \n"));
        }
        result.push_str(&format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1));
        result.into_bytes()
    }
    fn pdf() -> Vec<u8> {
        pdf_pages(3)
    }

    #[test]
    fn picker_receives_context_before_returning_and_cancel_does_not_edit() {
        let captured = std::sync::Arc::new(std::sync::Mutex::new(None));
        let copy = captured.clone();
        let mut app = app();
        app.services.open_async = Some(Box::new(move |request| *copy.lock().unwrap() = Some(request)));
        let uid = app.session.doc().unwrap().uid;
        app.pick_and_open("place").unwrap();
        app.run("file.new", json!({"title": "B"})).unwrap();
        let request = captured.lock().unwrap().take().unwrap();
        assert_eq!(request.purpose, "place");
        assert_eq!(request.target, Some(uid));
        assert!(app.session.documents().iter().all(|d| d.doc.assets.is_empty()));
        deliver(&mut app, request, "broken.pdf", b"not a PDF".to_vec());
        assert!(app.session.documents().iter().all(|d| d.doc.assets.is_empty()));
        assert!(app.pending_pdf.is_none());
    }

    #[test]
    fn delayed_place_activates_original_document_and_undo_belongs_to_it() {
        let mut app = app();
        let request = app.import_request("place");
        app.run("file.new", json!({"title": "B"})).unwrap();
        deliver(&mut app, request, "red.svg", image());
        assert_eq!(app.session.active_index(), Some(0));
        assert_eq!(app.session.documents()[0].doc.assets.len(), 1);
        assert!(app.session.documents()[1].doc.assets.is_empty());
        app.run("edit.undo", json!({})).unwrap();
        assert!(app.session.doc().unwrap().doc.assets.is_empty());
        app.run("edit.redo", json!({})).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.assets.len(), 1);
    }

    #[test]
    fn closed_target_is_not_replaced_by_a_reused_tab_index() {
        let mut app = app();
        let request = app.import_request("place");
        app.run("file.close", json!({})).unwrap();
        app.run("file.new", json!({"title": "replacement"})).unwrap();
        deliver(&mut app, request, "red.svg", image());
        assert!(app.session.doc().unwrap().doc.assets.is_empty());
    }

    #[test]
    fn closing_earlier_tab_does_not_shift_import_target() {
        let mut app = app();
        app.run("file.new", json!({"title": "target"})).unwrap();
        let request = app.import_request("place");
        app.run("file.new", json!({"title": "other"})).unwrap();
        app.run("file.close", json!({"index": 0})).unwrap();
        deliver(&mut app, request, "red.svg", image());
        assert_eq!(app.session.doc().unwrap().doc.title, "target");
        assert_eq!(app.session.documents()[0].doc.assets.len(), 1);
        assert!(app.session.documents()[1].doc.assets.is_empty());
    }

    #[test]
    fn layout_place_and_open_preserve_explicit_intent() {
        let mut source = Session::new();
        source.execute("file.new", &json!({"title": "source"})).unwrap();
        source.execute("frame.create", &json!({"rect": [10, 10, 50, 50], "content": "text", "text": "placed"})).unwrap();
        let native = pagenor_engine::cmd::to_bytes(&source.doc().unwrap().doc).unwrap();
        let idml = pagenor_idml::export_idml(&source.doc().unwrap().doc);
        for (name, bytes) in [("source.pagenor", native), ("source.idml", idml)] {
            let mut app = app();
            let request = app.import_request("place");
            deliver(&mut app, request, name, bytes.clone());
            assert_eq!(app.session.documents().len(), 1);
            assert_eq!(app.session.doc().unwrap().doc.title, "A");
            assert!(app.session.doc().unwrap().doc.stories.values().any(|s| s.text == "placed"));
            app.run("edit.undo", json!({})).unwrap();
            assert!(app.session.doc().unwrap().doc.stories.is_empty());
            app.run("edit.redo", json!({})).unwrap();
            assert!(!app.session.doc().unwrap().doc.stories.is_empty());
            let request = app.import_request("open");
            deliver(&mut app, request, name, bytes);
            assert_eq!(app.session.documents().len(), 2);
        }
    }

    #[test]
    fn pdf_options_keep_bytes_target_and_selected_page() {
        let mut app = app();
        let bytes = pdf();
        let request = app.import_request("place");
        deliver(&mut app, request, "three.pdf", bytes.clone());
        assert!(app.session.doc().unwrap().doc.assets.is_empty());
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "pdfImport");
        app.run("file.new", json!({"title": "B"})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("page".into(), json!("2"));
        dialogs::confirm(&mut app).unwrap();
        assert_eq!(app.session.active_index(), Some(0));
        let asset = app.session.doc().unwrap().doc.assets.values().next().unwrap();
        assert_eq!(asset.page, 1);
        assert_eq!(*asset.data, bytes);
        assert!(app.pending_pdf.is_none());
        assert!(app.session.documents()[1].doc.assets.is_empty());
        let exported = app.run("file.exportPdf", json!({})).unwrap();
        let exported = pagenor_engine::cmd::base64_decode(exported["base64"].as_str().unwrap());
        let pixels = pagenor_render::render_pdf_page(&exported, 0, 400).unwrap();
        assert!(pixels.data().iter().filter(|p| p.g > 240 && p.r < 10 && p.b < 10).count() > 1000);
        assert_eq!(pixels.data().iter().filter(|p| p.r > 240 && p.g < 10 && p.b < 10).count(), 0);
    }

    #[test]
    fn pdf_options_reject_oversized_page_without_editing() {
        let mut app = app();
        for page in [0_u64, 4, 4_294_967_296, 4_294_967_297, u64::MAX] {
            let request = app.import_request("place");
            deliver(&mut app, request, "three.pdf", pdf());
            app.ui.dialog.as_mut().unwrap().fields.insert("page".into(), json!(page.to_string()));
            // The backend rejects zero too; positive invalid pages consume/cancel the staged payload.
            if page == 0 {
                assert!(app.confirm_pdf_import(page, "crop".into()).is_err());
            } else {
                assert!(dialogs::confirm(&mut app).is_err());
            }
            app.ui.dialog = None;
            assert!(app.session.doc().unwrap().doc.assets.is_empty());
            assert!(app.pending_pdf.is_none());
        }
        let request = app.import_request("place");
        deliver(&mut app, request, "three.pdf", pdf());
        app.ui.dialog.as_mut().unwrap().fields.insert("page".into(), json!("2"));
        dialogs::confirm(&mut app).unwrap();
        assert_eq!(app.session.doc().unwrap().doc.assets.values().next().unwrap().page, 1);
    }

    #[test]
    fn drop_routing_and_nonlayout_open_remain_compatible() {
        let mut app = app();
        let native = pagenor_engine::cmd::to_bytes(&app.session.doc().unwrap().doc).unwrap();
        let request = app.import_request("drop");
        deliver(&mut app, request, "document.pagenor", native);
        assert_eq!(app.session.documents().len(), 2);
        let request = app.import_request("drop");
        app.run("file.activate", json!({"index": 0})).unwrap();
        deliver(&mut app, request, "red.svg", image());
        assert_eq!(app.session.active_index(), Some(1));
        assert_eq!(app.session.doc().unwrap().doc.assets.len(), 1);
        let request = app.import_request("open");
        deliver(&mut app, request, "single.pdf", pdf_pages(1));
        assert_eq!(app.session.documents().len(), 2);
        assert!(app.pending_pdf.is_none());
        assert!(app.ui.dialog.is_none());
    }

    #[test]
    fn ase_swatches_keep_purpose_and_target() {
        let mut source = Session::new();
        source.execute("file.new", &json!({})).unwrap();
        source.execute("swatch.create", &json!({"name": "Import Teal", "color": "#108080"})).unwrap();
        let data = source.execute("swatch.save", &json!({"names": ["Import Teal"]})).unwrap();
        let bytes = pagenor_engine::cmd::base64_decode(data["base64"].as_str().unwrap());
        for (purpose, name) in [("swatches", "picker-file"), ("drop", "palette.ase")] {
            let mut app = app();
            let request = app.import_request(purpose);
            app.run("file.new", json!({"title": "B"})).unwrap();
            deliver(&mut app, request, name, bytes.clone());
            assert_eq!(app.session.active_index(), Some(0));
            assert!(app.session.documents()[0].doc.swatches.iter().any(|s| s.name == "Import Teal"));
            assert!(!app.session.documents()[1].doc.swatches.iter().any(|s| s.name == "Import Teal"));
        }
    }

    #[test]
    fn native_pdf_dialog_keeps_path_and_uid_at_confirmation() {
        let mut app = app();
        let path = std::env::temp_dir().join(format!("pagenor-native-import-{}-{}.pdf", std::process::id(), app.session.doc().unwrap().uid));
        std::fs::write(&path, pdf()).unwrap();
        let pick_path = path.to_string_lossy().to_string();
        app.services.pick_open = Some(Box::new(move |_| Some(pick_path.clone())));
        app.services.read = Some(Box::new(|path| std::fs::read(path).map_err(|e| e.to_string())));
        app.pick_and_open("place").unwrap();
        assert_eq!(app.ui.dialog.as_ref().unwrap().id, "pdfImport");
        app.run("file.new", json!({"title": "B"})).unwrap();
        app.ui.dialog.as_mut().unwrap().fields.insert("page".into(), json!("2"));
        dialogs::confirm(&mut app).unwrap();
        assert_eq!(app.session.active_index(), Some(0));
        assert_eq!(app.session.doc().unwrap().doc.assets.values().next().unwrap().page, 1);
        assert!(app.session.documents()[1].doc.assets.is_empty());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn pending_pdf_cancel_close_supersession_and_second_delivery_release_bytes() {
        let mut app = app();
        let request = app.import_request("place");
        deliver(&mut app, request.clone(), "first.pdf", pdf());
        deliver(&mut app, request.clone(), "second.svg", image());
        assert_eq!(app.pending_pdf.as_ref().unwrap().name, "first.pdf");
        assert!(app.session.doc().unwrap().doc.assets.is_empty());
        app.ui.dialog = None;
        app.drain_inbox();
        assert!(app.pending_pdf.is_none());
        deliver(&mut app, request.clone(), "first.pdf", pdf());
        app.ui.dialog = Some(dialogs::Dialog::new("newDocument", json!({})));
        app.drain_inbox();
        assert!(app.pending_pdf.is_none());
        app.ui.dialog = None;
        deliver(&mut app, request, "first.pdf", pdf());
        app.run("file.close", json!({})).unwrap();
        app.run("file.new", json!({})).unwrap();
        assert!(dialogs::confirm(&mut app).is_err());
        assert!(app.pending_pdf.is_none());
        assert!(app.session.doc().unwrap().doc.assets.is_empty());
    }
    #[test]
    fn pdf_options_refuse_a_page_range_instead_of_placing_page_one() {
        for spec in ["4-5", "2,5", "2-3", "1.5", "0", "-1", "nan", "inf"] {
            let mut app = app();
            let request = app.import_request("place");
            deliver(&mut app, request, "three.pdf", pdf());
            app.ui.dialog.as_mut().unwrap().fields.insert("page".into(), json!(spec));
            assert!(dialogs::confirm(&mut app).is_err(), "{spec}");
            assert!(app.session.doc().unwrap().doc.assets.is_empty(), "{spec}");
            assert_eq!(app.ui.dialog.as_ref().unwrap().id, "pdfImport", "{spec}");
        }
    }
}

#[cfg(test)]
mod control_bar_transition_tests {
    use super::*;
    use egui_kittest::Harness;
    #[test]
    fn canvas_and_tabs_follow_control_bar_on_first_frame_of_transitions() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        app.ui.control_bar = false;
        let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        let y = h.state().canvas_rect.unwrap().min.y;
        for show in [true, false, true, false] {
            h.state_mut().ui.control_bar = show;
            h.step();
            let expected = y + if show { 59.0 } else { 0.0 };
            assert!((h.state().canvas_rect.unwrap().min.y - expected).abs() < 1.0);
        }
        h.state_mut().ui.control_bar = true;
        h.state_mut().ui.hidden_panels = 1;
        h.step();
        assert!((h.state().canvas_rect.unwrap().min.y - y).abs() < 1.0);
        h.state_mut().ui.hidden_panels = 0;
        h.step();
        assert!((h.state().canvas_rect.unwrap().min.y - y - 59.0).abs() < 1.0);
        h.state_mut().run("file.close", json!({})).unwrap();
        h.step();
        h.state_mut().ui.control_bar = false;
        h.state_mut().run("file.new", json!({})).unwrap();
        h.step();
        assert!((h.state().canvas_rect.unwrap().min.y - y).abs() < 1.0);
    }
}

#[cfg(test)]
mod tests_appearance;

#[cfg(test)]
mod clipboard_output_review16_tests;

#[cfg(not(target_arch = "wasm32"))]
fn is_graphic_path(path: &str) -> bool {
    std::path::Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "tif" | "tiff" | "bmp" | "psd" | "svg" | "pdf" | "ai" | "eps"
        )
    })
}

/// A single image address is a bitmap-paste candidate; ordinary text retains text semantics.
pub fn clipboard_image_address(text: &str) -> bool {
    let text = text.trim();
    !text.chars().any(char::is_whitespace) && ["https://", "http://", "file://", "data:image/"].iter().any(|prefix| text.starts_with(prefix))
}

#[cfg(test)]
mod upstream_ui_tests;

impl DesignApp {
    /// Fit the initial desktop window once its monitor is known. Never maximize Mac/browser UI.
    fn fit_window_once(&mut self, ctx: &egui::Context) {
        if self.window_fitted || ctx.viewport_id() != egui::ViewportId::ROOT {
            return;
        }
        let Some(maximize) = ctx.input(|i| second_window::opens_maximized(i.viewport(), i.content_rect().size())) else { return };
        self.window_fitted = true;
        if maximize && !cfg!(any(target_os = "macos", target_arch = "wasm32")) {
            self.pending_window_commands.push(egui::ViewportCommand::Maximized(true));
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod initial_window_once81_tests {
    use super::*;
    fn frame(app: &mut DesignApp, ctx: &egui::Context, monitor: Option<egui::Vec2>) {
        let mut input =
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))), ..Default::default() };
        input.viewports.insert(egui::ViewportId::ROOT, egui::ViewportInfo { monitor_size: monitor, ..Default::default() });
        let mut out = ctx.run_ui(input, |ui| app.fit_window_once(ui.ctx()));
        out.textures_delta.clear();
    }
    #[test]
    fn fit_waits_for_monitor_and_never_repeats_or_sends_mac_maximization() {
        let mut app = DesignApp::new(Session::new(), Services::default());
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, None);
        assert!(!app.window_fitted);
        frame(&mut app, &ctx, Some(egui::vec2(2000.0, 1400.0)));
        assert!(app.window_fitted);
        frame(&mut app, &ctx, Some(egui::vec2(1536.0, 864.0)));
        assert!(app.pending_window_commands.is_empty(), "the one-time decision already fit");
        let mut app = DesignApp::new(Session::new(), Services::default());
        frame(&mut app, &ctx, Some(egui::vec2(1536.0, 864.0)));
        assert!(app.window_fitted);
        assert_eq!(app.pending_window_commands.len(), usize::from(!cfg!(any(target_os = "macos", target_arch = "wasm32"))));
    }
}
