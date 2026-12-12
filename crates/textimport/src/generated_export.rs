//! Checked document-aware Text Only export. Existing legacy API stays available.
use pagenor_doc::generated::{Context, GeneratedError, MAX_EXPORT_TEXT, Output, internal_marker};
use pagenor_doc::story::{FORCED_LINE_BREAK, NEXT_PAGE_NUMBER, PAGE_NUMBER, PREV_PAGE_NUMBER, TABLE_ANCHOR};
use pagenor_doc::{Document, Story};
use std::collections::HashMap;
type Result<T> = std::result::Result<T, GeneratedError>;
pub fn plain_text_with<'a>(doc: &'a Document, story: &'a Story, pages: Option<&'a HashMap<u64, String>>) -> Result<String> {
    let context = Context::new(doc, pages)?;
    let mut output = Output::new(MAX_EXPORT_TEXT);
    story_to(&context, story, false, 0, &mut output)?;
    output.finish()
}
fn story_to<'a>(context: &Context<'a>, story: &'a Story, cell: bool, depth: usize, out: &mut Output) -> Result<()> {
    if depth > 16 {
        return Err(GeneratedError("table text nesting exceeds the export limit"));
    }
    let visible = context.visible(story)?;
    let mut emitted = false;
    for (paragraph, range) in story.para_ranges().iter().enumerate() {
        out.check()?;
        if context.deleted_paragraph(story, paragraph)? {
            continue;
        }
        if emitted {
            out.push_str(if cell { " " } else { "\r\n" });
        }
        emitted = true;
        if story.paras.get(paragraph).and_then(|p| p.table).is_none()
            && let Some(label) = context.label(story, paragraph)?
        {
            if cell {
                out.push_str(&label.replace(['\t', '\r', '\n', '\u{2028}'], " "));
            } else {
                out.push_str(&label);
            }
        }
        for span in visible.iter().skip(visible.partition_point(|s| s.end <= range.start)).take_while(|s| s.start < range.end) {
            let start = span.start.max(range.start);
            let end = span.end.min(range.end);
            let text = story.text.get(start..end).ok_or(GeneratedError("invalid text span in export"))?;
            for (offset, c) in text.char_indices() {
                match c {
                    pagenor_doc::XREF_MARK => {
                        let shown = context.reference(story, start + offset)?;
                        if cell {
                            out.push_str(&shown.replace(['\t', '\r', '\n', '\u{2028}'], " "));
                        } else {
                            out.push_str(&shown);
                        }
                    }
                    TABLE_ANCHOR => {
                        let id = story.paras.get(paragraph).and_then(|p| p.table).ok_or(GeneratedError("table marker has no table in export"))?;
                        table_to(context, story, id, cell, depth + 1, out)?;
                    }
                    PAGE_NUMBER | NEXT_PAGE_NUMBER | PREV_PAGE_NUMBER => out.push('#'),
                    FORCED_LINE_BREAK => out.push_str(if cell { " " } else { "\n" }),
                    '\t' if cell => out.push(' '),
                    c if pagenor_doc::vars::var_index(c).is_some() => {
                        let shown = context.variable(c)?.unwrap_or_default();
                        if cell {
                            out.push_str(&shown.replace(['\t', '\r', '\n', '\u{2028}'], " "));
                        } else {
                            out.push_str(&shown);
                        }
                    }
                    c if internal_marker(c) => {}
                    c => out.push(c),
                }
            }
        }
    }
    Ok(())
}
fn table_to<'a>(context: &Context<'a>, story: &'a Story, id: u64, inside_cell: bool, depth: usize, out: &mut Output) -> Result<()> {
    let table = story.tables.get(&id).ok_or(GeneratedError("missing table in export"))?;
    let (rows, cols) = (table.nrows(), table.ncols());
    let count = rows.checked_mul(cols).filter(|n| *n <= 4096).ok_or(GeneratedError("table grid exceeds export limits"))?;
    if cols == 0
        || rows == 0
        || table.cells.len() != count
        || table.cells.iter().any(|cell| cell.row_span as usize > rows || cell.col_span as usize > cols)
    {
        return Err(GeneratedError("invalid table grid in export"));
    }
    let owners = table.owners();
    for row in 0..rows {
        out.check()?;
        if row > 0 {
            out.push_str(if inside_cell { " " } else { "\r\n" });
        }
        for col in 0..cols {
            if col > 0 {
                out.push_str(if inside_cell { " " } else { "\t" });
            }
            let index = row.checked_mul(cols).and_then(|n| n.checked_add(col)).ok_or(GeneratedError("invalid table index in export"))?;
            if owners.get(index) != Some(&(row, col)) {
                continue;
            }
            let cell = table.cells.get(index).ok_or(GeneratedError("invalid table cell in export"))?;
            story_to(context, &cell.text, true, depth, out)?;
        }
    }
    Ok(())
}

