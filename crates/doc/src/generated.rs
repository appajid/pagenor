//! Shared, bounded generated text for story-based export writers.
use crate::{ANCHOR_MARK, Document, Story, XREF_MARK, xref};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
pub const MAX_EXPORT_TEXT: usize = 64 * 1024 * 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeneratedError(pub &'static str);
impl std::fmt::Display for GeneratedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for GeneratedError {}
type Result<T> = std::result::Result<T, GeneratedError>;
const LIMIT: GeneratedError = GeneratedError("generated export text exceeds its size or complexity limit");
struct StoryData<'a> {
    _source: &'a Story,
    deleted: Vec<bool>,
    ranges: Vec<Range<usize>>,
    visible: Vec<Range<usize>>,
    labels: Vec<Option<String>>,
    xrefs: Vec<usize>,
}
/// One checked export context, shared by the document and its nested table cells.
/// Page values come from one host composition; libraries without it show `?`.
pub struct Context<'a> {
    doc: &'a Document,
    pages: Option<&'a HashMap<u64, String>>,
    targets: HashMap<u64, (&'a Story, usize, &'a str)>,
    stories: RefCell<HashMap<usize, Rc<StoryData<'a>>>>,
    values: RefCell<HashMap<u64, Rc<xref::XrefValues>>>,
    cache_left: Cell<usize>,
    generated_left: Cell<usize>,
}
impl<'a> Context<'a> {
    pub fn new(doc: &'a Document, pages: Option<&'a HashMap<u64, String>>) -> Result<Self> {
        if doc.stories.len() > 65536
            || doc.title.len() > 4096
            || doc.page_count() > 65536
            || doc.sections.len() > 65536
            || doc.sections.iter().any(|s| s.prefix.len() > 1024)
        {
            return Err(LIMIT);
        }
        if pages.is_some_and(|pages| pages.len() > 65536 || pages.values().any(|name| name.len() > 4096)) {
            return Err(LIMIT);
        }
        let mut meta = Metadata(32 * 1024 * 1024);
        for style in &doc.styles.paragraph {
            let mut per_style = Metadata(16 * 1024);
            metadata(&mut per_style, style)?;
        }
        for style in &doc.styles.character {
            let mut per_style = Metadata(16 * 1024);
            metadata(&mut per_style, style)?;
        }

        metadata(&mut meta, &(&doc.styles, &doc.settings, &doc.conditions, &doc.xref_formats, &doc.text_variables, &doc.sections))?;
        let mut pending: Vec<_> = doc.stories.values().map(|s| (&**s, 0usize)).collect();
        let mut bytes = 0usize;
        let mut visited = 0usize;
        let mut targets = HashMap::new();
        while let Some((st, depth)) = pending.pop() {
            visited += 1;
            if depth > 16 || visited > 65536 {
                return Err(LIMIT);
            }
            bytes = bytes.checked_add(st.text.len()).filter(|n| *n <= MAX_EXPORT_TEXT).ok_or(LIMIT)?;
            validate_story(doc, st, &mut meta)?;
            // Root-story anchors are document destinations. Cell/note StoryId(0) is not.
            if doc.stories.get(&st.id).is_some_and(|root| std::ptr::eq(&**root, st)) {
                if targets.len().saturating_add(st.anchors.len()) > 65536 {
                    return Err(LIMIT);
                }
                for ((pos, _), anchor) in st.text.match_indices(ANCHOR_MARK).zip(&st.anchors) {
                    if anchor.name.len() > 4096 {
                        return Err(LIMIT);
                    }
                    if targets.insert(anchor.id, (st, pos, anchor.name.as_str())).is_some() {
                        return Err(GeneratedError("duplicate text anchor in export"));
                    }
                }
            }
            for nested in st.tables.values().flat_map(|t| t.cells.iter().map(|c| &c.text)).chain(st.notes.iter().chain(&st.endnotes).map(|n| &n.text))
            {
                if pending.len() >= 65536usize.saturating_sub(visited) {
                    return Err(LIMIT);
                }
                pending.push((nested, depth + 1));
            }
        }
        Ok(Self {
            doc,
            pages,
            targets,
            stories: RefCell::new(HashMap::new()),
            values: RefCell::new(HashMap::new()),
            cache_left: Cell::new(MAX_EXPORT_TEXT),
            generated_left: Cell::new(MAX_EXPORT_TEXT),
        })
    }
    fn data(&self, st: &'a Story) -> Result<Rc<StoryData<'a>>> {
        let key = st as *const Story as usize;
        if let Some(data) = self.stories.borrow().get(&key) {
            return Ok(data.clone());
        }
        if self.stories.borrow().len() >= 65536 {
            return Err(LIMIT);
        }
        // A selected story can also be supplied independently of doc.stories.
        // Validate it before paragraph/run vectors or resolved strings are built.
        let mut metadata_left = Metadata(32 * 1024 * 1024);
        validate_story(self.doc, st, &mut metadata_left)?;
        // Reserve the maximum vector storage before constructing the cached spans.
        let vector_bytes = st
            .paras
            .len()
            .checked_mul(std::mem::size_of::<Range<usize>>() + std::mem::size_of::<bool>())
            .and_then(|n| {
                st.chars
                    .len()
                    .checked_add(st.paras.len())
                    .and_then(|m| m.checked_mul(std::mem::size_of::<Range<usize>>()))
                    .and_then(|m| n.checked_add(m))
            })
            .and_then(|n| st.xrefs.len().checked_mul(std::mem::size_of::<usize>()).and_then(|m| n.checked_add(m)))
            .ok_or(LIMIT)?;
        take(&self.cache_left, vector_bytes)?;
        let ranges = st.para_ranges();
        let runs: Vec<_> = st.runs().collect();
        let mut visible: Vec<Range<usize>> = Vec::new();
        let mut run = 0usize;
        for (pi, range) in ranges.iter().enumerate() {
            let Some(para) = st.paras.get(pi) else {
                return Err(GeneratedError("invalid paragraph metadata in export"));
            };
            let (_, base) = self.doc.styles.resolve_para(para);
            while runs.get(run).is_some_and(|(r, _)| r.end <= range.start) {
                run += 1;
            }
            for (r, format) in runs.iter().skip(run).take_while(|(r, _)| r.start < range.end) {
                let props = self.doc.styles.resolve_char(&base, format);
                if props.change == crate::ChangeMark::Deleted || self.doc.conditions_hide(&props.conditions) {
                    continue;
                }
                let span = r.start.max(range.start)..r.end.min(range.end);
                if span.is_empty() {
                    continue;
                }
                if let Some(last) = visible.last_mut()
                    && last.end == span.start
                {
                    last.end = span.end;
                } else {
                    visible.push(span);
                }
            }
        }
        let labels = self.doc.story_labels_within(st, self.cache_left.get()).ok_or(LIMIT)?;
        let held = labels
            .iter()
            .try_fold(0usize, |n, label| {
                n.checked_add(std::mem::size_of::<Option<String>>()).and_then(|n| n.checked_add(label.as_ref().map_or(0, String::len)))
            })
            .ok_or(LIMIT)?;
        take(&self.cache_left, held)?;
        let xrefs = if st.xrefs.is_empty() { Vec::new() } else { st.text.match_indices(XREF_MARK).map(|(at, _)| at).collect() };
        let deleted = st.deleted_paras(&ranges);
        let data = Rc::new(StoryData { _source: st, deleted, ranges, visible, labels, xrefs });
        self.stories.borrow_mut().insert(key, data.clone());
        Ok(data)
    }
    /// Visible source spans, including resolved inherited conditions and tracked deletion.
    pub fn visible(&self, st: &'a Story) -> Result<Vec<Range<usize>>> {
        Ok(self.data(st)?.visible.clone())
    }
    pub fn deleted_paragraph(&self, st: &'a Story, paragraph: usize) -> Result<bool> {
        Ok(self.data(st)?.deleted.get(paragraph).copied().unwrap_or(false))
    }
    pub fn label(&self, st: &'a Story, paragraph: usize) -> Result<Option<String>> {
        let data = self.data(st)?;
        let Some(label) = data.labels.get(paragraph).and_then(Option::as_ref) else {
            return Ok(None);
        };
        take(&self.generated_left, label.len())?;
        Ok(Some(label.clone()))
    }
    pub fn variable(&self, c: char) -> Result<Option<String>> {
        let Some(index) = crate::vars::var_index(c) else { return Ok(None) };
        let text = self.doc.variable_value(index, None).unwrap_or_default();
        take(&self.generated_left, text.len())?;
        Ok(Some(text))
    }
    fn target_values(&self, id: u64) -> Result<Option<Rc<xref::XrefValues>>> {
        if let Some(values) = self.values.borrow().get(&id) {
            return Ok(Some(values.clone()));
        }
        let Some(&(st, pos, name)) = self.targets.get(&id) else {
            return Ok(None);
        };
        let data = self.data(st)?;
        let pi = data.ranges.partition_point(|r| r.end < pos).min(data.ranges.len().saturating_sub(1));
        let Some(range) = data.ranges.get(pi) else {
            return Ok(None);
        };
        let mut para = String::new();
        for span in data.visible.iter().skip(data.visible.partition_point(|s| s.end <= range.start)).take_while(|s| s.start < range.end) {
            let Some(text) = st.text.get(span.start.max(range.start)..span.end.min(range.end)) else {
                return Err(GeneratedError("invalid text span in export"));
            };
            for c in text.chars() {
                if internal_marker(c) || crate::vars::var_index(c).is_some() {
                    continue;
                }
                let c = if matches!(c, '\t' | '\u{2028}') { ' ' } else { c };
                take(&self.cache_left, c.len_utf8())?;
                para.push(c);
            }
        }
        let numbered = st.paras.get(pi).is_some_and(|pf| self.doc.styles.resolve_para(pf).0.list_type == crate::ListType::Numbers);
        let para_num = if numbered { data.labels.get(pi).and_then(Option::as_ref).map(|s| s.trim_end()).unwrap_or("") } else { "" };
        let page = self.pages.and_then(|pages| pages.get(&id)).map(String::as_str).unwrap_or("?");
        let chapter = self.doc.chapter_label();
        take(
            &self.cache_left,
            name.len().saturating_add(para_num.len()).saturating_add(page.len()).saturating_add(chapter.len()).saturating_add(self.doc.title.len()),
        )?;
        let values = Rc::new(xref::XrefValues {
            para,
            para_num: para_num.to_owned(),
            page: page.into(),
            anchor_name: name.into(),
            chapter,
            file_name: self.doc.title.clone(),
        });
        self.values.borrow_mut().insert(id, values.clone());
        Ok(Some(values))
    }
    pub fn reference(&self, st: &'a Story, pos: usize) -> Result<String> {
        let data = self.data(st)?;
        let Some(x) = data.xrefs.binary_search(&pos).ok().and_then(|index| st.xrefs.get(index)) else {
            return Err(GeneratedError("cross-reference marker has no reference in export"));
        };
        let Some(values) = self.target_values(x.target)? else {
            take(&self.generated_left, 2)?;
            return Ok("??".into());
        };
        let template = self.doc.xref_format(&x.format).map(|f| f.definition.as_str()).unwrap_or("<fullPara />");
        let shown = xref::expand_within(template, &values, self.generated_left.get()).ok_or(LIMIT)?;
        take(&self.generated_left, shown.len())?;
        Ok(shown.replace('\t', " "))
    }
}
fn take(left: &Cell<usize>, n: usize) -> Result<()> {
    left.set(left.get().checked_sub(n).ok_or(LIMIT)?);
    Ok(())
}
struct Metadata(usize);
impl std::io::Write for Metadata {
    fn write(&mut self, s: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.checked_sub(s.len()).ok_or_else(|| std::io::Error::other(LIMIT))?;
        Ok(s.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn metadata(counter: &mut Metadata, value: &impl serde::Serialize) -> Result<()> {
    serde_json::to_writer(counter, value).map_err(|_| LIMIT)
}
/// Count compact serialized metadata without constructing an intermediate value or String.
pub fn metadata_size(value: &impl serde::Serialize, max: usize) -> Result<usize> {
    let mut counter = Metadata(max);
    metadata(&mut counter, value)?;
    Ok(max - counter.0)
}
fn validate_story(doc: &Document, st: &Story, meta: &mut Metadata) -> Result<()> {
    if st.text.len() > MAX_EXPORT_TEXT
        || st.paras.len() > 65536
        || st.chars.len() > 262144
        || st.text.bytes().filter(|b| *b == b'\n').count().checked_add(1) != Some(st.paras.len())
        || st.xrefs.len() > 65536
        || st.anchors.len() > 65536
    {
        return Err(LIMIT);
    }
    metadata(meta, &(&st.paras, &st.chars))?;
    for para in &st.paras {
        metadata(&mut Metadata(16 * 1024), para)?;
        let (p, _) = doc.styles.resolve_para(para);
        if p.number_expression.len() > 1024 || p.bullet_char.len() > 1024 || p.list_separator.len() > 1024 {
            return Err(LIMIT);
        }
    }
    let mut end = 0usize;
    for run in &st.chars {
        metadata(&mut Metadata(16 * 1024), run)?;
        end = end.checked_add(run.len).filter(|n| *n <= st.text.len()).ok_or(LIMIT)?;
        if !st.text.is_char_boundary(end) {
            return Err(GeneratedError("invalid character run in export"));
        }
    }
    if st.chars.is_empty() || (!st.text.is_empty() && st.chars.iter().any(|r| r.len == 0)) || end != st.text.len() {
        return Err(GeneratedError("invalid character runs in export"));
    }
    if st.text.matches(XREF_MARK).count() != st.xrefs.len() || st.text.matches(ANCHOR_MARK).count() != st.anchors.len() {
        return Err(GeneratedError("invalid generated text markers in export"));
    }
    Ok(())
}
/// Actual internal marks, deliberately excluding unrelated legacy private-use glyphs.
pub fn internal_marker(c: char) -> bool {
    crate::story::is_break_char(c)
        || matches!(
            c,
            crate::PAGE_NUMBER
                | crate::NEXT_PAGE_NUMBER
                | crate::PREV_PAGE_NUMBER
                | crate::SECTION_MARKER
                | crate::story::INDENT_HERE
                | crate::story::RIGHT_INDENT_TAB
                | ANCHOR_MARK
                | XREF_MARK
                | crate::TABLE_ANCHOR
                | crate::FOOTNOTE_REF
                | crate::ENDNOTE_REF
                | crate::OBJECT_MARK
                | crate::INDEX_MARK
                | crate::NOTE_MARK
        )
}
/// A String-like sink that refuses additional allocations after its output limit.
/// Writers check `finish`; a size failure never becomes an apparently successful truncated file.
pub struct Output {
    text: String,
    limit: usize,
    failed: bool,
}
impl Output {
    pub fn new(limit: usize) -> Self {
        Self { text: String::new(), limit, failed: false }
    }
    pub fn push_str(&mut self, s: &str) {
        if self.failed {
            return;
        }
        if self.text.len().checked_add(s.len()).is_none_or(|n| n > self.limit) {
            self.failed = true;
            return;
        }
        self.text.push_str(s);
    }
    pub fn push(&mut self, c: char) {
        let mut bytes = [0u8; 4];
        self.push_str(c.encode_utf8(&mut bytes));
    }
    pub fn check(&self) -> Result<()> {
        if self.failed { Err(LIMIT) } else { Ok(()) }
    }
    pub fn finish(self) -> Result<String> {
        if self.failed { Err(LIMIT) } else { Ok(self.text) }
    }
}
impl std::fmt::Write for Output {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.push_str(s);
        if self.failed { Err(std::fmt::Error) } else { Ok(()) }
    }
}

#[cfg(test)]
mod regressions {
    use super::*;
    use crate::{ParaFormat, SpreadRef, StoryId, geom::Rect};
    #[test]
    fn destinations_use_visible_text_list_number_and_one_shared_value() {
        let mut doc = Document::new(&Default::default());
        let layer = doc.default_layer();
        let (_, sid) = doc
            .add_text_frame(
                SpreadRef::Doc(0),
                Rect::new(0., 0., 300., 500.),
                layer,
                "One\nNarrative\nTwo hidden gone \u{E055}😀",
                ParaFormat::default(),
            )
            .unwrap();
        let st = doc.story_mut(sid).unwrap();
        for i in [0, 2] {
            st.paras[i].para.list_type = Some(crate::ListType::Numbers);
        }
        let at = st.text.find("gone").unwrap();
        st.format_chars(at..at + 4, |f| f.over.change = Some(crate::ChangeMark::Deleted));
        let at = st.text.find("hidden").unwrap();
        st.format_chars(at..at + 6, |f| f.over.conditions = Some(vec!["Invisible".into()]));
        doc.conditions.push(crate::Condition { name: "Invisible".into(), visible: false, color: [0, 0, 0] });
        let at = doc.story(sid).unwrap().text.find("Two").unwrap();
        let target = doc.paragraph_anchor(sid, at).unwrap();
        let st = doc.story_mut(sid).unwrap();
        st.insert(st.len(), "\nSee ");
        let pos = st.len();
        st.insert_xref(pos, crate::CrossRef { target, format: "Full Paragraph & Page Number".into() });
        let source = serde_json::to_vec(&doc).unwrap();
        let pages = HashMap::from([(target, "33".into())]);
        let context = Context::new(&doc, Some(&pages)).unwrap();
        let st = doc.story(sid).unwrap();
        let shown = context.reference(st, pos).unwrap();
        assert_eq!(shown, "“2. Two   \u{E055}😀” on page 33");
        let first = context.target_values(target).unwrap().unwrap();
        let held = context.cache_left.get();
        let second = context.target_values(target).unwrap().unwrap();
        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(held, context.cache_left.get());
        context.generated_left.set(2);
        assert!(context.reference(st, pos).is_err());
        assert_eq!(serde_json::to_vec(&doc).unwrap(), source);
    }
    #[test]
    fn ordinary_long_books_fit_compact_metadata_and_errors_are_explicit() {
        let mut doc = Document::new(&Default::default());
        let layer = doc.default_layer();
        let text = std::iter::repeat_n("A paragraph", 20000).collect::<Vec<_>>().join("\n");
        let (_, sid) = doc.add_text_frame(SpreadRef::Doc(0), Rect::new(0., 0., 300., 500.), layer, &text, ParaFormat::default()).unwrap();
        let context = Context::new(&doc, None).unwrap();
        assert_eq!(context.data(doc.story(sid).unwrap()).unwrap().ranges.len(), 20000);
        let mut output = Output::new(3);
        output.push('😀');
        assert!(output.check().is_err());
        assert!(output.finish().is_err());
        let mut bad = Story::with_text(StoryId(0), "Text", Default::default());
        bad.chars[0].len = usize::MAX;
        assert!(context.visible(&bad).is_err());
        let mut bad_doc = doc.clone();
        bad_doc.title = "x".repeat(4097);
        assert!(Context::new(&bad_doc, None).is_err());
    }
}
