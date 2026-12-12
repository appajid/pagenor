//! Composition cache shared by the engine, the renderer and exporters.
//!
//! An entry is valid while the inputs it was composed from are the *same allocations*: the story
//! `Arc` (and its revision), the styles `Arc`, the frame items' `Arc`s and the `Arc`s of every
//! wrapping item on the frames' spreads, and the same for every story whose anchored objects wrap
//! its text ([`crate::wrap::neighbours`]). Entries hold clones of those `Arc`s, so the pointers
//! can't be reused by other allocations while the entry lives.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pagenor_doc::{Document, Item, Story, StoryId, Styles};

use crate::vars::RunningIndex;
use crate::{ComposeOptions, ComposedStory};

/// A story, composed for one absolute page (parent-page items) or for its own frames (`None`),
/// with other stories' anchored objects wrapping it (`true`) or not.
type Key = (StoryId, Option<usize>, bool);

type Keep = (Arc<Story>, Arc<Styles>, Vec<Arc<Item>>, Vec<Arc<Story>>);
type PlainEntry = (Vec<usize>, Keep, Arc<ComposedStory>);
struct Entry {
    sig: Vec<usize>,
    _keep: Keep,
    out: Arc<ComposedStory>,
    stamp: u64,
}

#[derive(Default)]
pub struct Cache {
    map: Mutex<(HashMap<Key, Entry>, u64)>,
    plain: Mutex<HashMap<StoryId, PlainEntry>>,
    xref_parts: Mutex<(u64, HashMap<StoryId, u64>)>,
    /// Running-header index with the document signature it was built for.
    running: Mutex<Option<(u64, Arc<RunningIndex>)>>,
    /// Cross-reference anchor pages with the document signature they were built for.
    xrefs: Mutex<Option<(u64, Arc<crate::xref::XrefIndex>)>>,
    /// The composition each story (page-independent key) had before its latest recomposition,
    /// with the story revision it was composed from (repaint only the frames an edit changed).
    previous: Mutex<HashMap<StoryId, (Vec<usize>, Arc<ComposedStory>)>>,
}

/// Identity of everything a running header can depend on (stories, spreads, styles, variables).
fn doc_signature(doc: &Document) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    doc.font_scope.hash(&mut h);
    doc.title.hash(&mut h);
    let db = pagenor_fonts::FontDb::global();
    (db.scan_generation(), db.system_fonts_cataloged()).hash(&mut h);
    for (id, st) in &doc.stories {
        (id.0, Arc::as_ptr(st) as usize, st.rev).hash(&mut h);
    }
    for sp in &doc.spreads {
        (Arc::as_ptr(sp) as usize).hash(&mut h);
    }
    (Arc::as_ptr(&doc.styles) as usize).hash(&mut h);
    format!("{:?}", doc.text_variables).hash(&mut h);
    format!("{:?}", doc.sections).hash(&mut h);
    format!("{:?}", doc.conditions).hash(&mut h);
    format!("{:?}", doc.layers).hash(&mut h);
    format!("{:?}", doc.settings).hash(&mut h);
    format!("{:?}", doc.footnote_options).hash(&mut h);
    doc.hyphenation_exceptions.hash(&mut h);
    h.finish()
}

impl Cache {
    pub fn new() -> Self {
        Self::default()
    }

    /// The composed story, from cache or freshly composed. `page` is the absolute page a
    /// parent-page item is shown on (its page number markers and variables are that page's), or
    /// `None` for a story's own frames. Pages are identified by index, not name: names repeat when
    /// sections restart their numbering.
    pub fn get(&self, doc: &Document, sid: StoryId, page: Option<usize>) -> Arc<ComposedStory> {
        self.get_with(doc, sid, page, true)
    }