// Checked RTF projection; appended to the checked text-export module during P11.76.
use pagenor_doc::{CharFormat, CharRun, ListType, ParaFormat, story::NO_CHAR_STYLE};
struct Projection {
    story: Story,
    metadata_left: usize,
}
impl Projection {
    fn new(id: pagenor_doc::StoryId) -> Self {
        let mut story = Story::new(id);
        story.paras.clear();
        story.chars.clear();
        Self { story, metadata_left: MAX_EXPORT_TEXT }
    }
    fn append(&mut self, text: &str, format: &CharFormat) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        let len = self
            .story
            .text
            .len()
            .checked_add(text.len())
            .filter(|n| *n <= MAX_EXPORT_TEXT)
            .ok_or(GeneratedError("RTF projection exceeds export limits"))?;
        if let Some(last) = self.story.chars.last_mut()
            && last.format == *format
        {
            last.len += text.len();
        } else {
            if self.story.chars.len() >= 262144 {
                return Err(GeneratedError("RTF run count exceeds export limits"));
            }
            let cost = pagenor_doc::generated::metadata_size(format, self.metadata_left)?;
            self.metadata_left =
                self.metadata_left.checked_sub(cost + std::mem::size_of::<CharRun>()).ok_or(GeneratedError("RTF metadata exceeds export limits"))?;
            self.story.chars.push(CharRun { len: text.len(), format: format.clone() });
        }
        self.story.text.reserve(len - self.story.text.len());
        self.story.text.push_str(text);
        Ok(())
    }
    fn paragraph(&mut self, format: &ParaFormat) -> Result<()> {
        if self.story.paras.len() >= 65536 {
            return Err(GeneratedError("RTF paragraph count exceeds export limits"));
        }
        let cost = pagenor_doc::generated::metadata_size(format, self.metadata_left)?;
        self.metadata_left =
            self.metadata_left.checked_sub(cost + std::mem::size_of::<ParaFormat>()).ok_or(GeneratedError("RTF metadata exceeds export limits"))?;
        let mut format = format.clone();
        format.table = None;
        self.story.paras.push(format);
        Ok(())
    }
    fn finish(mut self) -> Story {
        if self.story.paras.is_empty() {
            self.story.paras.push(ParaFormat::default());
        }
        if self.story.chars.is_empty() {
            self.story.chars.push(CharRun { len: 0, format: CharFormat::default() });
        }
        self.story
    }
}
fn generated_inline(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\u{2028}")
}
fn project<'a>(doc: &Document, context: &Context<'a>, story: &'a Story) -> Result<Story> {
    let visible = context.visible(story)?;
    let runs: Vec<_> = story.runs().collect();
    let mut out = Projection::new(story.id);
    for (pi, range) in story.para_ranges().iter().enumerate() {
        if context.deleted_paragraph(story, pi)? {
            continue;
        }
        if !out.story.paras.is_empty() {
            out.append("\n", &CharFormat::default())?;
        }
        let pf = story.paras.get(pi).ok_or(GeneratedError("missing RTF paragraph format"))?;
        out.paragraph(pf)?;
        if pf.table.is_none()
            && let Some(label) = context.label(story, pi)?
        {
            let (pp, _) = doc.styles.resolve_para(pf);
            let mut format = CharFormat {
                style: match pp.list_type {
                    ListType::Bullets => pp.bullet_char_style.clone(),
                    ListType::Numbers => pp.number_char_style.clone(),
                    _ => NO_CHAR_STYLE.into(),
                },
                ..Default::default()
            };
            if pp.list_type == ListType::Bullets {
                if !pp.bullet_font.is_empty() {
                    format.over.font_family = Some(pp.bullet_font);
                }
                if !pp.bullet_font_style.is_empty() {
                    format.over.font_style = Some(pp.bullet_font_style);
                }
            }
            out.append(&generated_inline(&label), &format)?;
        }
        for span in visible.iter().skip(visible.partition_point(|s| s.end <= range.start)).take_while(|s| s.start < range.end) {
            let a = span.start.max(range.start);
            let b = span.end.min(range.end);
            for (rr, format) in runs.iter().skip(runs.partition_point(|(r, _)| r.end <= a)).take_while(|(r, _)| r.start < b) {
                let start = rr.start.max(a);
                let end = rr.end.min(b);
                let raw = story.text.get(start..end).ok_or(GeneratedError("invalid RTF text span"))?;
                let mut copied = 0usize;
                for (offset, c) in raw.char_indices() {
                    let special = internal_marker(c)
                        || matches!(c, PAGE_NUMBER | NEXT_PAGE_NUMBER | PREV_PAGE_NUMBER)
                        || pagenor_doc::vars::var_index(c).is_some();
                    if !special {
                        continue;
                    }
                    out.append(&raw[copied..offset], format)?;
                    copied = offset + c.len_utf8();
                    let shown = match c {
                        pagenor_doc::XREF_MARK => context.reference(story, start + offset)?,
                        TABLE_ANCHOR => {
                            let id = pf.table.ok_or(GeneratedError("RTF table marker has no table"))?;
                            let mut table = Output::new(MAX_EXPORT_TEXT);
                            table_to(context, story, id, false, 1, &mut table)?;
                            table.finish()?
                        }
                        PAGE_NUMBER | NEXT_PAGE_NUMBER | PREV_PAGE_NUMBER => "#".into(),
                        c if pagenor_doc::vars::var_index(c).is_some() => context.variable(c)?.unwrap_or_default(),
                        _ => String::new(),
                    };
                    out.append(&generated_inline(&shown), format)?;
                }
                out.append(&raw[copied..], format)?;
            }
        }
    }
    Ok(out.finish())
}
pub fn rtf_with<'a>(doc: &'a Document, story: &'a Story, pages: Option<&'a HashMap<u64, String>>) -> Result<String> {
    let context = Context::new(doc, pages)?;
    let projected = project(doc, &context, story)?;
    let mut out = Output::new(MAX_EXPORT_TEXT);
    super::export::rtf_to(doc, &projected, &mut out, true);
    out.finish()
}

