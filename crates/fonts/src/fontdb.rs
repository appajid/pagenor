//! Font database: bundled OFL fonts, user fonts, the installed system fonts (cataloged the first
//! time a lookup needs them, native only), outline cache.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use kurbo::BezPath;
use skrifa::instance::{Location, LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::FileRef;
use skrifa::string::StringId;
use skrifa::{GlyphId, MetadataProvider};

use crate::group::{FamilyInfo, FontGroup};

/// The family used when a requested family is unknown (the UI sans).
pub const FALLBACK_FAMILY: &str = "Source Sans 3";

/// The bundled fonts (OFL), as font file bytes. Japanese fonts are not bundled: they come from
/// the optional craft-fonts build input ([`crate::japanese_document_fonts`]).
pub fn bundled() -> &'static [&'static [u8]] {
    BUNDLED
}

static BUNDLED: &[&[u8]] = &[
    include_bytes!("../../../assets/fonts/SourceSans3-Regular.ttf"),
    include_bytes!("../../../assets/fonts/SourceSans3-Semibold.ttf"),
    include_bytes!("../../../assets/fonts/SourceSans3-Bold.ttf"),
    include_bytes!("../../../assets/fonts/SourceSans3-It.ttf"),
    include_bytes!("../../../assets/fonts/SourceSerif4-Regular.ttf"),
    include_bytes!("../../../assets/fonts/SourceSerif4-It.ttf"),
    include_bytes!("../../../assets/fonts/SourceSerif4-Semibold.ttf"),
    include_bytes!("../../../assets/fonts/SourceSerif4-Bold.ttf"),
    include_bytes!("../../../assets/fonts/SourceSerif4-BoldIt.ttf"),
    include_bytes!("../../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"),
];

#[derive(Clone)]
enum FontBytes {
    Static(&'static [u8]),
    Owned(Arc<Vec<u8>>),
}

/// Where a face's font came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontSource {
    /// Compiled into Pagenor.
    Bundled,
    /// Font data handed to [`FontDb::add_font`], with no file behind it.
    Memory,
    /// An installed font file (the system's or the user's font folders).
    Installed(std::path::PathBuf),
    /// Font tables supplied by the native font service, with no redistributable file.
    Native(String),
    /// A font file in a document's `Document Fonts` folder ([`FontDb::load_document_fonts`]).
    Document(std::path::PathBuf),
}

impl FontSource {
    fn in_app(&self) -> bool {
        matches!(self, Self::Installed(path) if optical::in_app(path))
    }
    fn preferred_to(&self, other: &Self) -> bool {
        other.in_app() && !self.in_app() && matches!(self, Self::Installed(_) | Self::Native(_))
    }
    /// The font file, if the face was loaded from one.
    pub fn path(&self) -> Option<&std::path::Path> {
        match self {
            FontSource::Installed(p) | FontSource::Document(p) => Some(p),
            FontSource::Bundled | FontSource::Memory | FontSource::Native(_) => None,
        }
    }
}

/// The folder beside a document whose fonts the document brings with it (as File › Package
/// writes it).
pub const DOCUMENT_FONTS_FOLDER: &str = "Document Fonts";
/// Caps on what a `Document Fonts` folder (untrusted files) can make [`FontDb::load_document_fonts`]
/// read: font files read, bytes per file and bytes in all.
pub const MAX_DOCUMENT_FONT_FILES: usize = 200;
pub const MAX_DOCUMENT_FONT_BYTES: u64 = 256 << 20;
pub const MAX_DOCUMENT_FONTS_TOTAL: u64 = 512 << 20;

/// What [`FontDb::load_document_fonts`] did: the scope the document looks its fonts up in (0 when
/// the folder gave none), the faces in it, and a note for each file skipped.
#[derive(Debug, Default)]
pub struct DocumentFonts {
    pub scope: u32,
    pub faces: usize,
    pub skipped: Vec<String>,
}

/// A bounded explanation of the latest installed-font scan. No font data is retained here.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Default)]
pub struct FontScanReport {
    pub roots: Vec<std::path::PathBuf>,
    pub host_source: Option<&'static str>,
    pub host_registered_files: usize,
    pub host_pathless_faces: usize,
    /// Catalogue entries whose glyph data must be requested from the native font service.
    pub native_faces: usize,
    pub files_scanned: usize,
    pub families: usize,
    pub faces: usize,
    pub duplicate_faces: usize,
    pub skipped_faces: usize,
    pub rejected_files: usize,
    pub unavailable_paths: usize,
    pub issues: Vec<(std::path::PathBuf, String)>,
    pub issues_omitted: usize,
}