    fn get_with(&self, doc: &Document, sid: StoryId, page: Option<usize>, cross: bool) -> Arc<ComposedStory> {
        let page = page.filter(|p| *p < doc.page_count());
        let Some(story) = doc.stories.get(&sid) else { return Arc::new(ComposedStory { story: sid, ..Default::default() }) };
        let (mut sig, mut keep_items) = signature(doc, story);
        let neighbours = if cross { crate::wrap::neighbours(doc, sid) } else { Vec::new() };
        let mut keep_stories = Vec::new();
        for n in &neighbours {
            if let Some(ns) = doc.stories.get(n) {
                let (s, k) = signature(doc, ns);
                sig.push(usize::MAX - 1);
                sig.extend(s);
                // A neighbour's numbering moves its text, and with it the objects it wraps around.
                sig.extend(list_starts(doc, ns));
                keep_items.extend(k);
                keep_stories.push(ns.clone());
            }
        }
        if !neighbours.is_empty() {
            // A neighbour's anchor can move when its marker/variables or global composition
            // settings change, without editing its story or frame allocations.
            sig.push(doc_signature(doc) as usize);
        }
        let key = (sid, page, !neighbours.is_empty());
        // The key holds the page's index, which a renumbering doesn't change: its name (section
        // start number, style, prefix) is part of the signature.
        let page_name = page.map(|p| doc.page_name(p));
        let section_marker = page.map(|p| crate::section_marker(doc, p));
        if let Some(name) = &page_name {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (name, &section_marker).hash(&mut h);
            sig.push(h.finish() as usize);
        }
        if story.text.contains(pagenor_doc::story::SECTION_MARKER) {
            // Frames on document pages show their section's marker text.
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            doc.sections.iter().for_each(|s| (s.start, &s.marker).hash(&mut h));
            sig.push(h.finish() as usize);
        }
        let with_vars = crate::vars::has_vars(story);
        let running = with_vars && crate::vars::has_running(doc, story);
        if with_vars {
            // Variables depend on the page count, sections and definitions (and running headers on
            // the whole document).
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{:?}", doc.text_variables).hash(&mut h);
            sig.extend([doc.page_count(), h.finish() as usize]);
            if running {
                append_hash(&mut sig, self.running_index(doc).fingerprint());
            }
        }
        let with_xrefs = crate::xref::has_xrefs(story);
        if with_xrefs {
            // Cross-references show other stories' text and pages.
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{:?}", doc.xref_formats).hash(&mut h);
            append_hash(&mut sig, self.xref_part(doc, sid, story));
            append_hash(&mut sig, h.finish());
        }
        if !story.notes.is_empty() {
            // Footnote numbers continue from earlier stories; layout follows the options.
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{:?}", doc.footnote_options).hash(&mut h);
            sig.extend([doc.footnote_start(sid) as usize, h.finish() as usize]);
        }
        // Endnote numbers continue from stories on earlier pages.
        if !story.endnotes.is_empty() {
            sig.push(doc.endnote_start(sid) as usize);
        }
        // User hyphenation exceptions.
        if !doc.hyphenation_exceptions.is_empty() {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            doc.hyphenation_exceptions.hash(&mut h);
            sig.push(h.finish() as usize);
        }
        // Hidden conditions take their text out of the layout.
        for (i, c) in doc.conditions.iter().enumerate() {
            if !c.visible {
                sig.push(usize::MAX - i);
            }
        }
        // Advanced Type sizes super/subscripts.
        let a = doc.settings.advanced_type;
        sig.extend([a.superscript_size, a.superscript_position, a.subscript_size, a.subscript_position].map(|v| v.to_bits() as usize));
        // Missing glyphs: fallback fonts or the font's box.
        sig.push(usize::from(doc.settings.glyph_fallback));
        // Named lists continue from earlier stories.
        sig.extend(list_starts(doc, story));
        {
            let mut g = self.map.lock().unwrap_or_else(|e| e.into_inner());
            g.1 += 1;
            let stamp = g.1;
            if let Some(e) = g.0.get_mut(&key)
                && e.sig == sig
            {
                e.stamp = stamp;
                return e.out.clone();
            }
        }
        // Parent-page items are composed per page: markers show its name, variables need its index.
        let page = page.filter(|_| with_vars);
        let running = running.then(|| self.running_index(doc));
        let others: Vec<Arc<ComposedStory>> = neighbours.iter().map(|n| self.neighbour(doc, *n)).collect();
        let out = Arc::new(crate::wrap::compose_among(
            doc,
            sid,
            &ComposeOptions { page_name, section_marker, page, running, label: None, xrefs: with_xrefs.then(|| self.xref_index(doc)) },
            &others.iter().map(|o| &**o).collect::<Vec<_>>(),
        ));
        let mut g = self.map.lock().unwrap_or_else(|e| e.into_inner());
        let stamp = g.1;
        if g.0.len() > 4096 {
            g.0.retain(|_, e| stamp - e.stamp < 64);
        }
        let replaced = g.0.insert(key, Entry { sig, _keep: (story.clone(), doc.styles.clone(), keep_items, keep_stories), out: out.clone(), stamp });
        drop(g);
        if key.1.is_none()
            && let Some(old) = replaced
        {
            self.previous.lock().unwrap_or_else(|e| e.into_inner()).insert(sid, (old.sig, old.out));
        }
        out
    }