#[cfg(test)]
mod regressions {
    use super::*;
    use pagenor_doc::{CrossRef, SpreadRef, StoryId, Table, geom::Rect};
    #[test]
    fn checked_text_and_rtf_keep_generated_labels_references_fonts_and_private_glyphs() {
        let mut doc = Document::new(&Default::default());
        let layer = doc.default_layer();
        let (_, sid) = doc
            .add_text_frame(SpreadRef::Doc(0), Rect::new(0., 0., 300., 500.), layer, "One\nNarrative\nTwo\nBullet 😀\u{E055}", ParaFormat::default())
            .unwrap();
        let st = doc.story_mut(sid).unwrap();
        for i in [0, 2] {
            st.paras[i].para.list_type = Some(ListType::Numbers);
        }
        st.paras[3].para.list_type = Some(ListType::Bullets);
        st.paras[3].para.bullet_char = Some("§".into());
        st.paras[3].para.bullet_font = Some("Pagenor Marker Original".into());
        st.paras[3].para.bullet_font_style = Some("Bold".into());
        let at = st.text.find("Two").unwrap();
        st.format_chars(at..at + 3, |f| f.over.font_style = Some("Bold".into()));
        let target = doc.paragraph_anchor(sid, 0).unwrap();
        let st = doc.story_mut(sid).unwrap();
        st.insert(st.len(), "\nSee ");
        st.paras.last_mut().unwrap().para.list_type = Some(ListType::None);
        let pos = st.len();
        st.insert_xref(pos, CrossRef { target, format: "Full Paragraph & Page Number".into() });
        let pages = HashMap::from([(target, "33".into())]);
        let source = doc.clone();
        let st = doc.story(sid).unwrap();
        let text = plain_text_with(&doc, st, Some(&pages)).unwrap();
        assert!(text.starts_with("1.\tOne\r\nNarrative\r\n2.\tTwo"), "{text}");
        assert!(text.contains("§\tBullet 😀\u{E055}"));
        assert!(text.contains("See “1. One” on page 33"));
        assert!(!text.contains(pagenor_doc::XREF_MARK));
        let rtf = rtf_with(&doc, st, Some(&pages)).unwrap();
        assert!(rtf.contains("Pagenor Marker Original"));
        assert!(rtf.contains("\\u-10179?\\u-8704?"));
        let back = crate::rtf::import(rtf.as_bytes()).unwrap().story;
        assert_eq!(back.text.trim_end_matches('\n'), text.replace("\r\n", "\n"));
        // The existing RTF importer skips font tables. Verify the exported marker's
        // font-table reference directly, while using the importer for text/bold/UTF-16.
        let family = rtf.find(" Pagenor Marker Original;").unwrap();
        let font_start = rtf[..family].rfind("{\\f").unwrap() + 3;
        let font_end = rtf[font_start..family].find('\\').unwrap() + font_start;
        let font = &rtf[font_start..font_end];
        let marker = rtf.find("\\u167?").unwrap();
        let group = rtf[..marker].rfind("{\\plain").unwrap();
        assert!(rtf[group..marker].contains(&format!("\\f{font}\\fs")), "marker uses its original font: {rtf}");
        let at = back.text.find("Two").unwrap();
        assert_eq!(back.format_after(at + 1).over.font_style.as_deref(), Some("Bold"));
        assert_eq!(doc, source);
    }
    #[test]
    fn generated_table_tsv_skips_merged_followers_and_flattens_nested_cells() {
        let doc = Document::new(&Default::default());
        let mut st = Story::new(StoryId(1));
        let mut table = Table::new(7, 2, 2, 0, 0, 200.);
        table.cells[0].col_span = 2;
        table.cells[0].text.insert(0, "Owner");
        table.cells[1].text.insert(0, "FOLLOWER");
        table.cells[2].text.insert(0, "Cell");
        table.cells[2].text.paras[0].para.list_type = Some(ListType::Numbers);
        let mut nested = Table::new(8, 1, 2, 0, 0, 100.);
        nested.cells[0].text.insert(0, "A");
        nested.cells[1].text.insert(0, "B");
        table.cells[3].text.insert_table(0, nested);
        st.insert_table(0, table);
        let text = plain_text_with(&doc, &st, None).unwrap();
        assert!(text.contains("Owner\t\r\n1. Cell\tA B"), "{text}");
        assert!(!text.contains("FOLLOWER"));
        let mut invalid = st.clone();
        let table = std::sync::Arc::make_mut(invalid.tables.get_mut(&7).unwrap());
        table.cells.pop();
        assert!(plain_text_with(&doc, &invalid, None).is_err());
        assert!(rtf_with(&doc, &invalid, None).is_err());
    }
}
