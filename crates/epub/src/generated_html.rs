//! Generated text for HTML/EPUB, sharing the checked document context through cells.
use super::*;
use pagenor_doc::generated::{Context, GeneratedError, MAX_EXPORT_TEXT, Output, internal_marker};
use pagenor_doc::{ListType, Story};
use std::fmt::Write as _;
type Result<T> = std::result::Result<T, GeneratedError>;
fn escaped(out: &mut Output, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\u{2028}' => out.push_str("<br/>"),
            '\u{AD}' => out.push_str("&#173;"),
            c if valid_xml_char(c) => out.push(c),
            _ => {}
        }
    }
}
fn snippet(out: &mut String, text: &str) {
    let left = 80usize.saturating_sub(out.chars().count());
    out.extend(text.chars().take(left));
}
pub(super) fn story<'a>(doc: &'a Document, context: &Context<'a>, sid: StoryId, main_language: Option<&str>) -> Result<(String, Option<String>)> {
    let Some(st) = doc.story(sid) else { return Ok((String::new(), None)) };
    let mut out = Output::new(MAX_EXPORT_TEXT);
    let mut title = String::new();
    let writer = Writer { doc, context, pc: para_classes(&doc.styles), cc: char_classes(&doc.styles), main_language };
    writer.story(st, 0, &mut out, Some(&mut title))?;
    Ok((out.finish()?, (!title.trim().is_empty()).then(|| title.trim().to_owned())))
}
struct Writer<'a, 'b, 'c> {
    doc: &'a Document,
    context: &'b Context<'a>,
    pc: BTreeMap<&'a str, String>,
    cc: BTreeMap<&'a str, String>,
    main_language: Option<&'c str>,
}
impl<'a> Writer<'a, '_, '_> {
    fn story(&self, st: &'a Story, depth: usize, out: &mut Output, mut title: Option<&mut String>) -> Result<()> {
        if depth > 16 {
            return Err(GeneratedError("HTML table nesting exceeds export limits"));
        }
        let visible = self.context.visible(st)?;
        let runs: Vec<_> = st.runs().collect();
        let mut list: Option<ListType> = None;
        for (pi, r) in st.para_ranges().iter().enumerate() {
            out.check()?;
            if self.context.deleted_paragraph(st, pi)? {
                continue;
            }
            let pf = st.paras.get(pi).ok_or(GeneratedError("missing HTML paragraph metadata"))?;
            if let Some(id) = pf.table {
                if let Some(kind) = list.take() {
                    out.push_str(if kind == ListType::Numbers { "</ol>\n" } else { "</ul>\n" });
                }
                self.table(st, id, depth + 1, out)?;
                continue;
            }
            let (para, base) = self.doc.styles.resolve_para(pf);
            let label = self.context.label(st, pi)?;
            let (mapped, class) = export_mapping(&self.doc.styles, &pf.style, false, &self.pc);
            let explicit = self.doc.styles.export_tag(&pf.style, false).is_some_and(|e| !e.tag.is_empty());
            let kind = label.as_ref().filter(|_| !explicit).map(|_| para.list_type).filter(|kind| *kind != ListType::None);
            if list != kind {
                if let Some(old) = list.take() {
                    out.push_str(if old == ListType::Numbers { "</ol>\n" } else { "</ul>\n" });
                }
                if let Some(kind) = kind {
                    out.push_str(if kind == ListType::Numbers {
                        "<ol style=\"list-style:none;margin:0;padding:0\">\n"
                    } else {
                        "<ul style=\"list-style:none;margin:0;padding:0\">\n"
                    });
                }
                list = kind;
            }
            let tag = if kind.is_some() { "li" } else { mapped };
            let para_language = languages::text_tag(&base.language);
            let lang_attr = self.main_language.map(|parent| languages::attributes(&para_language, parent)).unwrap_or_default();
            let _ = write!(
                out,
                "<{tag} class=\"{}\"{}{lang_attr}>",
                xml_attr(&class),
                if para.direction == pagenor_doc::TextDirection::RightToLeft { " dir=\"rtl\"" } else { "" }
            );
            if let Some(label) = label {
                let style = if para.list_type == ListType::Bullets { &para.bullet_char_style } else { &para.number_char_style };
                let mut format = pagenor_doc::CharFormat { style: style.clone(), ..Default::default() };
                if para.list_type == ListType::Bullets {
                    if !para.bullet_font.is_empty() {
                        format.over.font_family = Some(para.bullet_font.clone());
                    }
                    if !para.bullet_font_style.is_empty() {
                        format.over.font_style = Some(para.bullet_font_style.clone());
                    }
                }
                let props = self.doc.styles.resolve_char(&base, &format);
                let mut css = String::from("white-space:pre-wrap; ");
                char_css(self.doc, &props, base.size.max(1.0), &mut css);
                let _ = write!(out, "<span class=\"pagenor-list-label\" style=\"{}\">", xml_attr(&css));
                escaped(out, &label);
                out.push_str("</span>");
                if pi == 0
                    && let Some(title) = title.as_deref_mut()
                {
                    snippet(title, &label);
                }
            }
            if r.is_empty() {
                out.push_str("&#160;");
            }
            for span in visible.iter().skip(visible.partition_point(|s| s.end <= r.start)).take_while(|s| s.start < r.end) {
                let a = span.start.max(r.start);
                let b = span.end.min(r.end);
                for (rr, f) in runs.iter().skip(runs.partition_point(|(r, _)| r.end <= a)).take_while(|(r, _)| r.start < b) {
                    let start = rr.start.max(a);
                    let end = rr.end.min(b);
                    let raw = st.text.get(start..end).ok_or(GeneratedError("invalid HTML text span"))?;
                    let (ctag, class) = if f.style != story::NO_CHAR_STYLE {
                        let (tag, class) = export_mapping(&self.doc.styles, &f.style, true, &self.cc);
                        (tag, format!(" class=\"{}\"", xml_attr(&class)))
                    } else {
                        ("span", String::new())
                    };
                    let css = override_css(self.doc, &f.over);
                    let style = if css.is_empty() { String::new() } else { format!(" style=\"{}\"", xml_attr(&css)) };
                    let lang = self
                        .main_language
                        .map(|_| languages::attributes(&languages::text_tag(&self.doc.styles.resolve_char(&base, f).language), &para_language))
                        .unwrap_or_default();
                    let wrapped = !class.is_empty() || !style.is_empty() || !lang.is_empty();
                    if wrapped {
                        let _ = write!(out, "<{ctag}{class}{style}{lang}>");
                    }
                    // Write ordinary stretches once; generated values are escaped as text too.
                    let mut copied = 0usize;
                    for (offset, c) in raw.char_indices() {
                        if !internal_marker(c)
                            && pagenor_doc::vars::var_index(c).is_none()
                            && !matches!(c, pagenor_doc::PAGE_NUMBER | pagenor_doc::NEXT_PAGE_NUMBER | pagenor_doc::PREV_PAGE_NUMBER)
                        {
                            continue;
                        }
                        let prefix = &raw[copied..offset];
                        escaped(out, prefix);
                        if pi == 0
                            && let Some(title) = title.as_deref_mut()
                        {
                            snippet(title, prefix);
                        }
                        copied = offset + c.len_utf8();
                        let shown = match c {
                            pagenor_doc::XREF_MARK => self.context.reference(st, start + offset)?,
                            pagenor_doc::PAGE_NUMBER | pagenor_doc::NEXT_PAGE_NUMBER | pagenor_doc::PREV_PAGE_NUMBER => "#".into(),
                            c if pagenor_doc::vars::var_index(c).is_some() => self.context.variable(c)?.unwrap_or_default(),
                            _ => String::new(),
                        };
                        escaped(out, &shown);
                        if pi == 0
                            && let Some(title) = title.as_deref_mut()
                        {
                            snippet(title, &shown);
                        }
                    }
                    escaped(out, &raw[copied..]);
                    if pi == 0
                        && let Some(title) = title.as_deref_mut()
                    {
                        snippet(title, &raw[copied..]);
                    }
                    if wrapped {
                        let _ = write!(out, "</{ctag}>");
                    }
                }
            }
            let _ = writeln!(out, "</{tag}>");
        }
        if let Some(old) = list {
            out.push_str(if old == ListType::Numbers { "</ol>\n" } else { "</ul>\n" });
        }
        out.check()
    }
    fn table(&self, st: &'a Story, id: u64, depth: usize, out: &mut Output) -> Result<()> {
        let table = st.tables.get(&id).ok_or(GeneratedError("missing HTML table"))?;
        let (rows, cols) = (table.nrows(), table.ncols());
        let count = rows.checked_mul(cols).filter(|n| *n > 0 && *n <= 4096).ok_or(GeneratedError("HTML table grid exceeds export limits"))?;
        if table.cells.len() != count || table.cells.iter().any(|c| c.row_span as usize > rows || c.col_span as usize > cols) {
            return Err(GeneratedError("invalid HTML table grid"));
        }
        let owners = table.owners();
        out.push_str("<table><tbody>\n");
        for row in 0..rows {
            out.check()?;
            out.push_str("<tr>");
            for col in 0..cols {
                let index = row * cols + col;
                if owners.get(index) != Some(&(row, col)) {
                    continue;
                }
                let cell = &table.cells[index];
                let rs = (cell.row_span.max(1) as usize).min(rows - row);
                let cs = (cell.col_span.max(1) as usize).min(cols - col);
                let tag = if row < table.header_rows() { "th" } else { "td" };
                let _ = write!(out, "<{tag} rowspan=\"{rs}\" colspan=\"{cs}\">");
                self.story(&cell.text, depth, out, None)?;
                let _ = write!(out, "</{tag}>");
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</tbody></table>\n");
        Ok(())
    }
}