    /// The cached composition of `sid` made from exactly this version of `doc` (the current
    /// entry or the one it replaced), without composing anything.
    pub fn composed_for(&self, doc: &Document, sid: StoryId) -> Option<Arc<ComposedStory>> {
        let story = doc.stories.get(&sid)?;
        let (sig, _) = signature(doc, story);
        // Only the geometry/story part of the signature (variables etc. add to it).
        let matches = |s: &[usize]| s.len() >= sig.len() && s[..sig.len()] == sig[..];
        {
            let g = self.map.lock().unwrap_or_else(|e| e.into_inner());
            for cross in [true, false] {
                if let Some(e) = g.0.get(&(sid, None, cross))
                    && matches(&e.sig)
                {
                    return Some(e.out.clone());
                }
            }
        }
        let g = self.previous.lock().unwrap_or_else(|e| e.into_inner());
        g.get(&sid).filter(|(s, _)| matches(s)).map(|(_, c)| c.clone())
    }

    /// Frames whose composed content differs between two compositions of a story.
    pub fn changed_frames(a: &ComposedStory, b: &ComposedStory) -> Vec<pagenor_doc::ItemId> {
        let same_line = |x: &crate::Line, y: &crate::Line| {
            x.range == y.range
                && (x.baseline - y.baseline).abs() < 1e-9
                && (x.x0 - y.x0).abs() < 1e-9
                && (x.end_x - y.end_x).abs() < 1e-9
                && x.glyphs.len() == y.glyphs.len()
                && x.glyphs.iter().zip(&y.glyphs).all(|(g, h)| {
                    g.face.id() == h.face.id() && g.gid == h.gid && g.style == h.style && (g.x - h.x).abs() < 1e-9 && (g.y - h.y).abs() < 1e-9
                })
        };
        let mut out = Vec::new();
        for fb in &b.frames {
            let same = a.frame(fb.frame).is_some_and(|fa| {
                fa.lines.len() == fb.lines.len()
                    && fa.lines.iter().zip(&fb.lines).all(|(x, y)| same_line(x, y))
                    && fa.decos == fb.decos
                    && fa.tables.is_empty()
                    && fb.tables.is_empty()
                    && fa.notes.is_empty()
                    && fb.notes.is_empty()
                    && fa.objects.is_empty()
                    && fb.objects.is_empty()
            }) && a.styles == b.styles;
            if !same {
                out.push(fb.frame);
            }
        }
        for fa in &a.frames {
            if b.frame(fa.frame).is_none() {
                out.push(fa.frame);
            }
        }
        out
    }

    /// Story `sid` composed for the wrap of its anchored objects in other stories: without other
    /// stories' anchored objects (no cycles), and outside the cache when it needs the document-wide
    /// indexes (they compose every story).
    fn neighbour(&self, doc: &Document, sid: StoryId) -> Arc<ComposedStory> {
        let indexed =
            doc.stories.get(&sid).is_some_and(|st| crate::xref::has_xrefs(st) || (crate::vars::has_vars(st) && crate::vars::has_running(doc, st)));
        if indexed { Arc::new(crate::wrap::compose_among(doc, sid, &ComposeOptions::default(), &[])) } else { self.get_with(doc, sid, None, false) }
    }

    pub fn clear(&self) {
        self.map.lock().unwrap_or_else(|e| e.into_inner()).0.clear();
        *self.running.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.xrefs.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.plain.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *self.xref_parts.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
    }