#[cfg(not(target_arch = "wasm32"))]
impl FontScanReport {
    fn note(&mut self, path: &std::path::Path, reason: String) {
        if self.issues.len() < 256 {
            self.issues.push((path.to_path_buf(), reason));
        } else {
            self.issues_omitted += 1;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct ScanState {
    report: FontScanReport,
    signature: Vec<(std::path::PathBuf, Option<(u64, std::time::SystemTime)>)>,
    native_signature: Vec<crate::platform::NativeFont>,
    native_metadata: HashMap<String, Vec<ScannedFace>>,
    native_cursor: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
struct InstalledVersion {
    signature: (u64, std::time::SystemTime),
    epoch: u64,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct RefreshState {
    checked: Option<std::time::Instant>,
    running: bool,
}

/// One loaded font face.
pub struct FontFace {
    id: u32,
    /// Typographic family name (e.g. "Source Sans 3").
    pub family: String,
    /// Typographic style name (e.g. "Semibold", "Italic").
    pub style: String,
    /// usWeightClass-style weight (400 = regular).
    pub weight: f32,
    pub italic: bool,
    /// Where the font came from (a file to copy when packaging, a document's own font).
    pub source: FontSource,
    bytes: FontBytes,
    index: u32,
    #[cfg(not(target_arch = "wasm32"))]
    native_epoch: u64,
    #[cfg(not(target_arch = "wasm32"))]
    installed_epoch: Arc<std::sync::atomic::AtomicU64>,
    pub upem: f64,
    /// Ascender in font units (positive = up).
    pub ascent: f64,
    /// OS/2 typographic ascender in font units (the ascent when the font has no usable one): the
    /// Ascent first baseline offset.
    pub typo_ascent: f64,
    /// Descender in font units (positive = down).
    pub descent: f64,
    /// Cap height and x height in font units (without plausible OS/2 values, the cap height is the
    /// top of the H, and either is estimated from the ascent): the Cap Height and x Height first
    /// baseline offsets.
    pub cap_height: f64,
    pub x_height: f64,
    pub shaper: harfrust::ShaperData,
    /// Variable fonts: the named instance's axis settings (user units; empty = default instance),
    /// the normalised location and the shaper's view of it.
    pub coords: Vec<([u8; 4], f32)>,
    location: Location,
    pub instance: Option<harfrust::ShaperInstance>,
    /// Basic Multilingual Plane coverage bitset, built on first use.
    bmp: std::sync::OnceLock<Box<[u64]>>,
    /// The ideographic em box, read on first use.
    em: std::sync::OnceLock<(f64, f64)>,
    /// The font menu group and native family name, read on first use.
    group: std::sync::OnceLock<(FontGroup, Option<String>)>,
    postscript: std::sync::OnceLock<Option<String>>,
    reverse_cmap: std::sync::OnceLock<Vec<[Option<char>; 4]>>,
    family_aliases: Vec<String>,
    style_aliases: Vec<String>,
}

/// A cheap `Copy` handle to a face. Faces are never unloaded, so the handle lives for the rest of
/// the process; unlike cloning an `Arc`, copying it touches no shared reference count (which made
/// parallel composition scale negatively).
#[derive(Clone, Copy)]
pub struct FaceRef(&'static FontFace);

impl FaceRef {
    /// The handle for a loaded face (memoised per face).
    pub fn of(face: &Arc<FontFace>) -> FaceRef {
        static LEAKED: RwLock<Vec<Option<&'static FontFace>>> = RwLock::new(Vec::new());
        let id = face.id as usize;
        if let Some(Some(f)) = LEAKED.read().unwrap_or_else(|e| e.into_inner()).get(id) {
            return FaceRef(f);
        }
        let mut w = LEAKED.write().unwrap_or_else(|e| e.into_inner());
        if w.len() <= id {
            w.resize(id + 1, None);
        }
        let f: &'static FontFace = w[id].unwrap_or_else(|| {
            let keep: &'static Arc<FontFace> = Box::leak(Box::new(face.clone()));
            keep
        });
        w[id] = Some(f);
        FaceRef(f)
    }
    pub fn get(self) -> &'static FontFace {
        self.0
    }
}

impl std::ops::Deref for FaceRef {
    type Target = FontFace;
    fn deref(&self) -> &FontFace {
        self.0
    }
}

impl std::fmt::Debug for FaceRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl PartialEq for FaceRef {
    fn eq(&self, o: &FaceRef) -> bool {
        self.0.id == o.0.id
    }
}

impl std::fmt::Debug for FontFace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FontFace({} {})", self.family, self.style)
    }
}

impl FontFace {
    pub fn data(&self) -> &[u8] {
        match &self.bytes {
            FontBytes::Static(b) => b,
            FontBytes::Owned(v) => v.as_slice(),
        }
    }
    pub fn skrifa(&self) -> Option<skrifa::FontRef<'_>> {
        skrifa::FontRef::from_index(self.data(), self.index).ok()
    }
    pub fn hb(&self) -> Option<harfrust::FontRef<'_>> {
        harfrust::FontRef::from_index(self.data(), self.index).ok()
    }
    /// Where in the design space glyphs, metrics and outlines come from.
    pub fn location(&self) -> LocationRef<'_> {
        (&self.location).into()
    }
    /// Is this a named instance of a variable font?
    pub fn is_variable(&self) -> bool {
        !self.coords.is_empty()
    }
    /// Face index within the font file (collections); 0 for plain fonts.
    pub fn index(&self) -> u32 {
        self.index
    }
    /// Unique id of this face within the process.
    pub fn id(&self) -> u32 {
        self.id
    }
    /// System placeholder fonts draw generic boxes rather than the requested character.
    pub fn is_placeholder(&self) -> bool {
        matches!(norm(self.family.trim_start_matches('.')).as_str(), "lastresort")
    }

    /// Whether every visible character of a shaping cluster has a real glyph. Joiners and
    /// variation selectors are shaping instructions, not standalone glyph requirements.
    pub fn covers_cluster(&self, text: &str) -> bool {
        text.chars().filter(|&c| needs_glyph(c)).all(|c| self.covers(c))
    }

    /// Does the face map `c` to a real glyph?
    pub fn covers(&self, c: char) -> bool {
        if self.is_placeholder() {
            return false;
        }
        let cp = c as u32;
        if cp < 0x1_0000 {
            let bits = self.bmp.get_or_init(|| {
                let mut b = vec![0u64; 1024].into_boxed_slice();
                if let Some(f) = self.skrifa() {
                    for (cp, gid) in f.charmap().mappings() {
                        if cp < 0x1_0000 && gid.to_u32() != 0 {
                            b[(cp / 64) as usize] |= 1 << (cp % 64);
                        }
                    }
                }
                b
            });
            return bits[(cp / 64) as usize] & (1 << (cp % 64)) != 0;
        }
        self.skrifa().is_some_and(|f| f.charmap().map(c).is_some_and(|gid| gid.to_u32() != 0))
    }
    /// Units per em.
    pub fn units_per_em(&self) -> f64 {
        self.upem
    }
    /// (ascent, descent) in font units, both positive.
    pub fn vertical_metrics(&self) -> (f64, f64) {
        (self.ascent, self.descent)
    }
    /// Every mapped character and its glyph id, sorted by code point (the Glyphs panel).
    pub fn chars(&self) -> Vec<(char, u32)> {
        let Some(f) = self.skrifa() else { return vec![] };
        let mut v: Vec<(char, u32)> = f.charmap().mappings().filter_map(|(cp, g)| char::from_u32(cp).map(|c| (c, g.to_u32()))).collect();
        v.sort_unstable_by_key(|x| x.0);
        v.dedup_by_key(|x| x.0);
        v
    }
    /// Advance width of glyph `gid` in font units.
    pub fn advance(&self, gid: u32) -> f64 {
        self.skrifa()
            .and_then(|f| f.glyph_metrics(Size::unscaled(), self.location()).advance_width(GlyphId::new(gid)))
            .map(|a| a as f64)
            .unwrap_or(self.upem * 0.5)
    }
    /// Vertical advance (down the line) of glyph `gid` in font units: `vmtx`, else one em.
    pub fn v_advance(&self, gid: u32) -> f64 {
        crate::vertical::VMetrics::new(self).advance(GlyphId::new(gid))
    }
    /// Height of glyph `gid`'s vertical origin above its baseline in font units: `VORG`, else its
    /// top plus its `vmtx` top side bearing, else the em box top. Across, the origin is at half the
    /// horizontal advance. Upright glyphs in vertical text hang from it on the line's centre.
    pub fn v_origin(&self, gid: u32) -> f64 {
        crate::vertical::VMetrics::new(self).origin(GlyphId::new(gid))
    }
    /// The ideographic em box (top, bottom) in font units, y up (Japanese fonts: typically 880,
    /// -120): `BASE` `idtp`/`ideo`, else the OS/2 typo ascender/descender, else the ascender and
    /// descender, the last two centred on one em.
    pub fn em_box(&self) -> (f64, f64) {
        *self.em.get_or_init(|| crate::vertical::em_box(self))
    }
    /// The font menu group the font is for and, for a CJK group, its family name in that language
    /// (see [`crate::FamilyInfo`]); read from the font once.
    pub fn menu_group(&self) -> (FontGroup, Option<&str>) {
        let (g, n) = self.group.get_or_init(|| self.skrifa().map(|f| crate::group::classify(&f, &self.family)).unwrap_or_default());
        (*g, n.as_deref())
    }
    /// The PostScript name of a static/default face, cached on first use.
    pub fn postscript_name(&self) -> Option<&str> {
        self.postscript.get_or_init(|| if self.is_variable() { None } else { self.skrifa().and_then(|f| default_postscript_name(&f)) }).as_deref()
    }
    /// PostScript identity of this named variable-font instance (OpenType TN 5902).
    pub fn instance_postscript_name(&self) -> Option<String> {
        if !self.is_variable() {
            return None;
        }
        crate::psname::instance_postscript_name(&self.skrifa()?, &self.coords)
    }
    /// A scalar mapped to this exact font's glyph. Symbol cmap entries retain their
    /// private-use scalars. Build lazily only for glyph imports, never for the menu.
    pub fn char_for_glyph(&self, gid: u32) -> Option<char> {
        if gid == 0 || gid >= 65536 || self.is_placeholder() {
            return None;
        }
        let chars = self.reverse_cmap.get_or_init(|| {
            use skrifa::raw::TableProvider;
            let Some(font) = self.skrifa() else { return Vec::new() };
            let Some(count) = font.maxp().ok().map(|m| usize::from(m.num_glyphs())) else { return Vec::new() };
            let mut chars: Vec<[Option<char>; 4]> = vec![[None; 4]; count];
            for (cp, glyph) in font.charmap().mappings().take(0x110000) {
                let Some(c) = char::from_u32(cp).filter(|c| !c.is_control() && *c != '\u{ad}') else { continue };
                if let Some(slots) = chars.get_mut(glyph.to_u32() as usize)
                    && !slots.contains(&Some(c))
                    && let Some(slot) = slots.iter_mut().find(|slot| slot.is_none())
                {
                    *slot = Some(c);
                }
            }
            chars
        });
        chars.get(gid as usize)?.iter().flatten().copied().find(|c| {
            let shaped = crate::shape(self, &c.to_string(), &[], |c| c);
            shaped.len() == 1 && shaped.first().is_some_and(|glyph| glyph.gid == gid)
        })
    }

    /// Glyph id for `c` (0 = .notdef).
    pub fn glyph_for(&self, c: char) -> u32 {
        self.skrifa().and_then(|f| f.charmap().map(c)).map(|g| g.to_u32()).unwrap_or(0)
    }

    /// GDEF identifies marks even when shaping merges their source cluster with a base.
    pub fn glyph_is_mark(&self, gid: u32) -> bool {
        use skrifa::raw::TableProvider;
        self.skrifa()
            .and_then(|f| f.gdef().ok())
            .and_then(|gdef| gdef.glyph_class_def()?.ok())
            .is_some_and(|classes| classes.get(GlyphId::new(gid)) == 3)
    }

    /// Does the font's licence forbid passing it on? OS/2 `fsType` Restricted License embedding
    /// (bit 1) without a less restrictive bit (Preview & Print, Editable). Fonts without an OS/2
    /// table aren't restricted.
    pub fn restricted_licence(&self) -> bool {
        use skrifa::raw::TableProvider;
        let fs_type = self.skrifa().and_then(|f| f.os2().ok()).map_or(0, |t| t.fs_type());
        fs_type & 0x0002 != 0 && fs_type & 0x000C == 0
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CatalogLocation {
    File(std::path::PathBuf),
    Native(String),
}

#[cfg(not(target_arch = "wasm32"))]
impl CatalogLocation {
    fn in_app(&self) -> bool {
        matches!(self, Self::File(path) if optical::in_app(path))
    }
    fn diagnostic_path(&self) -> std::path::PathBuf {
        match self {
            Self::File(path) => path.clone(),
            Self::Native(name) => std::path::PathBuf::from(format!("Native font: {name}")),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
struct CatalogEntry {
    family: String,
    style: String,
    kind: crate::kind::FaceKind,
    location: CatalogLocation,
    /// The font menu group and native family name, read by the scan.
    group: FontGroup,
    native: Option<String>,
    postscript: Option<String>,
    aliases: Arc<[String]>,
    style_aliases: Arc<[String]>,
    added: Option<std::time::SystemTime>,
}

/// What the scan reads of one face in a font file: its names and font menu group.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq)]
struct ScannedFace {
    family: String,
    style: String,
    kind: crate::kind::FaceKind,
    group: FontGroup,
    native: Option<String>,
    postscript: Option<String>,
    aliases: Arc<[String]>,
    style_aliases: Arc<[String]>,
}

/// Process-wide font database: the fonts every document shares (bundled, installed, added), and
/// each open document's own fonts under its scope (see [`FontDb::scoped`]).
pub struct FontDb {
    faces: RwLock<Vec<Arc<FontFace>>>,
    /// Each open document's fonts (its `Document Fonts` folder), by scope.
    scopes: RwLock<HashMap<u32, Arc<[Arc<FontFace>]>>>,
    /// The document font files read, by path: (length, modification time, faces). A document
    /// opened again finds its unchanged files here instead of reading them again.
    #[cfg(not(target_arch = "wasm32"))]
    document_files: Mutex<HashMap<std::path::PathBuf, (u64, Option<std::time::SystemTime>, Vec<Arc<FontFace>>)>>,
    /// Variable font instances (`Style {wght:650}`), made on first use, by base face and style.
    instances: RwLock<HashMap<(u32, String), Arc<FontFace>>>,
    outlines: Mutex<HashMap<(u32, u32), Arc<BezPath>>>,
    #[cfg(not(target_arch = "wasm32"))]
    catalog: RwLock<Vec<CatalogEntry>>,
    #[cfg(not(target_arch = "wasm32"))]
    /// OS identities that currently require native table access, with their source epoch.
    native_available: RwLock<HashMap<String, u64>>,
    #[cfg(not(target_arch = "wasm32"))]
    installed_versions: RwLock<HashMap<std::path::PathBuf, InstalledVersion>>,
    #[cfg(not(target_arch = "wasm32"))]
    next_source_epoch: std::sync::atomic::AtomicU64,
    #[cfg(not(target_arch = "wasm32"))]
    scan_state: Mutex<ScanState>,
    #[cfg(not(target_arch = "wasm32"))]
    refresh_state: Mutex<RefreshState>,
    scan_generation: std::sync::atomic::AtomicU64,
    /// The folders the system font scan reads (the platform's font folders for [`FontDb::global`]).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    font_dirs: Vec<std::path::PathBuf>,
    /// Query the host registry only for a system database, never for explicit font folders.
    #[cfg(not(target_arch = "wasm32"))]
    host_fonts: bool,
    /// Set once the font folders have been scanned. Lookups by family name wait for the first
    /// scan, so what they find doesn't depend on what ran before them.
    #[cfg(not(target_arch = "wasm32"))]
    cataloged: std::sync::OnceLock<()>,
    #[cfg(not(target_arch = "wasm32"))]
    catalog_in_flight: std::sync::atomic::AtomicBool,
    /// System fallback state: enabled, and characters no system font covers.
    #[cfg(not(target_arch = "wasm32"))]
    sys: Mutex<SysFallback>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct SysFallback {
    enabled: bool,
    misses: std::collections::HashSet<String>,
    /// CJK chain families already looked up in the catalog (loaded, or not installed).
    chain_tried: std::collections::HashSet<&'static str>,
}

/// Families tried (when installed) for characters the loaded fonts lack: CJK, symbols, emoji.
#[cfg(not(target_arch = "wasm32"))]
const SYSTEM_FALLBACKS: &[&str] = &[
    "Helvetica Neue",
    "Arial",
    "Segoe UI",
    "Noto Sans",
    "DejaVu Sans",
    "PingFang SC",
    "Hiragino Sans",
    "Hiragino Kaku Gothic ProN",
    "Apple SD Gothic Neo",
    "Heiti SC",
    "STHeiti",
    "Microsoft YaHei",
    "Yu Gothic",
    "Malgun Gothic",
    "Noto Sans CJK SC",
    "Noto Sans CJK JP",
    "Arial Unicode MS",
    "Apple Symbols",
    "Segoe UI Symbol",
    "Noto Sans Symbols",
    "Noto Sans Symbols2",
    "Noto Emoji",
    "Segoe UI Emoji",
    "Apple Color Emoji",
    "Noto Color Emoji",
];

/// CJK fallback chains: the families tried first (user-added, else installed) for characters of
/// each language that the primary font lacks. Each lists macOS, then Windows, then Linux /
/// cross-platform families, serif first; a platform only has its own installed. Japanese tries
/// the craft-fonts Japanese faces before these ([`japanese_chain`]).
const JAPANESE_FALLBACKS: &[&str] = &[
    "Hiragino Mincho ProN",
    "YuMincho",
    "Hiragino Sans",
    "Yu Mincho",
    "MS Mincho",
    "Yu Gothic",
    "Noto Serif CJK JP",
    "Source Han Serif JP",
    "Noto Serif JP",
    "Noto Sans CJK JP",
    "Source Han Sans JP",
];
const SIMPLIFIED_CHINESE_FALLBACKS: &[&str] = &[
    "Songti SC",
    "STSong",
    "PingFang SC",
    "SimSun",
    "Microsoft YaHei",
    "Noto Serif CJK SC",
    "Source Han Serif SC",
    "Noto Serif SC",
    "Noto Sans CJK SC",
    "Source Han Sans SC",
];
const TRADITIONAL_CHINESE_FALLBACKS: &[&str] = &[
    "Songti TC",
    "PingFang TC",
    "PMingLiU",
    "MingLiU",
    "Microsoft JhengHei",
    "Noto Serif CJK TC",
    "Source Han Serif TC",
    "Noto Serif TC",
    "Noto Sans CJK TC",
    "Source Han Sans TC",
];
const KOREAN_FALLBACKS: &[&str] = &[
    "AppleMyungjo",
    "Apple SD Gothic Neo",
    "Batang",
    "Malgun Gothic",
    "Noto Serif CJK KR",
    "Source Han Serif K",
    "Noto Serif KR",
    "Noto Sans CJK KR",
    "Source Han Sans K",
];

/// Fonts made for Malayalam (macOS, Windows, Noto, Linux). A font that only maps the characters
/// (Arial Unicode MS, first by path on macOS) sets them without conjuncts or vowel signs.
const MALAYALAM_FALLBACKS: &[&str] = &[
    "Malayalam Sangam MN",
    "Malayalam MN",
    "Nirmala UI",
    "Kartika",
    "Noto Sans Malayalam",
    "Noto Serif Malayalam",
    "Manjari",
    "Rachana",
    "Meera",
    "Lohit Malayalam",
];

/// The fallback chain of a script that only fonts made for it set well, whatever the language.
fn script_chain(c: char) -> Option<&'static [&'static str]> {
    match c as u32 {
        0x0D00..=0x0D7F => Some(MALAYALAM_FALLBACKS),
        _ => None,
    }
}

/// The Japanese fallback chain: the craft-fonts Japanese faces' families in document order
/// (Mincho first; none without craft-fonts), then [`JAPANESE_FALLBACKS`].
fn japanese_chain() -> &'static [&'static str] {
    static CHAIN: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    CHAIN.get_or_init(|| {
        let mut chain: Vec<&'static str> = Vec::new();
        for f in crate::japanese_document_fonts() {
            if !chain.contains(&f.family) {
                chain.push(f.family);
            }
        }
        chain.extend_from_slice(JAPANESE_FALLBACKS);
        chain
    })
}

/// The CJK fallback chain for `c` in `language` (a BCP 47 tag). The script decides where it is
/// unambiguous (Hangul is Korean, kana Japanese, Bopomofo Traditional Chinese); ideographs and CJK
/// punctuation follow the language, and have no chain without a CJK one.
fn cjk_chain(c: char, language: Option<&str>) -> Option<&'static [&'static str]> {
    match c as u32 {
        0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF | 0xFFA0..=0xFFDC => return Some(KOREAN_FALLBACKS),
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F | 0x1B000..=0x1B16F => return Some(japanese_chain()),
        0x3100..=0x312F | 0x31A0..=0x31BF => return Some(TRADITIONAL_CHINESE_FALLBACKS),
        // Radicals, CJK symbols and punctuation, kanbun, strokes, enclosed and compatibility
        // characters, ideographs, compatibility and vertical forms, full-width forms.
        0x2E80..=0x2FDF
        | 0x3000..=0x303F
        | 0x3190..=0x319F
        | 0x31C0..=0x31EF
        | 0x3200..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF
        | 0xFE10..=0xFE1F
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFFEF
        | 0x20000..=0x3FFFF => {}
        _ => return None,
    }
    // The language decides, whatever the region (`ja-JP`, `ko-KR`).
    let language = language?;
    match language.split('-').next()? {
        "ja" => Some(japanese_chain()),
        "ko" => Some(KOREAN_FALLBACKS),
        "zh" if language.starts_with("zh-Hant") => Some(TRADITIONAL_CHINESE_FALLBACKS),
        "zh" => Some(SIMPLIFIED_CHINESE_FALLBACKS),
        _ => None,
    }
}

static NEXT_ID: AtomicU32 = AtomicU32::new(1);
/// Scopes are never reused: a closed document's scope finds no fonts ever after.
#[cfg(not(target_arch = "wasm32"))]
static NEXT_SCOPE: AtomicU32 = AtomicU32::new(1);
const OUTLINE_CACHE_MAX: usize = 50_000;

fn aliases(font: &skrifa::FontRef<'_>, ids: &[StringId]) -> Vec<String> {
    // Alias metadata is shared across named instances; bound decoded names as well as input tables.
    let mut names = Vec::new();
    let mut bytes = 0usize;
    for name in ids.iter().flat_map(|id| font.localized_strings(*id)).take(256) {
        let name = name.to_string();
        if name.trim().is_empty() || names.contains(&name) {
            continue;
        }
        if names.len() >= 64 || bytes.saturating_add(name.len()) > 64 << 10 {
            continue;
        }
        bytes += name.len();
        names.push(name);
    }
    names.sort();
    names.dedup();
    names
}

fn name(font: &skrifa::FontRef<'_>, ids: &[StringId]) -> Option<String> {
    ids.iter().find_map(|id| font.localized_strings(*id).english_or_first().map(|s| s.to_string()).filter(|s| !s.is_empty()))
}

/// A face's family and style names (the default instance's style for a variable font).
/// Is a face of `family` and `style` among `faces`?
fn has_face(faces: &[Arc<FontFace>], family: &str, style: &str) -> bool {
    faces.iter().any(|f| same_family(&f.family, family) && f.style.eq_ignore_ascii_case(style))
}

/// PostScript names identify static/default faces. Named instances keep their existing
/// coordinate handling; do not alias a base font's name to a different variation.
fn default_postscript_name(font: &skrifa::FontRef<'_>) -> Option<String> {
    if !font.named_instances().is_empty() {
        return None;
    }
    name(font, &[StringId::POSTSCRIPT_NAME])
}

/// ID 2 names a face within its legacy RIBBI family, not necessarily its typographic family.
fn style_aliases(f: &skrifa::FontRef<'_>) -> Vec<String> {
    let differs =
        name(f, &[StringId::TYPOGRAPHIC_FAMILY_NAME]).zip(name(f, &[StringId::FAMILY_NAME])).is_some_and(|(a, b)| !a.eq_ignore_ascii_case(&b));
    if differs {
        aliases(f, &[StringId::TYPOGRAPHIC_SUBFAMILY_NAME])
    } else {
        aliases(f, &[StringId::TYPOGRAPHIC_SUBFAMILY_NAME, StringId::SUBFAMILY_NAME])
    }
}

fn face_names(f: &skrifa::FontRef<'_>) -> Option<(String, String)> {
    let family = name(f, &[StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME])?;
    let style = name(f, &[StringId::TYPOGRAPHIC_SUBFAMILY_NAME, StringId::SUBFAMILY_NAME]).unwrap_or_else(|| "Regular".into());
    Some((family, style))
}

/// The names and font menu group of every face in the font file at `path`, reading only its table
/// directories and the tables that name and classify it (`name`, `OS/2`, `meta`, `fvar`; `cmap` only for a
/// font that declares no language or code page): a scan opens hundreds of font files, many of them
/// megabytes long. Variable named instances are cataloged from `fvar` without loading outlines.
#[cfg(not(target_arch = "wasm32"))]
fn read_file_face_names(path: &std::path::Path) -> std::io::Result<(Vec<ScannedFace>, usize)> {
    use std::io::{Read, Seek, SeekFrom};
    /// Caps on what a (possibly damaged) file can make the scan read.
    const MAX_FACES: u32 = 1024;
    const MAX_NAME_TABLE: u32 = 1 << 20;
    const MAX_SMALL_TABLE: u32 = 64 << 10;
    const MAX_CMAP: u32 = 4 << 20;
    let mut file = std::fs::File::open(path)?;
    let mut read_at = |offset: u64, len: usize| -> Option<Vec<u8>> {
        let mut buf = vec![0; len];
        file.seek(SeekFrom::Start(offset)).ok()?;
        file.read_exact(&mut buf).ok()?;
        Some(buf)
    };
    let be32 = |b: &[u8], at: usize| b.get(at..at + 4).and_then(|s| s.try_into().ok()).map(u32::from_be_bytes);
    let Some(head) = read_at(0, 12) else { return Ok((vec![], 0)) };
    let mut skipped_faces = 0;
    // A collection lists where each face's table directory starts.
    let starts: Vec<u32> = if head.starts_with(b"ttcf") {
        let total = be32(&head, 8).unwrap_or(0);
        skipped_faces = total.saturating_sub(MAX_FACES) as usize;
        let n = total.min(MAX_FACES) as usize;
        read_at(12, n * 4).map(|b| b.as_chunks::<4>().0.iter().map(|c| u32::from_be_bytes(*c)).collect()).unwrap_or_default()
    } else {
        vec![0]
    };
    let faces = starts
        .into_iter()
        .flat_map(|start| {
            let mut scan = || -> Option<Vec<ScannedFace>> {
                let dir = read_at(start.into(), 12)?;
                let tables = u16::from_be_bytes(dir.get(4..6)?.try_into().ok()?) as usize;
                let records = read_at(u64::from(start) + 12, tables * 16)?;
                // Table `tag`, unless missing or over `max` bytes.
                let mut table = |tag: &[u8; 4], max: u32| -> Option<([u8; 4], Vec<u8>)> {
                    let rec = records.as_chunks::<16>().0.iter().find(|r| r.starts_with(tag))?;
                    let (offset, len) = (be32(rec, 8)?, be32(rec, 12)?);
                    if len > max {
                        return None;
                    }
                    Some((*tag, read_at(offset.into(), len as usize)?))
                };
                // A font holding just these tables, to read them as the font itself would.
                let mut found = vec![table(b"name", MAX_NAME_TABLE)?];
                found.extend(table(b"OS/2", MAX_SMALL_TABLE));
                found.extend(table(b"post", MAX_SMALL_TABLE));
                found.extend(table(b"meta", MAX_SMALL_TABLE));
                found.extend(table(b"fvar", MAX_NAME_TABLE));
                let font = crate::group::sfnt(found.clone())?;
                let f = skrifa::FontRef::new(&font).ok()?;
                let (family, style) = face_names(&f)?;
                let mut kind = crate::kind::read_kind(&f, &family);
                let tags: Vec<[u8; 4]> = records.as_chunks::<16>().0.iter().filter_map(|r| r.get(..4)?.try_into().ok()).collect();
                kind.format = crate::kind::format_from_tags(&tags);
                let family_aliases: Arc<[String]> = aliases(&f, &[StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME]).into();
                let (group, native) = match crate::group::declared_group(&f) {
                    Some(g) => (g, crate::group::classify(&f, &family).1),
                    None => {
                        found.extend(table(b"cmap", MAX_CMAP));
                        let font = crate::group::sfnt(found)?;
                        crate::group::classify(&skrifa::FontRef::new(&font).ok()?, &family)
                    }
                };
                if f.named_instances().len() > MAX_FACES as usize {
                    return None;
                }
                let postscript = default_postscript_name(&f);
                let base_bytes =
                    family.len().checked_add(native.as_ref().map_or(0, String::len))?.checked_add(postscript.as_ref().map_or(0, String::len))?;
                let mut styles = Vec::new();
                let mut name_bytes = 0usize;
                for instance in f.named_instances().iter() {
                    if let Some(style) = name(&f, &[instance.subfamily_name_id()]) {
                        name_bytes = name_bytes.checked_add(base_bytes)?.checked_add(style.len())?;
                        if name_bytes > 4 << 20 {
                            return None;
                        }
                        styles.push(style);
                    }
                }
                let style_aliases: Arc<[String]> = if styles.is_empty() { style_aliases(&f).into() } else { Arc::from([]) };
                let styles = if styles.is_empty() { vec![style] } else { styles };
                Some(
                    styles
                        .into_iter()
                        .map(|style| ScannedFace {
                            family: family.clone(),
                            postscript: postscript.clone(),
                            style,
                            group,
                            kind,
                            native: native.clone(),
                            aliases: family_aliases.clone(),
                            style_aliases: style_aliases.clone(),
                        })
                        .collect(),
                )
            };
            scan().unwrap_or_else(|| {
                skipped_faces += 1;
                Vec::new()
            })
        })
        .collect();
    Ok((faces, skipped_faces))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
fn file_face_names(path: &std::path::Path) -> Vec<ScannedFace> {
    read_file_face_names(path).map(|(faces, _)| faces).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn native_face_names(data: &[u8]) -> Result<Vec<ScannedFace>, String> {
    let font = skrifa::FontRef::new(data).map_err(|e| format!("Native metadata is not readable SFNT: {e}"))?;
    let (family, style) = face_names(&font).ok_or("Native font has no usable family/style name")?;
    let (group, native) = crate::group::classify(&font, &family);
    let kind = crate::kind::read_kind(&font, &family);
    let family_aliases: Arc<[String]> = aliases(&font, &[StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME]).into();
    // A name table may be small while thousands of instances alias its longest name.
    // Bound the expanded representation before cloning it into retained scan snapshots.
    const MAX_NATIVE_FACES: usize = 1024;
    const MAX_NATIVE_NAMES_BYTES: usize = 4 << 20;
    let postscript = default_postscript_name(&font);
    let base_bytes = family
        .len()
        .checked_add(native.as_ref().map_or(0, String::len))
        .and_then(|n| n.checked_add(postscript.as_ref().map_or(0, String::len)))
        .ok_or("Native metadata name size overflow")?;
    if font.named_instances().len() > MAX_NATIVE_FACES {
        return Err("Native metadata exceeds the face/name limit".into());
    }
    let mut styles = Vec::new();
    let mut bytes = 0usize;
    let mut add_style = |style: String| -> Result<(), String> {
        bytes = bytes.checked_add(base_bytes).and_then(|n| n.checked_add(style.len())).ok_or("Native metadata name size overflow")?;
        if styles.len() >= MAX_NATIVE_FACES || bytes > MAX_NATIVE_NAMES_BYTES {
            return Err("Native metadata exceeds the face/name limit".into());
        }
        styles.push(style);
        Ok(())
    };
    for instance in font.named_instances().iter() {
        if let Some(style) = name(&font, &[instance.subfamily_name_id()]) {
            add_style(style)?;
        }
    }
    let style_aliases: Arc<[String]> = if styles.is_empty() { style_aliases(&font).into() } else { Arc::from([]) };
    if styles.is_empty() {
        if base_bytes.checked_add(style.len()).is_none_or(|n| n > MAX_NATIVE_NAMES_BYTES) {
            return Err("Native metadata exceeds the face/name limit".into());
        }
        styles.push(style);
    }
    Ok(styles
        .into_iter()
        .map(|style| ScannedFace {
            family: family.clone(),
            postscript: postscript.clone(),
            style,
            group,
            kind,
            native: native.clone(),
            aliases: family_aliases.clone(),
            style_aliases: style_aliases.clone(),
        })
        .collect())
}

/// The platform's font folders (the system's and the user's), scanned by [`FontDb::global`].
/// Empty on wasm.
pub fn system_font_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if cfg!(target_arch = "wasm32") {
        return dirs;
    }
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    if cfg!(target_os = "macos") {
        dirs.extend(["/System/Library/Fonts", "/Library/Fonts"].map(Into::into));
        if let Some(h) = &home {
            dirs.push(h.join("Library/Fonts"));
        }
        // Fonts macOS ships as assets (PingFang, Yu Mincho, …): com_apple_MobileAsset_Font<N>.
        for parent in ["/System/Library/AssetsV2", "/System/Library/AssetsV2/PreinstalledAssetsV2/InstallWithOs"] {
            let Ok(entries) = std::fs::read_dir(parent) else { continue };
            for e in entries.flatten() {
                if e.file_name().to_string_lossy().starts_with("com_apple_MobileAsset_Font") {
                    dirs.push(e.path());
                }
            }
        }
        // Microsoft Office bundles its fonts (Calibri, Cambria, …) inside each app; read them in
        // place from the first installed one (they share the same set).
        let office = ["Microsoft Word", "Microsoft Excel", "Microsoft PowerPoint", "Microsoft Outlook"]
            .iter()
            .map(|app| std::path::PathBuf::from(format!("/Applications/{app}.app/Contents/Resources/DFonts")))
            .find(|p| p.is_dir());
        dirs.extend(office);
    } else if cfg!(windows) {
        let root = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        dirs.push(root.join("Fonts"));
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(std::path::PathBuf::from(l).join("Microsoft\\Windows\\Fonts"));
        }
    } else {
        dirs.extend(["/usr/share/fonts", "/usr/local/share/fonts"].map(Into::into));
        if let Some(h) = &home {
            dirs.push(h.join(".fonts"));
            dirs.push(h.join(".local/share/fonts"));
        }
        if let Some(data) = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()) {
            dirs.push(data.join("fonts"));
        }
        if let Some(data) = std::env::var_os("XDG_DATA_DIRS") {
            dirs.extend(std::env::split_paths(&data).filter(|p| p.is_absolute()).take(128).map(|p| p.join("fonts")));
        }
    }
    dirs.sort();
    dirs.dedup();
    dirs
}

/// One face found in a font file: index, family, style and (variable fonts) the named instance's
/// axis settings.
type Found = (u32, String, String, Vec<([u8; 4], f32)>);

/// Parse every face in `data` (a font file or collection); a variable font yields one face per
/// named instance (InDesign lists them as styles).
fn enumerate_faces(data: &[u8]) -> Vec<Found> {
    /// A collection's count is input: what a damaged one can make the loop try.
    const MAX_FACES: u32 = 1024;
    let count = match FileRef::new(data) {
        Ok(FileRef::Font(_)) => 1,
        Ok(FileRef::Collection(c)) => c.len().min(MAX_FACES),
        Err(_) => 0,
    };
    /// Named instances listed from one file, all its faces together: each is a face of its own,
    /// and a collection's faces can share one table of thousands.
    const MAX_INSTANCES: usize = 4096;
    let mut out = Vec::new();
    let mut instances = 0usize;
    // Records looked at, kept or not: duplicate or unnamed ones cost a name lookup too.
    let mut inspected = 0usize;
    for i in 0..count {
        let Ok(f) = skrifa::FontRef::from_index(data, i) else { continue };
        let Some((family, style)) = face_names(&f) else { continue };
        let axes = f.axes();
        let mut named = Vec::new();
        // The styles taken, ASCII-lowercased: a lookup, not a search of those before.
        let mut taken = std::collections::HashSet::new();
        for ni in f.named_instances().iter() {
            if instances >= MAX_INSTANCES || inspected >= MAX_INSTANCES {
                break;
            }
            inspected += 1;
            let Some(style) = name(&f, &[ni.subfamily_name_id()]) else { continue };
            if !taken.insert(style.to_ascii_lowercase()) {
                continue;
            }
            instances += 1;
            let coords: Vec<([u8; 4], f32)> = axes.iter().zip(ni.user_coords()).map(|(a, v)| (a.tag().to_be_bytes(), v)).collect();
            named.push((i, style, coords));
        }
        if named.is_empty() {
            out.push((i, family, style, Vec::new()));
        } else {
            out.extend(named.into_iter().map(|(i, s, c)| (i, family.clone(), s, c)));
        }
    }
    out
}

/// The compiled-in Source Sans 3 Regular, for a database that somehow has no faces at all.
pub(crate) fn last_resort_face() -> Arc<FontFace> {
    static FACE: std::sync::OnceLock<Arc<FontFace>> = std::sync::OnceLock::new();
    FACE.get_or_init(|| {
        // The font is compiled in (`include_bytes!`), so parsing it can't depend on input; the
        // `last_resort_face_parses` test proves it on every run.
        #[allow(clippy::expect_used)]
        let face = make_face(FontBytes::Static(BUNDLED[0]), FontSource::Bundled, 0, FALLBACK_FAMILY.into(), "Regular".into(), Vec::new())
            .expect("the compiled-in Source Sans 3 Regular parses");
        Arc::new(face)
    })
    .clone()
}

fn make_face(bytes: FontBytes, source: FontSource, index: u32, family: String, style: String, coords: Vec<([u8; 4], f32)>) -> Option<FontFace> {
    let data: &[u8] = match &bytes {
        FontBytes::Static(b) => b,
        FontBytes::Owned(v) => v.as_slice(),
    };
    let f = skrifa::FontRef::from_index(data, index).ok()?;
    let settings: Vec<(skrifa::Tag, f32)> = coords.iter().map(|(t, v)| (skrifa::Tag::new(t), *v)).collect();
    let location = if coords.is_empty() { Location::default() } else { f.axes().location(settings.iter().copied()) };
    let m = f.metrics(Size::unscaled(), &location);
    let upem = m.units_per_em.max(1) as f64;
    let a = f.attributes();
    let hb = harfrust::FontRef::from_index(data, index).ok()?;
    let shaper = harfrust::ShaperData::new(&hb);
    let instance = (!coords.is_empty())
        .then(|| harfrust::ShaperInstance::from_variations(&hb, settings.iter().map(|(t, v)| harfrust::Variation { tag: *t, value: *v })));
    let axis = |tag: &[u8; 4]| coords.iter().find(|(t, _)| t == tag).map(|(_, v)| *v);
    let weight = axis(b"wght").unwrap_or(if coords.is_empty() { a.weight.value() } else { style_weight(&style) });
    let italic = axis(b"ital")
        .map(|v| v >= 0.5)
        .or(axis(b"slnt").map(|v| v.abs() > 0.1))
        .unwrap_or(!matches!(a.style, skrifa::attribute::Style::Normal) || style_italic(&style));
    let family_aliases = aliases(&f, &[StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME]);
    let style_aliases = style_aliases(&f);
    Some(FontFace {
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        family,
        style,
        weight,
        italic,
        upem,
        ascent: m.ascent as f64,
        typo_ascent: typo_ascent(&f, &location, upem).unwrap_or(m.ascent as f64),
        descent: -(m.descent as f64),
        cap_height: plausible(m.cap_height.map(f64::from), upem)
            .or_else(|| {
                // No OS/2 cap height: the top of the H.
                let gid = f.charmap().map('H')?;
                plausible(f.glyph_metrics(Size::unscaled(), &location).bounds(gid).map(|b| b.y_max as f64), upem)
            })
            .unwrap_or(m.ascent as f64 * 0.72),
        x_height: plausible(m.x_height.map(f64::from), upem).unwrap_or(m.ascent as f64 * 0.5),
        shaper,
        coords,
        location,
        instance,
        source,
        bytes,
        index,
        #[cfg(not(target_arch = "wasm32"))]
        native_epoch: 0,
        #[cfg(not(target_arch = "wasm32"))]
        installed_epoch: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        bmp: std::sync::OnceLock::new(),
        em: std::sync::OnceLock::new(),
        family_aliases,
        style_aliases,
        group: std::sync::OnceLock::new(),
        postscript: std::sync::OnceLock::new(),
        reverse_cmap: std::sync::OnceLock::new(),
    })
}

/// A font's height above the baseline (font units) if it is plausible: above 0 and at most 4 em.
fn plausible(v: Option<f64>, upem: f64) -> Option<f64> {
    v.filter(|v| *v > 0.0 && *v <= 4.0 * upem)
}

/// The OS/2 typographic ascender in font units at `location`, if the font has an OS/2 table and
/// the value is [`plausible`].
fn typo_ascent(f: &skrifa::FontRef<'_>, location: &Location, upem: f64) -> Option<f64> {
    use skrifa::raw::TableProvider;
    let mut v = f.os2().ok()?.s_typo_ascender() as f64;
    if !location.coords().is_empty()
        && let Ok(mvar) = f.mvar()
    {
        v += mvar.metric_delta(skrifa::raw::tables::mvar::tags::HASC, location.coords()).map_or(0.0, |d| d.to_f64());
    }
    plausible(Some(v), upem)
}

/// `family` without the font-format suffix layout apps append when a family is installed in
/// several formats (`Minion Pro (OTF)` → `Minion Pro`), if it has one.
fn without_format_suffix(family: &str) -> Option<&str> {
    const FORMATS: [&str; 6] = ["OTF", "TT", "TTF", "TTC", "OTC", "T1"];
    let (base, suffix) = family.trim_end().strip_suffix(')')?.rsplit_once('(')?;
    let base = base.trim_end();
    (!base.is_empty() && FORMATS.iter().any(|f| f.eq_ignore_ascii_case(suffix.trim()))).then_some(base)
}

/// The names `family` is looked up under when no font has it as written: without surrounding
/// spaces, then without a format suffix (see [`without_format_suffix`]).
fn alternate_names(family: &str) -> impl Iterator<Item = &str> {
    let trimmed = family.trim();
    (trimmed != family && !trimmed.is_empty()).then_some(trimmed).into_iter().chain(without_format_suffix(trimmed))
}

#[path = "fontdb_optical.rs"]
mod optical;

/// The named style part of a style with axis settings (`Bold {wght:650}` → `Bold`).
pub fn base_style(style: &str) -> &str {
    let style = optical::parse(style).map_or(style, |(base, _)| base);
    style.split('{').next().unwrap_or(style).trim()
}

/// Match the Unicode lowercase keys used to group font families in menus. Keep names intact:
/// punctuation, spaces and diacritics distinguish families. Exact/ASCII names need no allocation.
fn same_family(a: &str, b: &str) -> bool {
    if a == b {
        true
    } else if a.is_ascii() && b.is_ascii() {
        a.eq_ignore_ascii_case(b)
    } else {
        a.to_lowercase() == b.to_lowercase()
    }
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Weight implied by a style name.
fn style_weight(style: &str) -> f32 {
    let s = norm(style);
    const TABLE: &[(&str, f32)] = &[
        ("extralight", 200.0),
        ("ultralight", 200.0),
        ("semibold", 600.0),
        ("demibold", 600.0),
        ("extrabold", 800.0),
        ("ultrabold", 800.0),
        ("hairline", 100.0),
        ("thin", 100.0),
        ("light", 300.0),
        ("medium", 500.0),
        ("bold", 700.0),
        ("black", 900.0),
        ("heavy", 900.0),
    ];
    TABLE.iter().find(|(k, _)| s.contains(k)).map(|(_, w)| *w).unwrap_or(400.0)
}

fn style_italic(style: &str) -> bool {
    let s = norm(style);
    s.contains("italic") || s.contains("oblique") || s == "it"
}

#[cfg(not(target_arch = "wasm32"))]
struct CatalogFlight<'a>(&'a std::sync::atomic::AtomicBool);
#[cfg(not(target_arch = "wasm32"))]
impl<'a> CatalogFlight<'a> {
    fn start(flag: &'a std::sync::atomic::AtomicBool) -> Self {
        flag.store(true, Ordering::Release);
        Self(flag)
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Drop for CatalogFlight<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl FontDb {
    /// A database holding the bundled fonts, then the craft-fonts Japanese faces (Mincho first,
    /// so they are the fallback for Japanese text after the requested and bundled fonts; empty
    /// without `CRAFT_FONTS_DIR`), whose system font scan reads `font_dirs`.
    pub fn with_font_dirs(font_dirs: Vec<std::path::PathBuf>) -> Self {
        let mut faces = Vec::new();
        let craft = crate::japanese_document_fonts().into_iter().map(|f| f.bytes);
        for data in BUNDLED.iter().copied().chain(craft) {
            for (i, family, style, coords) in enumerate_faces(data) {
                if let Some(f) = make_face(FontBytes::Static(data), FontSource::Bundled, i, family, style, coords) {
                    faces.push(Arc::new(f));
                }
            }
        }
        Self {
            faces: RwLock::new(faces),
            scopes: RwLock::new(HashMap::new()),
            #[cfg(not(target_arch = "wasm32"))]
            document_files: Mutex::new(HashMap::new()),
            instances: RwLock::new(HashMap::new()),
            outlines: Mutex::new(HashMap::new()),
            #[cfg(not(target_arch = "wasm32"))]
            catalog: RwLock::new(Vec::new()),
            #[cfg(not(target_arch = "wasm32"))]
            native_available: RwLock::new(HashMap::new()),
            #[cfg(not(target_arch = "wasm32"))]
            installed_versions: RwLock::new(HashMap::new()),
            #[cfg(not(target_arch = "wasm32"))]
            next_source_epoch: std::sync::atomic::AtomicU64::new(1),
            #[cfg(not(target_arch = "wasm32"))]
            scan_state: Mutex::new(ScanState::default()),
            #[cfg(not(target_arch = "wasm32"))]
            refresh_state: Mutex::new(RefreshState::default()),
            scan_generation: std::sync::atomic::AtomicU64::new(0),
            font_dirs,
            #[cfg(not(target_arch = "wasm32"))]
            host_fonts: false,
            #[cfg(not(target_arch = "wasm32"))]
            cataloged: std::sync::OnceLock::new(),
            #[cfg(not(target_arch = "wasm32"))]
            catalog_in_flight: std::sync::atomic::AtomicBool::new(false),
            #[cfg(not(target_arch = "wasm32"))]
            sys: Mutex::new(SysFallback { enabled: true, ..Default::default() }),
        }
    }

    /// Bundled fonts plus installed fonts, including host-registered locations outside standard folders.
    pub fn with_system_fonts() -> Self {
        #[allow(unused_mut)]
        let mut db = Self::with_font_dirs(system_font_dirs());
        #[cfg(not(target_arch = "wasm32"))]
        {
            db.host_fonts = true;
        }
        db
    }

    /// Enable or disable the lazy system-font fallback for characters the loaded fonts lack
    /// (native only; on by default).
    pub fn set_system_fallback(&self, on: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.sys.lock().unwrap_or_else(|e| e.into_inner()).enabled = on;
        }
        #[cfg(target_arch = "wasm32")]
        let _ = on;
    }

    /// Process-wide database: the bundled fonts, then the installed system fonts, cataloged the
    /// first time a lookup by family name needs them (or ahead of time by
    /// [`FontDb::scan_in_background`]).
    pub fn global() -> &'static FontDb {
        static DB: std::sync::OnceLock<FontDb> = std::sync::OnceLock::new();
        DB.get_or_init(Self::with_system_fonts)
    }

    fn read_faces(&self) -> std::sync::RwLockReadGuard<'_, Vec<Arc<FontFace>>> {
        self.faces.read().unwrap_or_else(|e| e.into_inner())
    }

    /// The system font catalog, scanned first if it hasn't been yet.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_catalog(&self) -> std::sync::RwLockReadGuard<'_, Vec<CatalogEntry>> {
        self.ensure_catalog();
        self.catalog.read().unwrap_or_else(|e| e.into_inner())
    }

    /// What the document with font scope `scope` sees: its own fonts ahead of the shared ones.
    /// Scope 0 (a document without fonts of its own) or a closed scope sees the shared fonts.
    pub fn scoped(&self, scope: u32) -> ScopedFonts<'_> {
        let own = if scope == 0 { None } else { self.scopes.read().unwrap_or_else(|e| e.into_inner()).get(&scope).cloned() };
        ScopedFonts { db: self, own }
    }

    /// The shared fonts' family names (see [`ScopedFonts::families`]).
    pub fn families(&self) -> Vec<String> {
        self.scoped(0).families()
    }

    /// The shared fonts' styles of `family` (see [`ScopedFonts::styles`]).
    pub fn styles(&self, family: &str) -> Vec<String> {
        self.scoped(0).styles(family)
    }

    /// Whether a shared named base style is selectable (see [`ScopedFonts::has_style`]).
    pub fn has_style(&self, family: &str, style: &str) -> bool {
        self.scoped(0).has_style(family, style)
    }

    /// The shared fonts' weight and italic of a style of `family` (see [`ScopedFonts::traits_of`]).
    pub fn traits_of(&self, family: &str, style: &str) -> (f32, bool) {
        self.scoped(0).traits_of(family, style)
    }

    /// Style linking among the shared fonts (see [`ScopedFonts::linked_style`]).
    pub fn linked_style(&self, family: &str, current: &str, bold: Option<bool>, italic: Option<bool>) -> Option<String> {
        self.scoped(0).linked_style(family, current, bold, italic)
    }

    /// Add a user font (TTF/OTF/TTC bytes). Returns the number of faces added (0 if unparseable or
    /// every face was already present).
    pub fn add_font(&self, bytes: Vec<u8>) -> usize {
        let added = self.add_faces(bytes, FontSource::Memory);
        if added > 0 {
            self.scan_generation.fetch_add(1, Ordering::Release);
        }
        added
    }

    /// Add the faces of a font file from `source` to the shared fonts, skipping the family and
    /// style already loaded.
    fn add_faces(&self, bytes: Vec<u8>, source: FontSource) -> usize {
        let faces = self.new_faces(bytes, source);
        self.insert_faces(faces)
    }

    /// The faces of a font file from `source` whose family and style aren't loaded yet.
    fn new_faces(&self, bytes: Vec<u8>, source: FontSource) -> Vec<FontFace> {
        self.new_faces_with_epoch(bytes, source, 0)
    }

    fn new_faces_with_epoch(&self, bytes: Vec<u8>, source: FontSource, epoch: u64) -> Vec<FontFace> {
        #[cfg(target_arch = "wasm32")]
        let _ = epoch;
        let data = Arc::new(bytes);
        #[cfg(not(target_arch = "wasm32"))]
        if let FontSource::Installed(path) = &source {
            // Serialise with scan publication. Identical bytes can retain their Arc and
            // custom instances despite a timestamp change; an older read cannot be admitted.
            let faces = self.read_faces();
            let versions = self.installed_versions.read().unwrap_or_else(|e| e.into_inner());
            if versions.get(path).is_none_or(|v| v.epoch != epoch) {
                return vec![];
            }
            if let Some(same) = faces.iter().find(|f| f.source == source && f.data() == data.as_slice()) {
                // Collection/named faces share a byte buffer; compare it only once.
                for face in faces.iter().filter(|f| f.source == source && std::ptr::eq(f.data(), same.data())) {
                    face.installed_epoch.store(epoch, Ordering::Release);
                }
            }
        }
        enumerate_faces(&data)
            .into_iter()
            .filter(|(_, family, style, _)| {
                !self
                    .read_faces()
                    .iter()
                    .any(|f| has_face(std::slice::from_ref(f), family, style) && self.current_face(f) && !source.preferred_to(&f.source))
            })
            .filter_map(|(i, family, style, coords)| {
                let face = make_face(FontBytes::Owned(data.clone()), source.clone(), i, family, style, coords)?;
                #[cfg(not(target_arch = "wasm32"))]
                let face = FontFace { native_epoch: epoch, installed_epoch: Arc::new(std::sync::atomic::AtomicU64::new(epoch)), ..face };
                Some(face)
            })
            .collect()
    }

    /// Add `faces` to the shared fonts all at once, so a lookup sees all of them or none (not a
    /// family's bold without its regular), skipping a family and style another thread has added
    /// meanwhile. Returns the number added.
    fn insert_faces(&self, new: Vec<FontFace>) -> usize {
        let mut faces = self.faces.write().unwrap_or_else(|e| e.into_inner());
        #[cfg(not(target_arch = "wasm32"))]
        for face in &new {
            if matches!(face.source, FontSource::Installed(_) | FontSource::Native(_)) && self.can_insert_face(face) {
                // A replacement may rename a family or remove styles in a collection.
                // Layout Arc handles survive even when their superseded cache entries leave.
                faces.retain(|old| old.source != face.source || self.current_face(old));
            }
        }
        let mut added = 0;
        for f in new {
            if !self.can_insert_face(&f) {
                continue;
            }
            if let Some(index) = faces.iter().position(|old| has_face(std::slice::from_ref(old), &f.family, &f.style)) {
                let preferred_source = f.source.preferred_to(&faces[index].source);
                if preferred_source || !self.current_face(&faces[index]) {
                    faces[index] = Arc::new(f);
                    added += 1;
                }
            } else {
                faces.push(Arc::new(f));
                added += 1;
            }
        }
        added
    }

    /// Catalog the installed fonts unless that has been done: the first caller scans the font
    /// folders, any other waits for that scan to finish.
    #[cfg(not(target_arch = "wasm32"))]
    fn ensure_catalog(&self) {
        self.cataloged.get_or_init(|| {
            let _flight = CatalogFlight::start(&self.catalog_in_flight);
            self.scan_font_dirs();
        });
    }

    /// Preserve synchronous lazy discovery unless an initial scan is already in flight.
    #[cfg(not(target_arch = "wasm32"))]
    fn can_read_catalog(&self) -> bool {
        self.cataloged.get().is_some() || !self.catalog_in_flight.load(Ordering::Acquire)
    }

    /// Whether the initial installed-font catalogue is ready, without waiting for its worker.
    /// Web builds have no system catalogue.
    pub fn system_fonts_cataloged(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        return true;
        #[cfg(not(target_arch = "wasm32"))]
        self.cataloged.get().is_some()
    }

    /// Catalog the installed fonts on a background thread, so the first lookup by family name
    /// (opening a file, the font menus) doesn't wait for the scan. A no-op once they are
    /// cataloged, and on wasm.
    pub fn scan_in_background(&'static self) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.cataloged.get().is_none()
            && self.catalog_in_flight.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_ok()
            && std::thread::Builder::new()
                .name("font-scan".into())
                .spawn(move || {
                    self.ensure_catalog();
                    self.catalog_in_flight.store(false, Ordering::Release);
                })
                .is_err()
        {
            // A failed spawn leaves synchronous discovery available to the next lookup.
            self.catalog_in_flight.store(false, Ordering::Release);
        }
    }

    /// Check for changed installed/activated files on a worker, at most every three seconds.
    /// The worker also revalidates one native source per check: metadata for unused fonts,
    /// full tables only for an already-loaded native source. A no-op on WASM.
    pub fn refresh_in_background(&'static self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.cataloged.get().is_none() {
                return;
            }
            let mut state = self.refresh_state.lock().unwrap_or_else(|e| e.into_inner());
            if state.running || state.checked.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3)) {
                return;
            }
            state.running = true;
            state.checked = Some(std::time::Instant::now());
            if std::thread::Builder::new()
                .name("font-refresh".into())
                .spawn(move || {
                    self.refresh_catalog(false);
                    if self.native_source_changed_with(|name, metadata| {
                        if metadata { crate::platform::native_font_metadata(name) } else { crate::platform::native_font_data(name) }
                    }) {
                        self.refresh_catalog(true);
                    }
                    self.refresh_state.lock().unwrap_or_else(|e| e.into_inner()).running = false;
                })
                .is_err()
            {
                state.running = false;
            }
        }
    }

    /// Changes when the installed catalogue or in-memory/document font availability changes. Reading it never waits
    /// for the worker; hosts can invalidate composition/render caches without dirtying documents.
    pub fn scan_generation(&self) -> u64 {
        self.scan_generation.load(Ordering::Acquire)
    }

    /// Latest completed scan, performing the initial lazy scan if needed (native only).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn scan_report(&self) -> FontScanReport {
        self.ensure_catalog();
        self.scan_state.lock().unwrap_or_else(|e| e.into_inner()).report.clone()
    }

    /// Scan installed/activated fonts again, cataloging their metadata (native only).
    /// Native table caches are invalidated even for unchanged identities; full font data
    /// loads on the next lookup. Existing layout handles and document scopes remain valid.
    /// Returns the number of faces cataloged.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_system_fonts(&self) -> usize {
        // The first scan, or a rescan once it is done (never both at once).
        let mut first = None;
        self.cataloged.get_or_init(|| {
            let _flight = CatalogFlight::start(&self.catalog_in_flight);
            first = Some(self.scan_font_dirs());
        });
        first.unwrap_or_else(|| self.scan_font_dirs())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn scan_font_dirs(&self) -> usize {
        self.refresh_catalog(true).1
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn refresh_catalog(&self, force: bool) -> (bool, usize) {
        self.refresh_catalog_with(force, crate::platform::discover, crate::platform::native_font_metadata)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn refresh_catalog_with(
        &self,
        force: bool,
        discover: impl FnOnce() -> (Option<&'static str>, crate::platform::Discovery, usize),
        native_metadata: impl Fn(&str) -> Result<Vec<u8>, String>,
    ) -> (bool, usize) {
        // Serialize initial scans, manual rescans and background refreshes.
        let mut state = self.scan_state.lock().unwrap_or_else(|e| e.into_inner());
        let mut report = FontScanReport { roots: self.font_dirs.clone(), ..Default::default() };
        let mut files = Vec::new();
        let mut native_fonts = Vec::new();
        let mut stack = self.font_dirs.clone();
        if self.host_fonts {
            let (source, activated, pathless) = discover();
            report.host_source = source;
            report.host_registered_files = activated.files.len();
            report.host_pathless_faces = pathless;
            report.roots.extend(activated.dirs.iter().cloned());
            native_fonts = activated.native_fonts;
            stack.extend(activated.files);
            stack.extend(activated.dirs);
            for (path, reason) in activated.issues {
                report.note(&path, reason);
            }
            report.issues_omitted += activated.omitted;
        }
        report.roots.sort();
        report.roots.dedup();
        // Stable precedence and one visit per physical file, including registry/directory overlap.
        stack.sort();
        stack.reverse();
        // Each folder once, however links lead back to it.
        let mut visited = std::collections::HashSet::new();
        while let Some(d) = stack.pop() {
            if !visited.insert(std::fs::canonicalize(&d).unwrap_or_else(|_| d.clone())) {
                continue;
            }
            if d.is_file() {
                files.push(d);
                continue;
            }
            let rd = match std::fs::read_dir(&d) {
                Ok(rd) => rd,
                Err(e) => {
                    report.unavailable_paths += 1;
                    report.note(&d, format!("Cannot scan directory: {e}"));
                    continue;
                }
            };
            for entry in rd {
                let e = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        report.unavailable_paths += 1;
                        report.note(&d, format!("Cannot read directory entry: {e}"));
                        continue;
                    }
                };
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
                if !matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc" | "otc")) {
                    continue;
                }
                stack.push(p);
            }
        }
        files.sort();
        let signature: Vec<_> = files
            .iter()
            .map(|p| {
                let metadata = std::fs::metadata(p).ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
                (p.clone(), metadata)
            })
            .collect();
        native_fonts.sort();
        native_fonts.dedup();
        if !force && signature == state.signature && native_fonts == state.native_signature {
            return (false, state.report.faces);
        }
        let mut found = Vec::new();
        let mut usable_files = std::collections::HashSet::new();
        let mut usable_paths = std::collections::HashSet::new();
        report.files_scanned = files.len();
        for path in files {
            match read_file_face_names(&path) {
                Ok((faces, skipped)) if !faces.is_empty() => {
                    report.skipped_faces = report.skipped_faces.saturating_add(skipped);
                    if skipped > 0 {
                        report.note(&path, format!("Skipped {skipped} faces: unreadable family metadata or collection limit exceeded"));
                    }
                    usable_files.insert(std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone()));
                    usable_paths.insert(path.clone());
                    found.extend(faces.into_iter().map(|f| CatalogEntry {
                        family: f.family,
                        style: f.style,
                        kind: f.kind,
                        added: std::fs::metadata(&path).ok().and_then(|m| m.created().or_else(|_| m.modified()).ok()),
                        location: CatalogLocation::File(path.clone()),
                        group: f.group,
                        native: f.native,
                        postscript: f.postscript,
                        aliases: f.aliases,
                        style_aliases: f.style_aliases,
                    }));
                }
                result => {
                    report.rejected_files += 1;
                    let reason = match result {
                        Err(e) => format!("Cannot open font: {e}"),
                        Ok((_, skipped)) => {
                            report.skipped_faces = report.skipped_faces.saturating_add(skipped);
                            "No readable SFNT family metadata (unsupported, damaged or metadata limit exceeded)".into()
                        }
                    };
                    report.note(&path, reason);
                }
            }
        }
        // A native descriptor may refer to memory or a file the Rust parser cannot read.
        // Only request bounded metadata here; glyph tables remain lazy.
        let mut metadata_snapshot = HashMap::new();
        for font in &native_fonts {
            if font.path.as_ref().is_some_and(|p| usable_files.contains(&std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()))) {
                continue;
            }
            let location = CatalogLocation::Native(font.name.clone());
            // Keep failed sources in the revalidation queue so table access can recover
            // under an unchanged registered identity without a manual rescan.
            metadata_snapshot.insert(font.name.clone(), Vec::new());
            match native_metadata(&font.name).and_then(|data| native_face_names(&data)) {
                Ok(faces) => {
                    metadata_snapshot.insert(font.name.clone(), faces.clone());
                    found.extend(faces.into_iter().map(|f| CatalogEntry {
                        family: f.family,
                        style: f.style,
                        kind: f.kind,
                        added: None,
                        location: location.clone(),
                        group: f.group,
                        native: f.native,
                        postscript: f.postscript,
                        aliases: f.aliases,
                        style_aliases: f.style_aliases,
                    }));
                }
                Err(reason) => report.note(&location.diagnostic_path(), reason),
            }
        }
        found.sort_by_cached_key(|f| (f.family.to_lowercase(), f.style.to_lowercase(), f.location.in_app(), f.location.clone()));
        found.dedup_by(|a, b| {
            let duplicate = same_family(&a.family, &b.family) && a.style.eq_ignore_ascii_case(&b.style);
            if duplicate {
                report.duplicate_faces += 1;
                report.note(
                    &a.location.diagnostic_path(),
                    format!("Duplicate {} / {}; using {}", a.family, a.style, b.location.diagnostic_path().display()),
                );
            }
            duplicate
        });
        let n = found.len();
        report.faces = n;
        report.native_faces = found.iter().filter(|f| matches!(f.location, CatalogLocation::Native(_))).count();
        report.families = found.iter().map(|f| f.family.to_lowercase()).collect::<std::collections::HashSet<_>>().len();
        log::debug!("cataloged {n} system font faces");
        self.update_installed_versions(&signature, &usable_paths);
        *self.catalog.write().unwrap_or_else(|e| e.into_inner()) = found;
        self.update_native_available(metadata_snapshot.keys().cloned(), force);
        state.signature = signature;
        state.native_signature = native_fonts;
        state.native_metadata = metadata_snapshot;
        state.report = report;
        // The initial scan may run inside a fallback lookup that holds this lock already.
        if self.cataloged.get().is_some() {
            let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
            sys.misses.clear();
            sys.chain_tried.clear();
            self.scan_generation.fetch_add(1, Ordering::Release);
        } else {
            self.scan_generation.fetch_add(1, Ordering::Release);
        }
        (true, n)
    }

    /// Revalidate one native catalogue source per worker cycle, in identity order.
    /// Unused fonts read metadata only. Loaded fonts compare current table bytes so a
    /// glyph-only change is visible even when registration and family/style names agree.
    #[cfg(not(target_arch = "wasm32"))]
    fn native_source_changed_with(&self, native_data: impl Fn(&str, bool) -> Result<Vec<u8>, String>) -> bool {
        let (name, previous_names, epoch) = {
            let mut state = self.scan_state.lock().unwrap_or_else(|e| e.into_inner());
            let next = state.native_metadata.keys().filter(|name| state.native_cursor.as_ref().is_none_or(|cursor| *name > cursor)).min();
            let Some(name) = next.or_else(|| state.native_metadata.keys().min()).cloned() else { return false };
            state.native_cursor = Some(name.clone());
            let previous_names = state.native_metadata.get(&name).cloned();
            let Some(epoch) = self.native_available.read().unwrap_or_else(|e| e.into_inner()).get(&name).copied() else { return false };
            (name, previous_names, epoch)
        };
        let loaded = self
            .read_faces()
            .iter()
            .find(|f| matches!(&f.source, FontSource::Native(identity) if identity == &name) && f.native_epoch == epoch)
            .cloned();
        // Do not hold any cache/scan lock while asking the native provider for data.
        let data = native_data(&name, loaded.is_none());
        if self.native_available.read().unwrap_or_else(|e| e.into_inner()).get(&name) != Some(&epoch) {
            return false; // A concurrent rescan/withdrawal superseded this request.
        }
        let changed = match data {
            Ok(data) => match loaded {
                Some(face) => Ok(face.data() != data.as_slice()),
                None => native_face_names(&data).map(|names| previous_names.as_ref() != Some(&names)),
            },
            Err(reason) => Err(reason),
        };
        match changed {
            Ok(changed) => changed,
            Err(reason) => {
                self.note_scan_issue(&CatalogLocation::Native(name).diagnostic_path(), format!("Cannot revalidate native font: {reason}"));
                false // Failure is not evidence that unchanged registered data was replaced.
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn note_scan_issue(&self, path: &std::path::Path, reason: String) {
        // A fallback chain may hold `sys` while loading. Do not wait for a scan
        // that holds `scan_state` and is about to invalidate that same fallback.
        let state = match self.scan_state.try_lock() {
            Ok(state) => Some(state),
            Err(std::sync::TryLockError::Poisoned(error)) => Some(error.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        };
        if let Some(mut state) = state {
            state.report.note(path, reason);
        } else {
            log::warn!("{}: {reason}", path.display());
        }
    }

    /// Load the files of the installed `family`. Returns whether any face was added.
    #[cfg(not(target_arch = "wasm32"))]
    fn load_cataloged(&self, family: &str) -> bool {
        self.load_cataloged_with(family, crate::platform::native_font_data)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_cataloged_with(&self, family: &str, native_data: impl Fn(&str) -> Result<Vec<u8>, String>) -> bool {
        let locations: Vec<CatalogLocation> = {
            let cat = self.read_catalog();
            let mut locations: Vec<_> = cat.iter().filter(|c| same_family(&c.family, family)).map(|c| c.location.clone()).collect();
            locations.sort_by(|a, b| a.in_app().cmp(&b.in_app()).then_with(|| a.cmp(b)));
            locations.dedup();
            locations
        };
        // The whole family arrives at once (see `insert_faces`).
        let mut faces = Vec::new();
        for location in locations {
            let diagnostic = location.diagnostic_path();
            let (data, source, epoch) = match location {
                CatalogLocation::File(path) => {
                    let (data, epoch) = match self.read_installed(&path) {
                        Ok((data, epoch)) => (Ok(data), epoch),
                        Err(reason) => (Err(reason), 0),
                    };
                    (data, FontSource::Installed(path), epoch)
                }
                CatalogLocation::Native(name) => {
                    let Some(epoch) = self.native_available.read().unwrap_or_else(|e| e.into_inner()).get(&name).copied() else { continue };
                    (native_data(&name), FontSource::Native(name), epoch)
                }
            };
            match data {
                Ok(data) => faces.extend(self.new_faces_with_epoch(data, source, epoch)),
                Err(reason) => {
                    self.note_scan_issue(&diagnostic, format!("Cannot use font: {reason}"));
                }
            }
        }
        self.insert_faces(faces) > 0
    }

    /// Load the font files (.ttf, .otf, .ttc, .otc; not in subfolders) of a document's `Document
    /// Fonts` folder under a new scope, for that document alone: looked up through
    /// [`FontDb::scoped`], they come before the shared faces of the same family and style, until
    /// [`FontDb::close_scope`]. A file loaded before and unchanged since (same length and
    /// modification time) isn't read again: its faces are shared. The files are untrusted: past
    /// [`MAX_DOCUMENT_FONT_FILES`] (in name order), files over [`MAX_DOCUMENT_FONT_BYTES`] or past
    /// [`MAX_DOCUMENT_FONTS_TOTAL`] in all, and files that aren't fonts are skipped with a note. A
    /// missing folder loads nothing (scope 0).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_document_fonts(&self, folder: &std::path::Path) -> DocumentFonts {
        let mut out = DocumentFonts::default();
        let Ok(entries) = std::fs::read_dir(folder) else { return out };
        let mut files: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
                matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc" | "otc")) && p.is_file()
            })
            .collect();
        files.sort();
        let mut total = 0u64;
        let mut own: Vec<Arc<FontFace>> = Vec::new();
        for (n, path) in files.iter().enumerate() {
            if n == MAX_DOCUMENT_FONT_FILES {
                out.skipped.push(format!("{} more font files not loaded (at most {MAX_DOCUMENT_FONT_FILES} are)", files.len() - n));
                break;
            }
            let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            // The listed length skips oversized files unread.
            let meta = std::fs::metadata(path).ok();
            let listed = meta.as_ref().map_or(0, |m| m.len());
            let faces = if listed > MAX_DOCUMENT_FONT_BYTES {
                Err(too_large())
            } else if total.saturating_add(listed) > MAX_DOCUMENT_FONTS_TOTAL {
                Err(over_total())
            } else {
                let modified = meta.and_then(|m| m.modified().ok());
                self.document_file(path, listed, modified, MAX_DOCUMENT_FONTS_TOTAL.saturating_sub(total))
            };
            match faces {
                Err(r) => out.skipped.push(format!("{name}: {r}")),
                Ok((faces, len)) => {
                    total = total.saturating_add(len);
                    // A family and style the folder already gave stays with its first file.
                    for f in faces {
                        if !own.iter().any(|o| same_family(&o.family, &f.family) && o.style.eq_ignore_ascii_case(&f.style)) {
                            own.push(f);
                        }
                    }
                }
            }
        }
        for s in &out.skipped {
            log::warn!("{}: {s}", folder.display());
        }
        if !own.is_empty() {
            out.scope = NEXT_SCOPE.fetch_add(1, Ordering::Relaxed);
            out.faces = own.len();
            self.scopes.write().unwrap_or_else(|e| e.into_inner()).insert(out.scope, own.into());
        }
        out
    }

    /// The faces of the document font file at `path` (`listed` bytes long, modified at
    /// `modified`): those read before if it hasn't changed since, else read now, within `room`
    /// bytes of the folder's total → (faces, bytes), or why the file is skipped.
    #[cfg(not(target_arch = "wasm32"))]
    fn document_file(
        &self,
        path: &std::path::Path,
        listed: u64,
        modified: Option<std::time::SystemTime>,
        room: u64,
    ) -> Result<(Vec<Arc<FontFace>>, u64), String> {
        use std::io::Read;
        if let Some((len, m, faces)) = self.document_files.lock().unwrap_or_else(|e| e.into_inner()).get(path)
            && (*len, *m) == (listed, modified)
        {
            return Ok((faces.clone(), listed));
        }
        // One byte past the limit catches a file that grew since it was listed.
        let mut data = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX_DOCUMENT_FONT_BYTES + 1).read_to_end(&mut data))
            .map_err(|e| format!("can't be read ({e})"))?;
        let len = data.len() as u64;
        if len > MAX_DOCUMENT_FONT_BYTES {
            return Err(too_large());
        }
        if listed.max(len) > room {
            return Err(over_total());
        }
        let data = Arc::new(data);
        let faces: Vec<Arc<FontFace>> = enumerate_faces(&data)
            .into_iter()
            .filter_map(|(i, family, style, coords)| {
                make_face(FontBytes::Owned(data.clone()), FontSource::Document(path.to_path_buf()), i, family, style, coords)
            })
            .map(Arc::new)
            .collect();
        if faces.is_empty() {
            return Err("not a font Pagenor can read".into());
        }
        self.document_files.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_path_buf(), (listed, modified, faces.clone()));
        Ok((faces, len))
    }

    /// Close a document's font scope: its fonts are no longer found (in it or anywhere). Their
    /// files stay read, for the document opening again.
    pub fn close_scope(&self, scope: u32) {
        if self.scopes.write().unwrap_or_else(|e| e.into_inner()).remove(&scope).is_some() {
            self.scan_generation.fetch_add(1, Ordering::Release);
        }
    }

    /// The shared fonts' face for `family` + `style` (see [`ScopedFonts::face`]).
    pub fn face(&self, family: &str, style: &str) -> Arc<FontFace> {
        self.scoped(0).face(family, style)
    }

    /// Resolve a shared PostScript face name without loading installed font data.
    pub fn postscript_face(&self, name: &str) -> Option<(String, String)> {
        self.scoped(0).postscript_face(name)
    }

    /// Is `family` among the shared fonts (loaded, or installed on the system)?
    pub fn has_family(&self, family: &str) -> bool {
        self.scoped(0).has_family(family)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn is_loaded(&self, family: &str) -> bool {
        self.read_faces().iter().any(|f| same_family(&f.family, family) && self.current_face(f))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn update_native_available(&self, names: impl IntoIterator<Item = String>, force: bool) {
        let names: std::collections::HashSet<_> = names.into_iter().collect();
        // Serialize with insertion and cached lookup so activation changes cannot admit data
        // fetched for a previous activation. A forced rescan also renews unchanged identities:
        // OS table data may change without a path or an observable withdrawal between polls.
        // This changes eligibility only; full font data remains lazy.
        let _faces = self.faces.write().unwrap_or_else(|e| e.into_inner());
        let mut available = self.native_available.write().unwrap_or_else(|e| e.into_inner());
        available.retain(|name, _| names.contains(name));
        for name in names {
            if force || !available.contains_key(&name) {
                available.insert(name, self.next_source_epoch.fetch_add(1, Ordering::Relaxed));
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn update_installed_versions(
        &self,
        signature: &[(std::path::PathBuf, Option<(u64, std::time::SystemTime)>)],
        usable: &std::collections::HashSet<std::path::PathBuf>,
    ) {
        let _faces = self.faces.write().unwrap_or_else(|e| e.into_inner());
        let mut versions = self.installed_versions.write().unwrap_or_else(|e| e.into_inner());
        versions.retain(|path, _| usable.contains(path));
        for (path, stamp) in signature {
            if let Some(stamp) = stamp.filter(|_| usable.contains(path)) {
                if versions.get(path).is_some_and(|v| v.signature == stamp) {
                    continue;
                }
                versions.insert(path.clone(), InstalledVersion { signature: stamp, epoch: self.next_source_epoch.fetch_add(1, Ordering::Relaxed) });
            }
        }
    }

    /// Read the version published by discovery, checking the same open file before and after.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_installed(&self, path: &std::path::Path) -> Result<(Vec<u8>, u64), String> {
        use std::io::Read;
        let version =
            self.installed_versions.read().unwrap_or_else(|e| e.into_inner()).get(path).cloned().ok_or("Font has no current file version")?;
        if version.signature.0 > MAX_DOCUMENT_FONT_BYTES {
            return Err("Installed font exceeds the supported memory limit".into());
        }
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let stamp = |file: &std::fs::File| -> Result<_, String> {
            let metadata = file.metadata().map_err(|e| e.to_string())?;
            Ok((metadata.len(), metadata.modified().map_err(|e| e.to_string())?))
        };
        if stamp(&file)? != version.signature {
            return Err("Installed font changed since discovery; rescan required".into());
        }
        let mut data = Vec::new();
        (&file).take(MAX_DOCUMENT_FONT_BYTES + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
        if data.len() as u64 > MAX_DOCUMENT_FONT_BYTES {
            return Err("Installed font exceeds the supported memory limit".into());
        }
        if stamp(&file)? != version.signature {
            return Err("Installed font changed while reading; rescan required".into());
        }
        Ok((data, version.epoch))
    }

    /// Native activations and present installed files must match their published versions.
    /// Removed/damaged installed files retain the latest usable cache and layout handles.
    fn current_face(&self, face: &FontFace) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if let FontSource::Native(name) = &face.source {
            return self.native_available.read().unwrap_or_else(|e| e.into_inner()).get(name) == Some(&face.native_epoch);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let FontSource::Installed(path) = &face.source {
            return self
                .installed_versions
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .get(path)
                .is_none_or(|v| v.epoch == face.installed_epoch.load(Ordering::Acquire));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = face;
        true
    }

    /// Removed installed fonts may remain usable in the cache, but a late loader must not
    /// insert data from a withdrawn or superseded discovery snapshot.
    fn can_insert_face(&self, face: &FontFace) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if let FontSource::Installed(path) = &face.source {
            return self
                .installed_versions
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .get(path)
                .is_some_and(|v| v.epoch == face.installed_epoch.load(Ordering::Acquire));
        }
        self.current_face(face)
    }

    /// A shared variable font's axes (see [`ScopedFonts::axes`]).
    pub fn axes(&self, family: &str, style: &str) -> Vec<(String, String, f32, f32, f32)> {
        self.scoped(0).axes(family, style)
    }

    /// A shared face other than `exclude` that covers `c` (see [`ScopedFonts::fallback_for`]).
    pub fn fallback_for(&self, c: char, exclude: u32, language: Option<&str>) -> Option<Arc<FontFace>> {
        self.scoped(0).fallback_for(c, exclude, language)
    }

    /// Load a system face covering an entire cluster (preferred families first, then any
    /// cataloged file under 40 MB). Do not retain files that cover only part of the cluster.
    /// Small misses are remembered within a bounded cache, invalidated on font refresh.
    #[cfg(not(target_arch = "wasm32"))]
    fn system_fallback(&self, text: &str, exclude: u32) -> bool {
        if !text.chars().any(needs_glyph) {
            return false;
        }
        {
            let sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
            if !sys.enabled || sys.misses.contains(text) {
                return false;
            }
        }
        let covered = |db: &FontDb| db.read_faces().iter().any(|f| f.id != exclude && db.current_face(f) && f.covers_cluster(text));
        let covers = |font: skrifa::FontRef<'_>| {
            let cmap = font.charmap();
            text.chars().filter(|&c| needs_glyph(c)).all(|c| cmap.map(c).is_some_and(|g| g.to_u32() != 0))
        };
        self.ensure_catalog();
        let generation = self.scan_generation();
        let cataloged: Vec<String> = self.read_catalog().iter().map(|e| e.family.clone()).collect();
        for fam in SYSTEM_FALLBACKS {
            if !self.is_loaded(fam) && cataloged.iter().any(|f| same_family(f, fam)) {
                self.load_cataloged(fam);
                if covered(self) {
                    return true;
                }
            }
        }
        let mut locations: Vec<_> = self.read_catalog().iter().map(|e| e.location.clone()).collect();
        locations.sort_by(|a, b| a.in_app().cmp(&b.in_app()).then_with(|| a.cmp(b)));
        locations.dedup();
        for location in &locations {
            if let CatalogLocation::Native(name) = location {
                let Some(epoch) = self.native_available.read().unwrap_or_else(|e| e.into_inner()).get(name).copied() else { continue };
                let Ok(data) = crate::platform::native_font_data(name) else { continue };
                let hit = enumerate_faces(&data).iter().any(|(i, _, _, _)| skrifa::FontRef::from_index(&data, *i).is_ok_and(covers));
                if hit && self.insert_faces(self.new_faces_with_epoch(data, FontSource::Native(name.clone()), epoch)) > 0 && covered(self) {
                    return true;
                }
            }
        }
        let mut paths: Vec<_> = locations
            .into_iter()
            .filter_map(|e| match e {
                CatalogLocation::File(path) => Some(path),
                CatalogLocation::Native(_) => None,
            })
            .collect();
        paths.sort_by(|a, b| optical::in_app(a).cmp(&optical::in_app(b)).then_with(|| a.cmp(b)));
        paths.dedup();
        for p in paths {
            if std::fs::metadata(&p).map(|m| m.len() > 40 << 20).unwrap_or(true) {
                continue;
            }
            let Ok((data, epoch)) = self.read_installed(&p) else { continue };
            let hit = enumerate_faces(&data).iter().any(|(i, _, _, _)| skrifa::FontRef::from_index(&data, *i).is_ok_and(covers));
            if hit && self.insert_faces(self.new_faces_with_epoch(data, FontSource::Installed(p), epoch)) > 0 && covered(self) {
                return true;
            }
        }
        // A rescan may have supplied a font while this lookup examined older paths.
        let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
        if generation == self.scan_generation() && text.len() <= 256 && sys.misses.len() < 1024 {
            sys.misses.insert(text.into());
        }
        false
    }

    /// The box drawn for `face`'s missing glyph (.notdef) when the font's own has no outline, in
    /// font units, y-down: a hollow rectangle across the glyph's advance, cap height tall. `None`
    /// when the font draws its own.
    pub fn missing_box(&self, face: &FontFace) -> Option<BezPath> {
        if !font_outline(face, 0).elements().is_empty() {
            return None;
        }
        let adv = Some(face.advance(0)).filter(|a| a.is_finite() && *a > 0.0).unwrap_or(face.upem * 0.5);
        let top = Some(face.cap_height).filter(|h| h.is_finite() && *h > 0.0).unwrap_or(face.upem * 0.7);
        let outer = kurbo::Rect::new(adv * 0.1, -top, adv * 0.9, 0.0);
        let t = (face.upem * 0.05).min(outer.width() / 4.0).min(top / 4.0);
        let inner = outer.inset(-t);
        let mut p = BezPath::new();
        // The inner rectangle runs the other way round, so filling leaves it empty.
        p.move_to((outer.x0, outer.y0));
        p.line_to((outer.x1, outer.y0));
        p.line_to((outer.x1, outer.y1));
        p.line_to((outer.x0, outer.y1));
        p.close_path();
        p.move_to((inner.x0, inner.y0));
        p.line_to((inner.x0, inner.y1));
        p.line_to((inner.x1, inner.y1));
        p.line_to((inner.x1, inner.y0));
        p.close_path();
        Some(p)
    }

    /// Glyph outline in font units, y-down (flipped), cached per (face, glyph). A `.notdef`
    /// without an outline is drawn as [`FontDb::missing_box`], so a missing character never
    /// disappears.
    pub fn outline(&self, face: &FontFace, gid: u32) -> Arc<BezPath> {
        let key = (face.id, gid);
        if let Some(p) = self.outlines.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return p.clone();
        }
        let drawn = font_outline(face, gid);
        let p = Arc::new(if gid == 0 && drawn.elements().is_empty() { self.missing_box(face).unwrap_or(drawn) } else { drawn });
        let mut cache = self.outlines.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() >= OUTLINE_CACHE_MAX {
            cache.clear();
        }
        cache.insert(key, p.clone());
        p
    }
}

/// One document's view of the [`FontDb`] ([`FontDb::scoped`]): the fonts of its `Document Fonts`
/// folder, then the shared fonts (bundled, installed, added). Other documents' fonts aren't in it.
#[derive(Clone)]
pub struct ScopedFonts<'a> {
    db: &'a FontDb,
    /// The document's own faces, in the folder's file order (none without a scope).
    own: Option<Arc<[Arc<FontFace>]>>,
}

impl ScopedFonts<'_> {
    fn own(&self) -> &[Arc<FontFace>] {
        self.own.as_deref().unwrap_or(&[])
    }

    /// Resolve localized and legacy family names without confusing replacement fonts with
    /// installed originals. Document-local aliases take precedence over shared fonts.
    pub fn canonical_family(&self, family: &str) -> Option<String> {
        self.exact_canonical_family(family)
            .or_else(|| alternate_names(family).find_map(|name| self.exact_canonical_family(name)))
            .or_else(|| plain_family(family).and_then(|base| self.exact_canonical_family(base)))
    }

    fn exact_canonical_family(&self, family: &str) -> Option<String> {
        let matches = |f: &&Arc<FontFace>| same_family(&f.family, family) || f.family_aliases.iter().any(|alias| same_family(alias, family));
        if let Some(face) = self.own().iter().find(matches) {
            return Some(face.family.clone());
        }
        if let Some(face) = self.db.read_faces().iter().filter(|f| self.db.current_face(f)).find(matches) {
            return Some(face.family.clone());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(face) =
            self.db.read_catalog().iter().find(|f| same_family(&f.family, family) || f.aliases.iter().any(|alias| same_family(alias, family)))
        {
            return Some(face.family.clone());
        }
        None
    }

    /// Prefer known metric-compatible substitutes, then an appropriate script family. This
    /// never changes `has_family`: a usable substitute is still a missing original font.
    pub fn substitute_family(&self, family: &str) -> String {
        let lower = family.to_lowercase();
        let candidates: &[&str] = match lower.as_str() {
            "calibri" | "calibri light" => &["Carlito", "Liberation Sans"],
            "cambria" | "cambria math" => &["Caladea", "Liberation Serif"],
            "arial" | "helvetica" => &["Liberation Sans", "Arial", "Helvetica"],
            "times new roman" | "times" => &["Liberation Serif", "Times New Roman", "Times"],
            "courier new" | "courier" => &["Liberation Mono", "Courier New", "Courier"],
            _ if lower.contains("arabic") || lower.contains("naskh") => &["Amiri", "Noto Naskh Arabic", "Geeza Pro"],
            _ if family.contains('楷') => &["Kaiti SC", "STKaiti", "KaiTi", "Songti SC"],
            _ if family.contains("仿宋") => &["STFangsong", "FangSong", "Songti SC"],
            _ if family.contains('宋') || family.contains("明朝") => &["Songti SC", "Noto Serif CJK SC", "SimSun"],
            _ if family.contains('黑') || family.contains("雅黑") => &["PingFang SC", "Noto Sans CJK SC", "Microsoft YaHei"],
            _ if family.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c)) => &["Songti SC", "Noto Serif CJK SC", "PingFang SC"],
            _ => &[],
        };
        candidates.iter().find_map(|name| self.canonical_family(name)).unwrap_or_else(|| FALLBACK_FAMILY.to_string())
    }

    /// A replacement suggestion must cover the text being replaced, not just its main script.
    /// Ties retain the preferred substitute; this does not install or redefine any font.
    pub fn replacement_face(&self, family: &str, style: &str, characters: &[char]) -> Arc<FontFace> {
        let mut best = self.face(family, style);
        let coverage = |face: &FontFace| characters.iter().filter(|&&c| c.is_whitespace() || c.is_control() || face.covers(c)).count();
        let mut score = coverage(&best);
        let candidates: &[&str] = if characters.iter().any(|c| ('\u{0600}'..='\u{08ff}').contains(c)) {
            &["Amiri", "Noto Naskh Arabic", "Al Bayan", "Damascus", "Geeza Pro", "Arial"]
        } else if characters.iter().any(|c| ('\u{3400}'..='\u{9fff}').contains(c)) {
            &["Songti SC", "Kaiti SC", "Noto Serif CJK SC", "PingFang SC", "Noto Sans CJK SC"]
        } else {
            &["Source Serif 4", "Source Sans 3", "Inter"]
        };
        for candidate in candidates {
            if score == characters.len() {
                break;
            }
            if !self.has_family(candidate) {
                continue;
            }
            let face = self.face(candidate, style);
            let next = coverage(&face);
            if next > score {
                best = face;
                score = next;
            }
        }
        best
    }

    /// Installed menu entries come from the current catalogue. Retained font bytes can still
    /// render existing layouts after removal, but must not put deleted faces back in the picker.
    fn shared_menu_face(face: &&Arc<FontFace>) -> bool {
        cfg!(target_arch = "wasm32") || !matches!(face.source, FontSource::Installed(_) | FontSource::Native(_))
    }

    /// Selectable family names: document fonts, bundled/in-memory fonts and the current installed
    /// catalogue. Removed installed faces stay cached for rendering, outside these menus.
    pub fn families(&self) -> Vec<String> {
        let mut v: Vec<String> =
            self.own().iter().chain(self.db.read_faces().iter().filter(Self::shared_menu_face)).map(|f| f.family.clone()).collect();
        #[cfg(not(target_arch = "wasm32"))]
        v.extend(self.db.read_catalog().iter().map(|c| c.family.clone()));
        v.sort_by_key(|a| a.to_lowercase());
        v.dedup_by(|a, b| same_family(a, b));
        v
    }

    /// The available families as the font menus list them (see [`ScopedFonts::families`]), each
    /// with its group and native name, unsorted ([`crate::sort_for_menu`] orders them).
    pub fn family_infos(&self) -> Vec<FamilyInfo> {
        let mut out: Vec<FamilyInfo> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for f in self.own().iter().chain(self.db.read_faces().iter().filter(Self::shared_menu_face)) {
            if seen.insert(f.family.to_lowercase()) {
                let (group, native) = f.menu_group();
                out.push(FamilyInfo { family: f.family.clone(), group, native: native.map(str::to_string) });
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        for c in self.db.read_catalog().iter() {
            if seen.insert(c.family.to_lowercase()) {
                out.push(FamilyInfo { family: c.family.clone(), group: c.group, native: c.native.clone() });
            }
        }
        out
    }

    /// Classification and format from small catalogue tables; does not resolve/load an installed face.
    pub fn menu_kind(&self, family: &str) -> crate::kind::FaceKind {
        let canonical = self.canonical_family(family);
        let family = canonical.as_deref().unwrap_or(family);
        if let Some(face) =
            self.own().iter().chain(self.db.read_faces().iter().filter(Self::shared_menu_face)).find(|f| same_family(&f.family, family))
        {
            return face.skrifa().map(|f| crate::kind::read_kind(&f, family)).unwrap_or_default();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(entry) = self.db.read_catalog().iter().find(|c| same_family(&c.family, family)) {
            return entry.kind;
        }
        crate::kind::FaceKind::default()
    }
    /// File creation/modification date from the last scan, unavailable for pathless faces.
    pub fn menu_added(&self, family: &str) -> Option<std::time::SystemTime> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(face) = self.own().iter().find(|f| same_family(&f.family, family)) {
                return std::fs::metadata(face.source.path()?).ok().and_then(|m| m.created().or_else(|_| m.modified()).ok());
            }
            return self.db.read_catalog().iter().find(|c| same_family(&c.family, family)).and_then(|c| c.added);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = family;
            None
        }
    }

    /// Selectable style names for `family` (Regular first, then by weight). Retained installed
    /// faces no longer in the catalogue do not appear here.
    pub fn styles(&self, family: &str) -> Vec<String> {
        self.style_traits(family).into_iter().map(|t| t.2).collect()
    }

    /// Weight and italic of a style of `family`: from the font when it is known, else from the
    /// style's name.
    pub fn traits_of(&self, family: &str, style: &str) -> (f32, bool) {
        if style.contains('{')
            && let Some(face) = self.find(family, style, true)
        {
            return (face.weight, face.italic);
        }
        let base = base_style(style);
        self.style_traits(family)
            .into_iter()
            .find(|t| norm(&t.2) == norm(base))
            .map_or((style_weight(base), style_italic(base)), |(italic, weight, _)| (weight, italic))
    }

    /// Style linking: the style of `family` that sets bold (`bold`) and italic (`italic`) as asked
    /// and keeps the other from `current` (Bold from Italic is Bold Italic). `None` when the
    /// family has no such style.
    pub fn linked_style(&self, family: &str, current: &str, bold: Option<bool>, italic: Option<bool>) -> Option<String> {
        let (weight, cur_italic) = self.traits_of(family, current);
        let want_italic = italic.unwrap_or(cur_italic);
        let want_weight = match bold {
            Some(true) => 700.0,
            Some(false) => 400.0,
            None => weight,
        };
        // Width words (Condensed, Extended…) of the current style are kept when the family allows.
        const WIDTHS: &[&str] = &["condensed", "compressed", "narrow", "extended", "expanded", "wide"];
        let widths = |s: &str| {
            let n = norm(s);
            WIDTHS.iter().filter(|w| n.contains(*w)).count()
        };
        let cur_widths = widths(current);
        self.style_traits(family)
            .into_iter()
            .filter(|(i, w, _)| *i == want_italic && bold.is_none_or(|b| b == (*w >= 600.0)))
            .min_by(|a, b| {
                let key = |t: &(bool, f32, String)| ((t.1 - want_weight).abs(), usize::from(widths(&t.2) != cur_widths), t.2.len());
                let (ka, kb) = (key(a), key(b));
                ka.0.total_cmp(&kb.0).then(ka.1.cmp(&kb.1)).then(ka.2.cmp(&kb.2))
            })
            .map(|t| t.2)
    }

    /// `(italic, weight, name)` of each style of `family` (the document's, loaded, or installed),
    /// Regular first, then by weight.
    fn style_traits(&self, family: &str) -> Vec<(bool, f32, String)> {
        let canonical = self.canonical_family(family);
        let family = canonical.as_deref().unwrap_or(family);
        let mut v: Vec<(bool, f32, String)> = self
            .own()
            .iter()
            .chain(self.db.read_faces().iter().filter(Self::shared_menu_face))
            .filter(|f| same_family(&f.family, family) && !f.style.contains('{'))
            .map(|f| (f.italic, f.weight, f.style.clone()))
            .collect();
        #[cfg(not(target_arch = "wasm32"))]
        if self.db.can_read_catalog() || v.is_empty() {
            for c in self.db.read_catalog().iter() {
                if same_family(&c.family, family) && !v.iter().any(|(_, _, s)| s.eq_ignore_ascii_case(&c.style)) {
                    v.push((style_italic(&c.style), style_weight(&c.style), c.style.clone()));
                }
            }
        }
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        v.dedup_by(|a, b| a.2 == b.2);
        v
    }

    /// Whether the requested named base style is selectable, using the same name normalization
    /// as face lookup. Reads menu metadata without loading installed font bytes. Custom axis
    /// settings check their base style here; axis names and values are not validated. Imported
    /// optical-size names require an actual opsz instance; legacy family aliases must name the
    /// resolved face. A nearest
    /// style fallback does not make an unavailable style selectable.
    pub fn has_style(&self, family: &str, style: &str) -> bool {
        if optical::parse(style).is_some() {
            let face = self.face(family, style);
            let requested_family = plain_family(family).unwrap_or(family.trim());
            let names_face =
                same_family(&face.family, requested_family) || face.family_aliases.iter().any(|name| same_family(name, requested_family));
            return names_face && norm(&face.style) == norm(style) && face.coords.iter().any(|(tag, _)| tag == b"opsz");
        }
        if !self.has_base_style(family, style) {
            return false;
        }
        // Only aliases need a resolved-face check. Canonical menu metadata remains lazy.
        let requested_family = plain_family(family).unwrap_or(family.trim());
        if self.exact_canonical_family(requested_family).is_some_and(|name| !same_family(&name, requested_family)) {
            return self.alias_names_resolved_style(family, requested_family, style);
        }
        true
    }

    /// The same exact-style preference as face lookup, using only loaded names and
    /// catalogue metadata. Localized aliases must not load bytes just to populate a menu.
    fn alias_names_resolved_style(&self, family: &str, requested_family: &str, style: &str) -> bool {
        let canonical = self.canonical_family(family);
        let family = canonical.as_deref().unwrap_or(family);
        let requested = norm(base_style(style));
        let names =
            |actual: &str, aliases: &[String]| same_family(actual, requested_family) || aliases.iter().any(|a| same_family(a, requested_family));
        let style_matches = |face: &FontFace| {
            norm(&face.style) == requested || (face.coords.is_empty() && face.style_aliases.iter().any(|alias| norm(alias) == requested))
        };
        if let Some(face) =
            self.own().iter().filter(|f| same_family(&f.family, family) && style_matches(f)).min_by_key(|f| norm(&f.style) != requested)
        {
            return names(&face.family, &face.family_aliases);
        }
        let (exact, alias) = {
            let faces = self.db.read_faces();
            let eligible = |f: &&Arc<FontFace>| same_family(&f.family, family) && self.db.current_face(f);
            (
                faces.iter().filter(eligible).find(|f| norm(&f.style) == requested).cloned(),
                faces.iter().filter(eligible).find(|f| style_matches(f)).cloned(),
            )
        };
        if let Some(face) = &exact
            && !face.source.in_app()
        {
            return names(&face.family, &face.family_aliases);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.db.can_read_catalog() {
            let cat = self.db.read_catalog();
            let exact_catalogue = cat.iter().find(|f| same_family(&f.family, family) && norm(&f.style) == requested);
            if let Some(face) = &exact
                && exact_catalogue.is_none_or(|c| c.location.in_app())
            {
                return names(&face.family, &face.family_aliases);
            }
            if let Some(face) = exact_catalogue {
                return names(&face.family, &face.aliases);
            }
            if let Some(face) = &alias {
                return names(&face.family, &face.family_aliases);
            }
            return cat
                .iter()
                .find(|f| same_family(&f.family, family) && f.style_aliases.iter().any(|a| norm(a) == requested))
                .is_some_and(|face| names(&face.family, &face.aliases));
        }
        exact.or(alias).is_some_and(|face| names(&face.family, &face.family_aliases))
    }

    fn has_base_style(&self, family: &str, style: &str) -> bool {
        let requested = norm(base_style(style));
        if self.styles(family).iter().any(|s| norm(s) == requested) {
            return true;
        }
        let canonical = self.canonical_family(family);
        let family = canonical.as_deref().unwrap_or(family);
        if self
            .own()
            .iter()
            .chain(self.db.read_faces().iter().filter(Self::shared_menu_face))
            .any(|f| same_family(&f.family, family) && f.coords.is_empty() && f.style_aliases.iter().any(|a| norm(a) == requested))
        {
            return true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.db.read_catalog().iter().any(|f| same_family(&f.family, family) && f.style_aliases.iter().any(|a| norm(a) == requested)) {
            return true;
        }
        false
    }

    /// Resolve a family + style to a face, falling back to the closest style of the family, then to
    /// Source Sans 3 Regular. Installed system fonts are found by name whatever ran before.
    pub fn face(&self, family: &str, style: &str) -> Arc<FontFace> {
        let canonical = self.canonical_family(family);
        let family = canonical.as_deref().unwrap_or(family);
        if let Some(f) = self.find(family, style, true) {
            // Legacy subfamily aliases (e.g. Light named Regular) must not hide an
            // installed face whose actual style name is the requested one.
            let prefer = norm(&f.style) == norm(style) || style.contains('{') || matches!(f.source, FontSource::Document(_));
            #[cfg(not(target_arch = "wasm32"))]
            let catalogued_exact = !prefer
                && self.db.can_read_catalog()
                && self.db.read_catalog().iter().any(|c| same_family(&c.family, family) && norm(&c.style) == norm(style));
            #[cfg(target_arch = "wasm32")]
            let catalogued_exact = false;
            #[cfg(not(target_arch = "wasm32"))]
            let better_source = f.source.in_app()
                && self.db.can_read_catalog()
                && self.db.read_catalog().iter().any(|c| same_family(&c.family, family) && norm(&c.style) == norm(&f.style) && !c.location.in_app());
            #[cfg(target_arch = "wasm32")]
            let better_source = false;
            if !better_source && (prefer || !catalogued_exact) {
                return f;
            }
        }
        let closest = self.find(family, style, false);
        #[cfg(not(target_arch = "wasm32"))]
        {
            // A loaded closest style must not hide a newly catalogued exact style.
            // Only read font bytes when the catalogue can improve this lookup.
            let requested = norm(base_style(style));
            let catalogued = closest.is_none()
                || (self.db.can_read_catalog()
                    && self.db.read_catalog().iter().any(|c| {
                        same_family(&c.family, family) && (norm(&c.style) == requested || c.style_aliases.iter().any(|a| norm(a) == requested))
                    }));
            if catalogued {
                self.db.load_cataloged(family);
                // Another lookup may have loaded the exact style concurrently.
                if let Some(f) = self.find(family, style, false) {
                    return f;
                }
            }
        }
        // Removed file faces remain usable for existing document requests, without making
        // them selectable. Apply a substitute only when no retained family face can render.
        if closest.is_none() && canonical.is_none() && !same_family(family, FALLBACK_FAMILY) {
            return self.face(&self.substitute_family(family), style);
        }
        closest
            .or_else(|| self.find(FALLBACK_FAMILY, style, false))
            .or_else(|| self.find(FALLBACK_FAMILY, "Regular", false))
            .or_else(|| self.db.read_faces().first().cloned())
            .unwrap_or_else(last_resort_face)
    }

    /// Resolve the declared face without accepting a substitute family/style.
    pub fn exact_face(&self, family: &str, style: &str) -> Option<Arc<FontFace>> {
        let canonical = self.canonical_family(family)?;
        let face = self.face(&canonical, style);
        let family_ok = same_family(&face.family, &canonical) || face.family_aliases.iter().any(|a| same_family(a, &canonical));
        let style_ok = norm(&face.style) == norm(style) || (face.coords.is_empty() && face.style_aliases.iter().any(|s| norm(s) == norm(style)));
        (family_ok && style_ok && !face.is_placeholder()).then_some(face)
    }

    /// Resolve document-local, eligible loaded, then installed PostScript names.
    /// Catalogue entries already carry these names; lookup does not load font files.
    pub fn postscript_face(&self, name: &str) -> Option<(String, String)> {
        let matches = |ps: Option<&str>| ps.is_some_and(|ps| ps.eq_ignore_ascii_case(name));
        if let Some(f) =
            self.own().iter().chain(self.db.read_faces().iter().filter(|f| self.db.current_face(f))).find(|f| matches(f.postscript_name()))
        {
            return Some((f.family.clone(), f.style.clone()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(f) = self.db.read_catalog().iter().find(|f| matches(f.postscript.as_deref())) {
            return Some((f.family.clone(), f.style.clone()));
        }
        None
    }

    /// Is `family` available (the document's, loaded, or installed on the system)?
    pub fn has_family(&self, family: &str) -> bool {
        self.canonical_family(family).is_some()
    }

    /// A variable font's axes: (tag, name, min, default, max), empty for static fonts.
    pub fn axes(&self, family: &str, style: &str) -> Vec<(String, String, f32, f32, f32)> {
        let face = self.face(family, base_style(style));
        let Some(f) = face.skrifa() else { return vec![] };
        f.axes()
            .iter()
            .map(|a| {
                let tag = String::from_utf8_lossy(&a.tag().to_be_bytes()).to_string();
                let name = f.localized_strings(a.name_id()).english_or_first().map(|s| s.to_string()).unwrap_or_else(|| tag.clone());
                (tag, name, a.min_value(), a.default_value(), a.max_value())
            })
            .collect()
    }

    /// Glyph outline in font units, y-down (flipped), cached per (face, glyph); see
    /// [`FontDb::outline`].
    pub fn outline(&self, face: &FontFace, gid: u32) -> Arc<BezPath> {
        self.db.outline(face, gid)
    }

    /// See [`FontDb::missing_box`].
    pub fn missing_box(&self, face: &FontFace) -> Option<BezPath> {
        self.db.missing_box(face)
    }

    /// `Style {wght:650,wdth:90}`: the named style's font at those axis values, made on first use.
    fn instance(&self, family: &str, style: &str, exact_style: bool) -> Option<Arc<FontFace>> {
        let optical = optical::parse(style);
        let spec = optical.map(|(base, size)| format!("{base} {{opsz:{size}}}"));
        let spec = spec.as_deref().unwrap_or(style);
        let open = spec.find('{')?;
        let wanted = spec.get(..open)?.trim();
        if optical::parse(wanted).is_some() {
            return None;
        }
        let base = if optical.is_some() {
            self.find(family, wanted, true).or_else(|| {
                let qualified = self.styles(family).into_iter().find(|name| optical::qualified(name, wanted))?;
                self.find(family, &qualified, true)
            })?
        } else {
            self.find(family, wanted, exact_style)?
        };
        // Upgrade the named base before consulting the instance cache. Its old handles stay
        // valid, but a newly installed preferred copy supplies new custom/optical requests.
        let base = if base.source.in_app() && !base.style.contains('{') && optical::parse(&base.style).is_none() {
            self.face(family, &base.style)
        } else {
            base
        };
        if optical.is_some() && !base.skrifa().is_some_and(|f| f.axes().iter().any(|a| a.tag().to_be_bytes() == *b"opsz")) {
            return None;
        }
        if base.skrifa().is_none_or(|f| f.axes().is_empty()) {
            return Some(base);
        }
        let key = (base.id, style.to_string());
        if let Some(f) = self.db.instances.read().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return Some(f.clone());
        }
        let mut coords = base.coords.clone();
        // The font's own axes, and where each tag is in `coords`: a setting for an axis the font
        // doesn't have changes nothing, so it isn't kept (a style string is document input).
        let axes: std::collections::HashSet<[u8; 4]> =
            base.skrifa().map(|f| f.axes().iter().map(|a| a.tag().to_be_bytes()).collect()).unwrap_or_default();
        let mut at: std::collections::HashMap<[u8; 4], usize> = std::collections::HashMap::new();
        for (i, (t, _)) in coords.iter().enumerate() {
            at.entry(*t).or_insert(i);
        }
        for kv in spec.get(open + 1..)?.trim_end_matches('}').split(',') {
            let (k, v) = kv.split_once(':')?;
            let k = k.trim().as_bytes();
            let v: f32 = v.trim().parse().ok().filter(|v: &f32| v.is_finite())?;
            if k.len() != 4 {
                return None;
            }
            let tag = [k[0], k[1], k[2], k[3]];
            match at.get(&tag).and_then(|i| coords.get_mut(*i)) {
                Some(c) => c.1 = v,
                None if axes.contains(&tag) => {
                    at.insert(tag, coords.len());
                    coords.push((tag, v));
                }
                None => {}
            }
        }
        let f = make_face(base.bytes.clone(), base.source.clone(), base.index, base.family.clone(), style.to_string(), coords)?;
        #[cfg(not(target_arch = "wasm32"))]
        let f = FontFace { native_epoch: base.native_epoch, installed_epoch: base.installed_epoch.clone(), ..f };
        Some(self.db.instances.write().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert_with(|| Arc::new(f)).clone())
    }

    fn find(&self, family: &str, style: &str, exact_style: bool) -> Option<Arc<FontFace>> {
        let canonical = self.canonical_family(family);
        let family = canonical.as_deref().unwrap_or(family);
        if style.contains('{') {
            return self.instance(family, style, exact_style);
        }
        if let Some((base, _)) = optical::parse(style) {
            if optical::parse(base).is_some() {
                return None;
            }
            return self.instance(family, style, exact_style).or_else(|| if exact_style { None } else { self.find(family, base, false) });
        }
        let faces = self.db.read_faces();
        // The document's fonts first: they stand in for other fonts of the same name.
        let named = |f: &&Arc<FontFace>| same_family(&f.family, family) || f.family_aliases.iter().any(|a| same_family(a, family));
        let cands: Vec<&Arc<FontFace>> =
            self.own().iter().filter(named).chain(faces.iter().filter(named).filter(|f| self.db.current_face(f))).collect();
        if cands.is_empty() {
            return None;
        }
        let ns = norm(style);
        // Preserve document-font precedence; within each scope prefer canonical style
        // names before aliases shared by several weights of the same family.
        if let Some(f) = cands
            .iter()
            .filter(|f| norm(&f.style) == ns || (f.coords.is_empty() && f.style_aliases.iter().any(|alias| norm(alias) == ns)))
            .min_by_key(|f| (!matches!(f.source, FontSource::Document(_)), norm(&f.style) != ns))
        {
            return Some((*f).clone());
        }
        if exact_style {
            return None;
        }
        let (tw, ti) = (style_weight(style), style_italic(style));
        cands
            .iter()
            .min_by(|a, b| {
                let sa = (a.weight - tw).abs() + if a.italic != ti { 1000.0 } else { 0.0 };
                let sb = (b.weight - tw).abs() + if b.italic != ti { 1000.0 } else { 0.0 };
                sa.total_cmp(&sb)
            })
            .map(|f| (*f).clone())
    }

    /// A face other than `exclude` that covers `c` in `language` (a BCP 47 tag, `None` when
    /// unknown). CJK characters try their language's chain first (see [`cjk_chain`]), Malayalam
    /// the fonts made for it (see [`script_chain`]); then the first face (fallback family first,
    /// then load order, the document's fonts last) that covers `c`. On native, system fonts are
    /// cataloged and loaded lazily the first time no loaded face covers a character.
    pub fn fallback_for(&self, c: char, exclude: u32, language: Option<&str>) -> Option<Arc<FontFace>> {
        if let Some(chain) = cjk_chain(c, language).or_else(|| script_chain(c))
            && let Some(f) = chain.iter().find_map(|family| self.chain_face(family, c, exclude))
        {
            return Some(f);
        }
        if let Some(f) = self.loaded_fallback(c, exclude) {
            return Some(f);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.db.system_fallback(c.encode_utf8(&mut [0; 4]), exclude) {
            return self.loaded_fallback(c, exclude);
        }
        None
    }

    /// Find one fallback face covering a whole shaping cluster, including its vowel signs and
    /// viramas. This prevents character fallback from breaking Indic conjuncts. Document fonts
    /// remain scoped; native font bytes are loaded only when no loaded face covers the cluster.
    pub fn fallback_for_cluster(&self, text: &str, exclude: u32, language: Option<&str>) -> Option<Arc<FontFace>> {
        let first = text.chars().find(|&c| needs_glyph(c))?;
        if let Some(chain) = cjk_chain(first, language).or_else(|| script_chain(first))
            && let Some(f) = chain.iter().filter_map(|family| self.chain_face(family, first, exclude)).find(|f| f.covers_cluster(text))
        {
            return Some(f);
        }
        if let Some(f) = self.loaded_cluster_fallback(text, exclude) {
            return Some(f);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.db.system_fallback(text, exclude) {
            return self.loaded_cluster_fallback(text, exclude);
        }
        None
    }

    /// The face of `family` (the document's first, regular first) that covers `c`, loading the
    /// installed family the first time a chain asks for it (native, while the system fallback is
    /// on).
    fn chain_face(&self, family: &'static str, c: char, exclude: u32) -> Option<Arc<FontFace>> {
        #[cfg(not(target_arch = "wasm32"))]
        if !self.db.is_loaded(family) {
            // Held while loading, so a parallel lookup waits for the font instead of passing it by.
            let mut sys = self.db.sys.lock().unwrap_or_else(|e| e.into_inner());
            if sys.enabled && sys.chain_tried.insert(family) {
                self.db.load_cataloged(family);
            }
        }
        let faces = self.db.read_faces();
        let mut order: Vec<&Arc<FontFace>> =
            self.own().iter().chain(faces.iter()).filter(|f| f.id != exclude && same_family(&f.family, family) && self.db.current_face(f)).collect();
        order.sort_by_key(|f| (f.italic, (f.weight - 400.0).abs() as i32));
        order.into_iter().find(|f| f.covers(c)).cloned()
    }

    fn loaded_fallback(&self, c: char, exclude: u32) -> Option<Arc<FontFace>> {
        let faces = self.db.read_faces();
        let mut order: Vec<&Arc<FontFace>> = faces.iter().chain(self.own().iter()).filter(|f| f.id != exclude && self.db.current_face(f)).collect();
        order.sort_by_key(|f| (!same_family(&f.family, FALLBACK_FAMILY), f.italic, (f.weight - 400.0).abs() as i32));
        order.into_iter().find(|f| f.covers(c)).cloned()
    }

    fn loaded_cluster_fallback(&self, text: &str, exclude: u32) -> Option<Arc<FontFace>> {
        let faces = self.db.read_faces();
        let mut order: Vec<&Arc<FontFace>> = faces.iter().chain(self.own().iter()).filter(|f| f.id != exclude && self.db.current_face(f)).collect();
        order.sort_by_key(|f| (!same_family(&f.family, FALLBACK_FAMILY), f.italic, (f.weight - 400.0).abs() as i32));
        order.into_iter().find(|f| f.covers_cluster(text)).cloned()
    }
}

fn needs_glyph(c: char) -> bool {
    !c.is_control() && !c.is_whitespace() && !matches!(c, '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}')
}

#[cfg(not(target_arch = "wasm32"))]
fn too_large() -> String {
    format!("larger than {} MB", MAX_DOCUMENT_FONT_BYTES >> 20)
}

#[cfg(not(target_arch = "wasm32"))]
fn over_total() -> String {
    format!("over the {} MB the folder's fonts may take in all", MAX_DOCUMENT_FONTS_TOTAL >> 20)
}

/// Glyph `gid`'s outline as the font draws it, in font units, y-down (flipped).
fn font_outline(face: &FontFace, gid: u32) -> BezPath {
    let mut pen = FlipPen(BezPath::new(), false);
    if let Some(f) = face.skrifa()
        && let Some(g) = f.outline_glyphs().get(GlyphId::new(gid))
    {
        let _ = g.draw(DrawSettings::unhinted(Size::unscaled(), face.location()), &mut pen);
    }
    if pen.1 { BezPath::new() } else { pen.0 }
}

const MAX_OUTLINE_ELEMENTS: usize = 1 << 18;
struct FlipPen(BezPath, bool);
impl FlipPen {
    fn has_room(&mut self) -> bool {
        let room = self.0.elements().len() < MAX_OUTLINE_ELEMENTS;
        self.1 |= !room;
        room
    }
}

impl OutlinePen for FlipPen {
    fn move_to(&mut self, x: f32, y: f32) {
        if self.has_room() {
            self.0.move_to((x as f64, -y as f64));
        }
    }
    fn line_to(&mut self, x: f32, y: f32) {
        if self.has_room() {
            self.0.line_to((x as f64, -y as f64));
        }
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        if self.has_room() {
            self.0.quad_to((cx0 as f64, -cy0 as f64), (x as f64, -y as f64));
        }
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        if self.has_room() {
            self.0.curve_to((cx0 as f64, -cy0 as f64), (cx1 as f64, -cy1 as f64), (x as f64, -y as f64));
        }
    }
    fn close(&mut self) {
        if self.has_room() {
            self.0.close_path();
        }
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "tests_sysfonts.rs"]
mod tests_sysfonts;

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "tests_fallback.rs"]
mod tests_fallback;

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "tests_docfonts.rs"]
mod tests_docfonts;

#[cfg(test)]
#[path = "tests_vertical.rs"]
mod tests_vertical;

#[cfg(test)]
#[path = "tests_indic.rs"]
mod tests_indic;

fn plain_family(family: &str) -> Option<&str> {
    let unprefixed = family.trim_start().strip_prefix("$ID/").map(str::trim).filter(|f| !f.is_empty());
    without_format_suffix(unprefixed.unwrap_or(family)).or(unprefixed)
}

#[cfg(test)]
mod outline_budget_tests {
    use super::*;
    #[test]
    fn outline_storage_stops_at_the_budget_and_reports_truncation() {
        let mut pen = FlipPen(BezPath::new(), false);
        pen.move_to(0.0, 0.0);
        for _ in 1..MAX_OUTLINE_ELEMENTS {
            pen.line_to(1.0, 2.0);
        }
        assert_eq!(pen.0.elements().len(), MAX_OUTLINE_ELEMENTS);
        assert!(!pen.1, "a complete outline exactly at the cap is retained");
        pen.quad_to(1.0, 2.0, 3.0, 4.0);
        pen.close();
        assert_eq!(pen.0.elements().len(), MAX_OUTLINE_ELEMENTS);
        assert!(pen.1);
    }
}

#[cfg(test)]
#[path = "tests_upstream_font_resolution.rs"]
mod tests_upstream_font_resolution;