    fn xref_part(&self, doc: &Document, sid: StoryId, story: &Story) -> u64 {
        use std::hash::{Hash, Hasher};
        let dsig = doc_signature(doc);
        if Building::any(self) {
            return dsig;
        }
        if let Some(value) = {
            let g = self.xref_parts.lock().unwrap_or_else(|e| e.into_inner());
            (g.0 == dsig).then(|| g.1.get(&sid).copied()).flatten()
        } {
            return value;
        }
        let mut targets = Vec::new();
        if !crate::xref::targets(story, &mut targets) {
            return dsig;
        }
        targets.sort_unstable();
        targets.dedup();
        if !semantic_value_budget(doc, &targets) {
            return dsig;
        }
        let index = self.xref_index(doc);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        doc.chapter_label().hash(&mut h);
        for target in targets {
            target.hash(&mut h);
            index.page(target).hash(&mut h);
            if let Some(v) = doc.xref_values(target) {
                1u8.hash(&mut h);
                (&v.para, &v.para_num, &v.page, &v.anchor_name, &v.chapter, &v.file_name).hash(&mut h);
            } else {
                0u8.hash(&mut h);
            }
        }
        let value = h.finish();
        let mut g = self.xref_parts.lock().unwrap_or_else(|e| e.into_inner());
        if g.0 != dsig {
            *g = (dsig, HashMap::new());
        }
        if g.1.len() >= 512 {
            g.1.clear();
        }
        g.1.insert(sid, value);
        value
    }
    fn plain(&self, doc: &Document, sid: StoryId) -> Option<Arc<ComposedStory>> {
        use std::hash::{Hash, Hasher};
        let story = doc.stories.get(&sid)?;
        if crate::vars::has_running(doc, story)
            || story.frames.iter().any(|f| doc.find(*f).is_none())
            || !crate::wrap::neighbours(doc, sid).is_empty()
        {
            return None;
        }
        let (mut sig, keep) = signature(doc, story);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        debug_hash(&mut h, &(&doc.settings, &doc.sections, &doc.conditions, &doc.text_variables, &doc.footnote_options, &doc.hyphenation_exceptions));
        doc.title.hash(&mut h);
        (doc.page_count(), doc.footnote_start(sid), doc.endnote_start(sid)).hash(&mut h);
        append_hash(&mut sig, h.finish());
        sig.extend(list_starts(doc, story));
        if let Some((old, _, out)) = self.plain.lock().unwrap_or_else(|e| e.into_inner()).get(&sid)
            && *old == sig
        {
            return Some(out.clone());
        }
        let out = Arc::new(crate::compose_story(doc, sid, &ComposeOptions::default()));
        let mut cache = self.plain.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() >= 512 {
            cache.clear();
        }
        cache.insert(sid, (sig, (story.clone(), doc.styles.clone(), keep, Vec::new()), out.clone()));
        Some(out)
    }

    /// Anchor pages for cross-references (rebuilt when the document changes).
    pub fn xref_index(&self, doc: &Document) -> Arc<crate::xref::XrefIndex> {
        let sig = doc_signature(doc);
        if let Some((s, r)) = &*self.xrefs.lock().unwrap_or_else(|e| e.into_inner())
            && *s == sig
        {
            return r.clone();
        }
        let Some(_building) = Building::start(self) else { return Arc::default() };
        let r = Arc::new(crate::xref::XrefIndex::build_with(doc, &|sid| self.get(doc, sid, None), &|sid| self.plain(doc, sid)));
        *self.xrefs.lock().unwrap_or_else(|e| e.into_inner()) = Some((sig, r.clone()));
        r
    }

    /// The running-header index for `doc` (rebuilt when the document changes).
    pub fn running_index(&self, doc: &Document) -> Arc<RunningIndex> {
        let sig = doc_signature(doc);
        if let Some((s, r)) = &*self.running.lock().unwrap_or_else(|e| e.into_inner())
            && *s == sig
        {
            return r.clone();
        }
        let Some(_building) = Building::start(self) else { return Arc::default() };
        let r = Arc::new(RunningIndex::build(doc, &|sid| self.get(doc, sid, None)));
        *self.running.lock().unwrap_or_else(|e| e.into_inner()) = Some((sig, r.clone()));
        r
    }
}

fn signature(doc: &Document, story: &Arc<Story>) -> (Vec<usize>, Vec<Arc<Item>>) {
    // The document's font scope: another document's fonts of the same name set it differently.
    let mut sig =
        vec![Arc::as_ptr(story) as usize, story.rev as usize, Arc::as_ptr(&doc.styles) as usize, doc.sections.len(), doc.font_scope as usize];
    let db = pagenor_fonts::FontDb::global();
    // Capture before composition: discovery during a draw cannot label stale output current.
    sig.extend([db.scan_generation() as usize, usize::from(db.system_fonts_cataloged())]);
    let mut keep = Vec::new();
    let mut spreads = Vec::new();
    // Cache hits also validate frame locations; resolve the whole thread in one walk.
    let locs = doc.find_many(&story.frames);
    for f in &story.frames {
        let Some(loc) = locs.get(f) else {
            // Embedded frames live in another story (possibly in a note/cell),
            // so changing their geometry does not change this story's pointer.
            use std::hash::{Hash, Hasher};
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            if let Some(item) = doc.anchored_item(*f) {
                format!("{item:?}").hash(&mut hash);
            }
            sig.push(hash.finish() as usize);
            continue;
        };
        if let Some(sp) = doc.spread(loc.spread) {
            let top = &sp.items[loc.top()];
            sig.push(Arc::as_ptr(top) as usize);
            keep.push(top.clone());
            // Page position matters for page-number markers.
            sig.push(loc.top());
            if !spreads.contains(&loc.spread) {
                spreads.push(loc.spread);
                for it in &sp.items {
                    let mut wraps = false;
                    it.walk(&mut |i| wraps |= i.has_wrap());
                    if wraps {
                        sig.push(Arc::as_ptr(it) as usize);
                        keep.push(it.clone());
                    }
                }
                sig.push(usize::MAX);
            }
        }
    }
    (sig, keep)
}

/// The start of each named list `story` numbers, for its signature: lists continue from earlier
/// stories. Finding a start walks the stories before it, so lists the story doesn't number (whose
/// start can't change its layout) are left out.
fn list_starts(doc: &Document, story: &pagenor_doc::Story) -> Vec<usize> {
    if doc.settings.lists.is_empty() {
        return Vec::new();
    }
    let numbered = numbered_lists(doc, story);
    doc.settings
        .lists
        .iter()
        .filter(|l| numbered.contains(&l.name))
        .map(|l| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&doc.list_start(story.id, &l.name), &mut h);
            std::hash::Hasher::finish(&h) as usize
        })
        .collect()
}

/// The named lists whose numbers `story`'s own paragraphs show (as composing them asks
/// [`Document::list_start`] for).
fn numbered_lists(doc: &Document, story: &pagenor_doc::Story) -> std::collections::HashSet<String> {
    story
        .paras
        .iter()
        .map(|p| doc.styles.resolve_para(p).0)
        .filter(|pp| pp.list_type == pagenor_doc::ListType::Numbers && !pp.list_name.is_empty())
        .map(|pp| pp.list_name.clone())
        .collect()
}

thread_local! {static BUILDING:std::cell::RefCell<Vec<usize>>=const {std::cell::RefCell::new(Vec::new())};}
struct Building(usize);
impl Building {
    fn any(cache: &Cache) -> bool {
        let key = cache as *const Cache as usize;
        BUILDING.with_borrow(|v| v.contains(&key))
    }
    fn start(cache: &Cache) -> Option<Self> {
        let key = cache as *const Cache as usize;
        BUILDING.with_borrow_mut(|v| {
            if v.len() >= 32 || v.contains(&key) {
                None
            } else {
                v.push(key);
                Some(Self(key))
            }
        })
    }
}
impl Drop for Building {
    fn drop(&mut self) {
        BUILDING.with_borrow_mut(|v| v.retain(|key| *key != self.0));
    }
}

fn append_hash(sig: &mut Vec<usize>, hash: u64) {
    sig.extend([hash as u32 as usize, (hash >> 32) as usize]);
}

/// Semantic invalidation is an optimization. Refuse excessive input before cloning
/// destination text or expanding number expressions, and retain coarse invalidation.
fn semantic_value_budget(doc: &Document, targets: &[u64]) -> bool {
    if targets.len() > 64 || doc.title.len() > 4096 || doc.styles.paragraph.len() > 256 {
        return false;
    }
    let Some(text_bytes) = doc.stories.values().try_fold(0usize, |n, st| n.checked_add(st.text.len())) else { return false };
    if text_bytes > 8 * 1024 * 1024 || text_bytes.checked_mul(targets.len()).is_none_or(|n| n > 16 * 1024 * 1024) {
        return false;
    }
    if doc.styles.paragraph.iter().any(|p| p.para.number_expression.as_ref().is_some_and(|s| s.len() > 256)) {
        return false;
    }
    let Ok(cost) = pagenor_doc::generated::metadata_size(&doc.styles, 256 * 1024) else {
        return false;
    };
    let mut left = 256 * 1024 - cost;
    for st in doc.stories.values() {
        if st.paras.len() > 4096 || st.paras.iter().any(|p| p.para.number_expression.as_ref().is_some_and(|s| s.len() > 256)) {
            return false;
        }
        let Ok(cost) = pagenor_doc::generated::metadata_size(&st.paras, left) else {
            return false;
        };
        left -= cost;
    }
    !targets.iter().any(|id| doc.anchor(*id).is_some_and(|a| a.name.len() > 4096))
}

/// Hash formatted metadata without allocating an intermediate String.
fn debug_hash(hash: &mut impl std::hash::Hasher, value: &impl std::fmt::Debug) {
    struct Sink<'a, H>(&'a mut H);
    impl<H: std::hash::Hasher> std::fmt::Write for Sink<'_, H> {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.write(s.as_bytes());
            Ok(())
        }
    }
    let _ = std::fmt::write(&mut Sink(hash), format_args!("{value:?}"));
}

#[cfg(test)]
mod semantic_budget_regressions {
    use super::*;
    #[test]
    fn excessive_semantic_metadata_uses_coarse_invalidation_without_expansion() {
        let mut doc = Document::new(&Default::default());
        assert!(semantic_value_budget(&doc, &[1]));
        Arc::make_mut(&mut doc.styles).paragraph[0].para.number_expression = Some("^#".repeat(4096));
        assert!(!semantic_value_budget(&doc, &[1]));
        let doc = Document::new(&Default::default());
        assert!(!semantic_value_budget(&doc, &(1..=65).collect::<Vec<_>>()));
        assert!(pagenor_doc::generated::metadata_size(&"abcd", 3).is_err());
    }
}

#[cfg(test)]
mod semantic_plain_cache_regressions {
    use super::*;
    use pagenor_doc::{ItemId, ParaFormat, Shape, SpreadRef, WrapMode};
    use pagenor_geom::Rect;
    #[test]
    fn plain_composition_reuses_unrelated_edits_but_tracks_scope_sections_and_wrap() {
        #[cfg(not(target_arch = "wasm32"))]
        {
            const CHILD: &str = "PAGENOR_TEST_PLAIN_CACHE_ISOLATED";
            if std::env::var_os(CHILD).is_none() {
                let output = std::process::Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "cache::semantic_plain_cache_regressions::plain_composition_reuses_unrelated_edits_but_tracks_scope_sections_and_wrap",
                        "--nocapture",
                    ])
                    .env(CHILD, "1")
                    .output()
                    .unwrap();
                assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
                return;
            }
            pagenor_fonts::FontDb::global().load_system_fonts();
        }
        let mut doc = Document::new(&Default::default());
        let layer = doc.default_layer();
        let (_, sid) = doc.add_text_frame(SpreadRef::Doc(0), Rect::new(0., 0., 200., 300.), layer, "Plain text", ParaFormat::default()).unwrap();
        let cache = Cache::new();
        let first = cache.plain(&doc, sid).unwrap();
        assert!(Arc::ptr_eq(&first, &cache.plain(&doc, sid).unwrap()));
        let (_, other) = doc.add_text_frame(SpreadRef::Doc(0), Rect::new(250., 0., 400., 300.), layer, "Unrelated", ParaFormat::default()).unwrap();
        doc.story_mut(other).unwrap().insert(0, "An edit ");
        assert!(Arc::ptr_eq(&first, &cache.plain(&doc, sid).unwrap()));
        doc.font_scope = doc.font_scope.wrapping_add(1);
        let scoped = cache.plain(&doc, sid).unwrap();
        assert!(!Arc::ptr_eq(&first, &scoped));
        doc.sections[0].start_number = Some(10);
        let renumbered = cache.plain(&doc, sid).unwrap();
        assert!(!Arc::ptr_eq(&scoped, &renumbered));
        let mut item = Item::new(ItemId(doc.alloc()), layer, Shape::Rectangle, pagenor_geom::shapes::rectangle(Rect::new(0., 0., 80., 60.)));
        item.wrap.mode = WrapMode::BoundingBox;
        doc.insert_item(SpreadRef::Doc(0), item, None).unwrap();
        let wrapped = cache.plain(&doc, sid).unwrap();
        assert!(!Arc::ptr_eq(&renumbered, &wrapped));
        assert_ne!(renumbered.frames[0].lines[0].x0, wrapped.frames[0].lines[0].x0);
        let before_signature = doc_signature(&doc);
        let db = pagenor_fonts::FontDb::global();
        let generation = db.scan_generation();
        assert_eq!(db.add_font(pagenor_fonts::testing::font_with("Pagenor Isolated Plain Cache Generation", &['X']).unwrap()), 1);
        assert!(db.scan_generation() > generation);
        assert_ne!(before_signature, doc_signature(&doc));
        let refreshed = cache.plain(&doc, sid).unwrap();
        assert!(!Arc::ptr_eq(&wrapped, &refreshed));
        doc.title = "New filename for generated text".into();
        assert!(!Arc::ptr_eq(&refreshed, &cache.plain(&doc, sid).unwrap()));
        // A normal long book remains eligible for semantic reuse. An unrelated
        // story edit must not re-compose its cross-reference source.
        let body = "Body paragraph\n".repeat(500);
        doc.story_mut(other).unwrap().insert(0, &body);
        let target = doc.paragraph_anchor(other, 0).unwrap();
        let (_, source) = doc.add_text_frame(SpreadRef::Doc(0), Rect::new(300., 400., 500., 650.), layer, "See ", ParaFormat::default()).unwrap();
        doc.story_mut(source).unwrap().insert_xref(4, pagenor_doc::CrossRef { target, format: "Paragraph Text".into() });
        let shown = cache.get(&doc, source, None);
        doc.story_mut(sid).unwrap().insert(0, "An unrelated edit ");
        assert!(Arc::ptr_eq(&shown, &cache.get(&doc, source, None)), "compact metadata keeps normal books eligible");
    }
    #[test]
    fn nested_references_and_variables_keep_conservative_invalidation() {
        let mut doc = Document::new(&Default::default());
        let layer = doc.default_layer();
        let (_, sid) = doc.add_text_frame(SpreadRef::Doc(0), Rect::new(0., 0., 200., 300.), layer, "", ParaFormat::default()).unwrap();
        let mut table = pagenor_doc::Table::new(1, 1, 1, 0, 0, 100.);
        table.cells[0].text.insert_xref(0, pagenor_doc::CrossRef { target: 123, format: "Page Number".into() });
        doc.story_mut(sid).unwrap().tables.insert(1, Arc::new(table));
        let st = doc.story(sid).unwrap();
        assert!(crate::xref::has_xrefs(st));
        let mut targets = Vec::new();
        assert!(crate::xref::targets(st, &mut targets));
        assert_eq!(targets, vec![123]);
        let index = doc.text_variables.len();
        doc.text_variables.push(pagenor_doc::vars::TextVariable::new(
            "Nested running header",
            pagenor_doc::vars::VarKind::RunningHeader { style: "Heading".into(), use_: Default::default(), character: false },
        ));
        let st = doc.story_mut(sid).unwrap();
        st.insert_note(0, "", ParaFormat::default()).unwrap();
        let note = Arc::make_mut(&mut st.notes[0]);
        note.text.insert(0, &pagenor_doc::vars::var_char(index).unwrap().to_string());
        assert!(crate::vars::has_vars(doc.story(sid).unwrap()));
        assert!(crate::vars::has_running(&doc, doc.story(sid).unwrap()));
        assert!(Cache::new().plain(&doc, sid).is_none(), "nested running text cannot reuse a page-independent plain composition");
    }
}
