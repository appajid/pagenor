//! File › Place of text files (plain text, Word, RTF): into the text insertion point, the
//! selected frame, or a new frame on the page; with autoflow, pages and threaded frames are added
//! until the whole story fits (InDesign's Shift-click with a loaded text cursor).

use pagenor_doc::{CharacterStyle, Content, Document, ParaFormat, ParagraphStyle, SpreadRef, Story, StoryId, TextSel};
use pagenor_geom::Rect;
use serde_json::{Value, json};

use super::bad;
use crate::{Result, Session};

/// Add the imported styles the document doesn't have yet (existing styles win, as in InDesign's
/// default style-conflict option).
/// How imported styles that share a name with the document's are handled (Word Import Options).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Conflict {
    /// Use the document's definition.
    UseExisting,
    /// The imported definition replaces the document's.
    Redefine,
    /// Import under a new name (`Name_wrd_1`).
    AutoRename,
}

/// Map imported style names (`styleMap`) and resolve name clashes in the import before it lands.
fn map_styles(d: &Document, imp: &mut pagenor_textimport::Imported, map: &std::collections::HashMap<String, String>, conflict: Conflict) {
    let mut rename: std::collections::HashMap<String, String> = map.clone();
    if conflict == Conflict::AutoRename {
        let st = &d.styles;
        for s in imp.para_styles.iter().filter(|s| !map.contains_key(&s.name) && st.para(&s.name).is_some()) {
            if let Some(n) = (1..=st.paragraph.len() + 1).map(|i| format!("{}_wrd_{i}", s.name)).find(|n| st.para(n).is_none()) {
                rename.insert(s.name.clone(), n);
            }
        }
        for s in imp.char_styles.iter().filter(|s| !map.contains_key(&s.name) && st.char_style(&s.name).is_some()) {
            if let Some(n) = (1..=st.character.len() + 1).map(|i| format!("{}_wrd_{i}", s.name)).find(|n| st.char_style(n).is_none()) {
                rename.insert(s.name.clone(), n);
            }
        }
    }
    if rename.is_empty() {
        return;
    }
    // Mapped styles aren't imported; renamed ones come in under their new name.
    imp.para_styles.retain(|s| !map.contains_key(&s.name));
    imp.char_styles.retain(|s| !map.contains_key(&s.name));
    for s in imp.para_styles.iter_mut().chain(imp.char_styles.iter_mut()) {
        if let Some(n) = rename.get(&s.name) {
            s.name = n.clone();
        }
        if let Some(b) = s.based_on.as_ref().and_then(|b| rename.get(b)) {
            s.based_on = Some(b.clone());
        }
    }
    // Rename in place: Markdown's explicit/inherited emphasis flags follow source runs.
    // Normalizing here could merge differently sourced runs mapped to the same style.
    visit_imported_stories(&mut imp.story, 0, &mut |story| {
        for p in &mut story.paras {
            if let Some(m) = rename.get(&p.style) {
                p.style = m.clone();
            }
        }
        for run in &mut story.chars {
            if let Some(m) = rename.get(&run.format.style) {
                run.format.style = m.clone();
            }
        }
    });
}

fn add_styles(d: &mut Document, imp: &pagenor_textimport::Imported, conflict: Conflict) {
    let st = d.styles_mut();
    if conflict == Conflict::Redefine {
        for s in &imp.para_styles {
            if let Some(ps) = st.paragraph.iter_mut().find(|p| p.name == s.name) {
                (ps.para, ps.chars) = (s.para.clone(), s.chars.clone());
            }
        }
        for s in &imp.char_styles {
            if let Some(cs) = st.character.iter_mut().find(|c| c.name == s.name) {
                cs.chars = s.chars.clone();
            }
        }
    }
    for s in &imp.para_styles {
        if st.para(&s.name).is_none() {
            st.paragraph.push(ParagraphStyle {
                name: s.name.clone(),
                based_on: s.based_on.clone().or_else(|| Some(pagenor_doc::story::BASIC_PARAGRAPH.into())),
                next_style: None,
                para: s.para.clone(),
                chars: s.chars.clone(),
                shortcut: String::new(),
            });
        }
    }
    for s in &imp.char_styles {
        if !st.character.iter().any(|c| c.name == s.name) {
            st.character.push(CharacterStyle { name: s.name.clone(), based_on: s.based_on.clone(), chars: s.chars.clone(), shortcut: String::new() });
        }
    }
}

/// Combine additive Markdown italics with the paragraph style actually selected by placement.
/// Explicit strong runs and explicitly mapped character styles retain their own definitions.
fn resolve_markdown_emphasis(
    imp: &mut pagenor_textimport::Imported,
    emphasis: &[bool],
    styles: &pagenor_doc::Styles,
    first_paragraph: Option<&ParaFormat>,
) -> Result<()> {
    if emphasis.is_empty() {
        return Ok(());
    }
    if emphasis.len() != imp.story.chars.len() {
        return Err(bad("file.place", "Markdown emphasis runs changed during style mapping"));
    }
    if !emphasis.iter().any(|&inherit| inherit) {
        return Ok(());
    }
    // Resolve paragraph bases once and walk runs/boundaries once, rather than rescanning
    // the growing story for every emphasized run.
    let bases: Vec<_> = imp
        .story
        .para_ranges()
        .into_iter()
        .zip(&imp.story.paras)
        .enumerate()
        .map(|(index, (range, p))| {
            let p = if index == 0 { first_paragraph.unwrap_or(p) } else { p };
            (range, styles.resolve_para(p).1)
        })
        .collect();
    let mut paragraph = 0usize;
    let mut at = 0usize;
    for (run, inherit) in imp.story.chars.iter_mut().zip(emphasis) {
        while bases.get(paragraph).is_some_and(|(range, _)| at > range.end) {
            paragraph += 1;
        }
        if *inherit {
            let (_, base) = bases.get(paragraph).ok_or_else(|| bad("file.place", "Markdown emphasis paragraph boundary"))?;
            if matches!(base.font_style.as_str(), "Bold" | "Bold Italic") && styles.resolve_char(base, &run.format).font_style == "Italic" {
                run.format.over.font_style = Some("Bold Italic".into());
            }
        }
        at = at.checked_add(run.len).ok_or_else(|| bad("file.place", "Markdown emphasis character boundary"))?;
    }
    Ok(())
}

/// Visit root, note and cell stories without normalizing source runs during renaming.
fn visit_imported_stories(story: &mut Story, depth: usize, visit: &mut dyn FnMut(&mut Story)) {
    if depth > 32 {
        return;
    }
    visit(story);
    for note in story.notes.iter_mut().chain(&mut story.endnotes) {
        visit_imported_stories(&mut std::sync::Arc::make_mut(note).text, depth + 1, visit);
    }
    for table in story.tables.values_mut() {
        for cell in &mut std::sync::Arc::make_mut(table).cells {
            visit_imported_stories(&mut cell.text, depth + 1, visit);
        }
    }
}

/// "Remove styles and formatting": every paragraph [Basic Paragraph], no local formatting.
fn strip(story: &mut Story) {
    visit_imported_stories(story, 0, &mut |story| {
        let n = story.len();
        story.format_paras(0..n, |p| *p = ParaFormat { table: p.table, ..Default::default() });
        story.format_chars(0..n, |f| *f = Default::default());
    });
}

/// Is the story overset in its frames, and how much text do its full frames hold (bytes, frames)?
/// A frame a column, frame or page break ends early is left out: it says nothing about how much
/// a frame holds.
fn fit(d: &Document, sid: StoryId) -> (Option<usize>, usize, usize, usize) {
    let cs = pagenor_compose::compose_story(d, sid, &Default::default());
    let text = d.story(sid).map_or("", |s| s.text.as_str());
    let is_break = pagenor_doc::story::is_break_char;
    let (mut held, mut full) = (0, 0);
    for f in &cs.frames {
        let Some(shown) = text.get(f.range.clone()) else { continue };
        if !shown.is_empty() && !shown.chars().any(is_break) {
            held += shown.len();
            full += 1;
        }
    }
    let rows = cs.frames.iter().flat_map(|f| &f.tables).fold(0usize, |n, t| n.saturating_add(t.rows.len()));
    (cs.overset_at, held, full, rows)
}

/// Thread new frames on new pages (margin rectangles) until the story fits. Returns pages added.
pub(crate) fn autoflow(d: &mut Document, sid: StoryId, max_pages: usize) -> Result<usize> {
    flow(d, sid, max_pages, false)
}
pub(crate) fn autoflow_primary(d: &mut Document, sid: StoryId, max_pages: usize) -> Result<usize> {
    flow(d, sid, max_pages, true)
}

fn flow(d: &mut Document, sid: StoryId, max_pages: usize, primary: bool) -> Result<usize> {
    let mut added = 0;
    let mut made = Vec::new();
    let mut new_pages = Vec::new();
    let (mut reached, mut stalled) = (None, 0usize);
    loop {
        let (overset, held, full, rows) = fit(d, sid);
        let Some(at) = overset else { break };
        let last = d.story(sid).and_then(|st| st.frames.last()).copied().ok_or_else(|| bad("file.place", "the story has no frame"))?;
        let page = d.page_of_item(last).ok_or_else(|| bad("file.place", "master-page stories cannot autoflow"))?;
        let len = d.story(sid).map_or(0, |st| st.len());
        let forced = d
            .story(sid)
            .is_some_and(|st| st.paras.iter().any(|p| d.styles.resolve_para(p).0.start_paragraph != pagenor_doc::StartParagraph::Anywhere));
        // Explicit start options deliberately leave early frames mostly empty; never extrapolate
        // their low fill into thousands of new pages. Recompose after one page in this case.
        let want = if forced { 1 } else { held.checked_div(full).map_or(1, |n| len.saturating_sub(at).div_ceil(n.max(1))).clamp(1, 32) };
        let mut previous = last;
        let next = page.saturating_add(1);
        if !primary {
            let rects = d.page(page).map(|p| p.column_rects()).unwrap_or_default();
            let slot = d
                .item(last)
                .and_then(|it| rects.iter().position(|r| (it.bounds().x0 - r.x0).abs() < 0.01 && (it.bounds().width() - r.width()).abs() < 0.01));
            if let Some(slot) = slot
                && slot + 1 < rects.len()
            {
                let (si, _) = d.page_loc(page).ok_or_else(|| bad("file.place", "no page"))?;
                for rect in rects.iter().skip(slot + 1) {
                    previous = add_flow_frame(d, si, *rect, previous)?;
                    made.push(previous);
                }
                continue;
            }
            if next < d.page_count() {
                let end = next.saturating_add(want).min(d.page_count());
                for page in next..end {
                    let (si, _) = d.page_loc(page).ok_or_else(|| bad("file.place", "no following page"))?;
                    let rects = d.page(page).map(|p| p.column_rects()).unwrap_or_default();
                    for rect in rects {
                        previous = add_flow_frame(d, si, rect, previous)?;
                        made.push(previous);
                    }
                }
                continue;
            }
        }
        stalled = if flow_progress(&mut reached, (at, rows)) { 0 } else { stalled.saturating_add(1) };
        if stalled >= 3 {
            break;
        }
        if added >= max_pages {
            if can_progress(d, sid, primary, reached.unwrap_or((at, rows)))? {
                return Err(bad("file.place", format!("autoflow stopped after {max_pages} pages")));
            }
            break;
        }
        let want = (if stalled > 0 { 1 } else { want }).min(max_pages - added);
        let parent = d.page(page).and_then(|p| p.parent);
        d.insert_pages(Some(page), want, parent)?;
        new_pages.extend((next..next + want).filter_map(|abs| d.page(abs).map(|page| page.id)));
        for page in next..next + want {
            let (si, _) = d.page_loc(page).ok_or_else(|| bad("file.place", "page insert failed"))?;
            let rects = d.page(page).map(|p| if primary { vec![p.margin_rect()] } else { p.column_rects() }).unwrap_or_default();
            for rect in rects {
                previous = add_flow_frame(d, si, rect, previous)?;
                made.push(previous);
            }
        }
        added += want;
    }
    // The common typing path already composed the story in fit(). Nothing was
    // created, so there is no tail to clean up or reason to compose it again.
    if made.is_empty() && new_pages.is_empty() {
        return Ok(added);
    }
    // Estimates can reserve more frames than the story uses; leave no empty tail in the thread.
    let composed = pagenor_compose::compose_story(d, sid, &Default::default());
    for id in made.into_iter().rev() {
        if composed
            .frames
            .iter()
            .find(|f| f.frame == id)
            .is_some_and(|f| !f.range.is_empty() || !f.notes.is_empty() || !f.objects.is_empty() || f.tables.iter().any(|t| !t.rows.is_empty()))
        {
            break;
        }
        if d.item(id).is_some() {
            d.remove_item(id)?;
        }
    }
    // Only pages this operation created can be removed here. Existing blank pages are deliberate.
    for page in new_pages.into_iter().rev() {
        let abs = (0..d.page_count()).find(|abs| d.page(*abs).is_some_and(|p| p.id == page));
        let Some(abs) = abs else { continue };
        let occupied = d.spreads.iter().flat_map(|sp| &sp.items).any(|it| d.page_of_item(it.id) == Some(abs));
        if occupied {
            break;
        }
        if d.page_count() > 1 {
            d.delete_pages(&[abs])?;
            added = added.saturating_sub(1);
        }
    }
    Ok(added)
}
/// A bounded three-page probe distinguishes an exhausted page budget from text
/// that cannot fit on these pages at all. Probe edits never enter the live document.
fn can_progress(d: &Document, sid: StoryId, primary: bool, best: (usize, usize)) -> Result<bool> {
    let (at, _, _, _) = fit(d, sid);
    if at.is_none() {
        return Ok(true);
    }
    let mut probe = d.clone();
    let mut previous = probe.story(sid).and_then(|s| s.frames.last()).copied().ok_or_else(|| bad("file.place", "story has no frame"))?;
    let page = probe.page_of_item(previous).ok_or_else(|| bad("file.place", "no page"))?;
    let parent = probe.page(page).and_then(|p| p.parent);
    probe.insert_pages(Some(page), 3, parent)?;
    for abs in page + 1..=page + 3 {
        let (si, _) = probe.page_loc(abs).ok_or_else(|| bad("file.place", "probe page missing"))?;
        let rects = probe.page(abs).map(|p| if primary { vec![p.margin_rect()] } else { p.column_rects() }).unwrap_or_default();
        for rect in rects {
            previous = add_flow_frame(&mut probe, si, rect, previous)?;
        }
    }
    let (more, _, _, more_rows) = fit(&probe, sid);
    Ok(more.is_none_or(|next| next > best.0) || more_rows > best.1)
}
fn add_flow_frame(d: &mut Document, si: usize, rect: Rect, previous: pagenor_doc::ItemId) -> Result<pagenor_doc::ItemId> {
    let (id, _) = d.add_text_frame(SpreadRef::Doc(si), rect, d.default_layer(), "", ParaFormat::default())?;
    d.thread(previous, id)?;
    Ok(id)
}

pub(super) fn place_text(s: &mut Session, p: &Value, name: &str, bytes: &[u8]) -> Result<Value> {
    let mut imp = pagenor_textimport::import(name, bytes).map_err(|e| bad("file.place", e.to_string()))?;
    let remove = p.get("removeStyles").and_then(Value::as_bool).unwrap_or(false);
    if remove {
        strip(&mut imp.story);
        imp.para_styles.clear();
        imp.char_styles.clear();
    }
    let mut emphasis = if remove { Vec::new() } else { imp.prepare_markdown_emphasis(name, bytes) };
    let conflict = match p.get("styleConflicts").and_then(Value::as_str).unwrap_or("useExisting") {
        "useExisting" => Conflict::UseExisting,
        "redefine" => Conflict::Redefine,
        "autoRename" => Conflict::AutoRename,
        c => return Err(bad("file.place", format!("unknown styleConflicts `{c}` (useExisting, redefine, autoRename)"))),
    };
    let map: std::collections::HashMap<String, String> = p
        .get("styleMap")
        .and_then(Value::as_object)
        .map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
        .unwrap_or_default();
    for (inherit, run) in emphasis.iter_mut().zip(&imp.story.chars) {
        *inherit &= !map.contains_key(&run.format.style);
    }
    map_styles(&s.doc()?.doc, &mut imp, &map, conflict);
    let autoflow_on = p.get("autoflow").and_then(Value::as_bool).unwrap_or(false);
    let st = s.doc()?;
    let caret = st.selection.text.filter(|t| t.cell.is_none());
    let frame = super::id_param(p, "frame").or_else(|| {
        st.selection.items.iter().copied().find(|i| st.doc.item(*i).is_some_and(|it| matches!(it.content, Content::Unassigned | Content::Text(_))))
    });
    let page = p.get("page").and_then(Value::as_u64).map(|v| (v as usize).saturating_sub(1));
    let rect = super::rect_param(p, "rect");
    let warnings = imp.warnings.clone();
    s.edit(|d, sel| {
        add_styles(d, &imp, conflict);
        let sid = if let Some(t) = caret {
            // The first inserted paragraph inherits the surviving destination paragraph.
            let r = t.range();
            let (first, blank) = {
                let story = d.story_mut(t.story).ok_or(pagenor_doc::DocError::NoStory(t.story))?;
                let blank = r.is_empty() && story.para_ranges().get(story.para_at(r.start)).is_some_and(|x| x.is_empty());
                super::text::prepare_formatted_insert(story, r.start, &imp.story.text);
                super::text::delete_preserving_eof(story, r.clone(), imp.story.text.is_empty());
                (story.paras.get(story.para_at(r.start)).cloned().ok_or_else(|| bad("file.place", "text insertion paragraph"))?, blank)
            };
            resolve_markdown_emphasis(&mut imp, &emphasis, &d.styles, Some(&first))?;
            let story = d.story_mut(t.story).ok_or(pagenor_doc::DocError::NoStory(t.story))?;
            // An insertion point in an empty paragraph takes the first imported paragraph's style
            // (insert_story would keep the empty paragraph's own, losing the styleMap result).
            let p0 = story.para_at(r.start);
            let end = story.insert_story(r.start, &imp.story);
            if blank
                && !imp.story.text.is_empty()
                && let (Some(first), Some(p)) = (imp.story.paras.first(), story.paras.get_mut(p0))
                && *first != ParaFormat::default()
            {
                // Explicit imported paragraph styles do not erase genuine local defaults.
                *p = ParaFormat { chars: p.chars.clone(), eof_inherited_chars: p.eof_inherited_chars.clone(), table: p.table, ..first.clone() };
            }
            sel.text = Some(TextSel { anchor: end, focus: end, ..t });
            t.story
        } else {
            resolve_markdown_emphasis(&mut imp, &emphasis, &d.styles, None)?;
            let fid = match frame {
                Some(f) => f,
                None => {
                    let pg = page.unwrap_or(0).min(d.page_count().saturating_sub(1));
                    let (si, pi) = d.page_loc(pg).ok_or_else(|| bad("file.place", "no such page"))?;
                    let r: Rect = rect.unwrap_or_else(|| d.spreads[si].pages[pi].margin_rect());
                    let layer = d.default_layer();
                    d.add_text_frame(SpreadRef::Doc(si), r, layer, "", ParaFormat::default())?.0
                }
            };
            // Empty frames become text frames.
            let sid = match d.item(fid).map(|i| i.content.clone()) {
                Some(Content::Text(t)) => t.story,
                Some(_) => {
                    let sid = StoryId(d.alloc());
                    let mut ns = Story::new(sid);
                    ns.direction = d.new_story_direction();
                    ns.frames = vec![fid];
                    d.stories.insert(sid, std::sync::Arc::new(ns));
                    if let Some(it) = d.item_mut(fid) {
                        it.content = Content::Text(pagenor_doc::TextFrame { story: sid, options: Default::default() });
                    }
                    sid
                }
                None => return Err(bad("file.place", "no such frame")),
            };
            let story = d.story_mut(sid).ok_or(pagenor_doc::DocError::NoStory(sid))?;
            let n = story.len();
            story.delete(0..n);
            story.insert_story(0, &imp.story);
            if let Some(first) = imp.story.paras.first() {
                story.paras[0] = ParaFormat { table: story.paras[0].table, ..first.clone() };
            }
            *sel = pagenor_doc::Selection::items(vec![fid]);
            sid
        };
        let pages = if autoflow_on { autoflow(d, sid, 2000)? } else { 0 };
        let overset = fit(d, sid).0.is_some();
        Ok(json!({"story": sid.0, "pagesAdded": pages, "overset": overset, "warnings": warnings}))
    })
}

/// A high-water mark also stops alternating page-side/keep layouts that revisit
/// earlier offsets; a changed-but-smaller offset is not new forward progress.
fn flow_progress(best: &mut Option<(usize, usize)>, current: (usize, usize)) -> bool {
    let Some(old) = best.replace(current) else {
        return true;
    };
    *best = Some((old.0.max(current.0), old.1.max(current.1)));
    current.0 > old.0 || current.1 > old.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_text_file_with_autoflow() {
        let dir = std::env::temp_dir().join(format!("dc-place-text-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("long.txt");
        let para = "The quick brown fox jumps over the lazy dog, again and again, to fill the page. ".repeat(12);
        std::fs::write(&path, vec![para.as_str(); 60].join("\n")).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 1})).unwrap();
        let r = s.execute("file.place", &json!({"path": path.to_string_lossy(), "autoflow": true})).unwrap();
        assert!(r["pagesAdded"].as_u64().unwrap() >= 2, "{r}");
        assert_eq!(r["overset"], false);
        let d = &s.doc().unwrap().doc;
        let sid = StoryId(r["story"].as_u64().unwrap());
        assert_eq!(d.story(sid).unwrap().frames.len(), d.page_count());
        assert_eq!(d.story(sid).unwrap().paras.len(), 60);
        // Into the insertion point of another frame.
        let fr = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "Start  end"})).unwrap();
        let sid2 = fr["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story": sid2, "anchor": 6, "focus": 6})).unwrap();
        let small = dir.join("small.rtf");
        std::fs::write(&small, br"{\rtf1 {\b middle}}").unwrap();
        s.execute("file.place", &json!({"path": small.to_string_lossy()})).unwrap();
        let st = s.doc().unwrap().doc.story(StoryId(sid2)).unwrap().clone();
        assert_eq!(st.text, "Start middle end");
        assert_eq!(st.format_after(6).over.font_style.as_deref(), Some("Bold"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn autoflow_adds_only_the_pages_breaks_ask_for() {
        // Regression (#262): a frame a break ends early made autoflow take it for a frame that
        // holds a few characters, and add a page per few characters left (33 for this text).
        let dir = std::env::temp_dir().join(format!("pagenor-place-breaks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, rtf, pages) in [
            ("lead.rtf", r"{\rtf1 \page\par A Short Heading\par First short paragraph.\par Second short paragraph.\par}", 2),
            ("each.rtf", r"{\rtf1 One\par\page\par Two\par\page\par Three\par\page\par Four\par}", 4),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, rtf).unwrap();
            let mut s = Session::new();
            s.execute("file.new", &json!({"pages": 1})).unwrap();
            let r = s.execute("file.place", &json!({"path": path.to_string_lossy(), "autoflow": true})).unwrap();
            assert_eq!(r["overset"], false, "{name}: {r}");
            let d = &s.doc().unwrap().doc;
            assert_eq!(d.page_count(), pages, "{name}: {r}");
            assert_eq!(d.story(StoryId(r["story"].as_u64().unwrap())).unwrap().frames.len(), pages, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod place_pdf_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn place_pdf_renders_and_exports_as_vector() {
        let dir = std::env::temp_dir().join(format!("dc-place-pdf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("ad.pdf");
        // A PDF made by our own exporter: a black square on a page.
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 200, "height": 100})).unwrap();
        let id = s.execute("frame.create", &json!({"rect": [0, 0, 100, 100]})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.fill", &json!({"ids": [id], "swatch": "[Black]"})).unwrap();
        s.execute("file.exportPdf", &json!({"path": src.to_string_lossy()})).unwrap();
        // Place it in a new document.
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("file.place", &json!({"path": src.to_string_lossy(), "x": 100, "y": 100})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        let it = d.spreads[0].items.last().unwrap();
        let b = it.bounds();
        assert!((b.width() - 200.0).abs() < 1.0 && (b.height() - 100.0).abs() < 1.0, "sized by the PDF page: {b:?} {r}");
        let asset = d.assets.values().next().unwrap();
        assert_eq!(asset.mime, "application/pdf");
        // On screen: the square is black, the rest of the placed page white.
        let mut rr = pagenor_render::Renderer::new();
        let img = rr.render_page(&d, &s.cache, 0, 1.0, false, &Default::default()).unwrap();
        assert!(img.pixel(150, 150)[0] < 90, "{:?}", img.pixel(150, 150));
        assert!(img.pixel(250, 150)[0] > 200, "{:?}", img.pixel(250, 150));
        // Exported: still a valid PDF, larger than a page without the placed PDF would be.
        let out = dir.join("out.pdf");
        s.execute("file.exportPdf", &json!({"path": out.to_string_lossy()})).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        let pdf = hayro_syntax::Pdf::new(std::sync::Arc::new(bytes.clone())).expect("valid pdf");
        assert_eq!(pdf.pages().len(), 1);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Subtype /Form") || text.contains("/Subtype/Form"), "embedded as a form XObject");
        assert!(!text.contains("/Subtype /Image") && !text.contains("/Subtype/Image"), "not rasterized");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn place_svg_on_screen_and_as_vectors_in_pdf() {
        let dir = std::env::temp_dir().join(format!("dc-place-svg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("logo.svg");
        std::fs::write(
            &src,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80"><rect width="80" height="80" fill="#0000ff"/></svg>"##,
        )
        .unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("file.place", &json!({"path": src.to_string_lossy(), "x": 100, "y": 100})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        let b = d.spreads[0].items.last().unwrap().bounds();
        assert!((b.width() - 120.0).abs() < 1.0 && (b.height() - 60.0).abs() < 1.0, "160×80 px = 120×60 pt: {b:?}");
        assert_eq!(d.assets.values().next().unwrap().mime, "image/svg+xml");
        let mut rr = pagenor_render::Renderer::new();
        let img = rr.render_page(&d, &s.cache, 0, 1.0, false, &Default::default()).unwrap();
        let p = img.pixel(130, 130);
        assert!(p[2] > 200 && p[0] < 60, "blue square on screen: {p:?}");
        let out = dir.join("out.pdf");
        s.execute("file.exportPdf", &json!({"path": out.to_string_lossy()})).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        hayro_syntax::Pdf::new(std::sync::Arc::new(bytes.clone())).expect("valid pdf");
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("/Subtype /Image") && !text.contains("/Subtype/Image"), "not rasterized");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod reflow_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn smart_text_reflow_adds_and_removes_pages() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 1, "primaryTextFrame": true})).unwrap();
        let sid = s.doc().unwrap().doc.settings.primary_story.expect("primary story").0;
        assert_eq!(s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().frames.len(), 1);
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 0})).unwrap();
        let long = "Words keep coming and the page fills up quickly with them. ".repeat(250);
        s.execute("text.insert", &json!({"text": long})).unwrap();
        let pages = s.doc().unwrap().doc.page_count();
        assert!(pages >= 3, "pages added: {pages}");
        let d = s.doc().unwrap().doc.clone();
        assert_eq!(d.story(pagenor_doc::StoryId(sid)).unwrap().frames.len(), pages);
        // One undo takes the typing and its pages back.
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.page_count(), 1);
        s.execute("edit.redo", &json!({})).unwrap();
        // Delete the text: the empty pages at the end go.
        let n = s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().len();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": n})).unwrap();
        s.execute("text.delete", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.page_count(), 1);
        s.doc().unwrap().doc.check().unwrap();
        // Off: no pages added.
        s.execute("prefs.set", &json!({"smartTextReflow": false})).unwrap();
        s.execute("text.insert", &json!({"text": long})).unwrap();
        assert_eq!(s.doc().unwrap().doc.page_count(), 1);
    }

    const LINE: &str = "Words keep coming and the page fills up quickly with them. ";

    fn primary_doc() -> (Session, u64) {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 1, "primaryTextFrame": true})).unwrap();
        let sid = s.doc().unwrap().doc.settings.primary_story.expect("primary story").0;
        (s, sid)
    }

    fn type_text(s: &mut Session, sid: u64, text: &str) {
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 0})).unwrap();
        s.execute("text.insert", &json!({"text": text})).unwrap();
    }

    fn pages(s: &Session) -> usize {
        s.doc().unwrap().doc.page_count()
    }

    fn frames(s: &Session, sid: u64) -> Vec<pagenor_doc::ItemId> {
        s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().frames.clone()
    }

    fn overset(s: &Session, sid: u64) -> bool {
        pagenor_compose::compose_story(&s.doc().unwrap().doc, pagenor_doc::StoryId(sid), &Default::default()).overset_at.is_some()
    }

    #[test]
    fn shrinking_the_primary_frame_until_it_oversets_adds_pages() {
        let (mut s, sid) = primary_doc();
        type_text(&mut s, sid, &LINE.repeat(20));
        assert_eq!(pages(&s), 1, "the text fits on the first page");
        let frame = frames(&s, sid)[0].0;
        s.execute("transform.set", &json!({"height": 60, "ids": [frame]})).unwrap();
        assert!(pages(&s) > 1, "pages added: {}", pages(&s));
        assert!(!overset(&s, sid));
        s.doc().unwrap().doc.check().unwrap();
    }

    #[test]
    fn shrinking_the_primary_frame_by_drag_adds_pages_when_the_drag_ends() {
        let (mut s, sid) = primary_doc();
        type_text(&mut s, sid, &LINE.repeat(20));
        let frame = frames(&s, sid)[0].0;
        s.begin_interaction("Resize").unwrap();
        s.preview("transform.set", json!({"height": 300, "ids": [frame]})).unwrap();
        s.preview("transform.set", json!({"height": 60, "ids": [frame]})).unwrap();
        assert_eq!(pages(&s), 1, "nothing reflows during the drag");
        s.commit_interaction().unwrap();
        assert!(pages(&s) > 1, "pages added: {}", pages(&s));
        assert!(!overset(&s, sid));
        s.doc().unwrap().doc.check().unwrap();
        // The drag and its pages are one undo step.
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(pages(&s), 1);
        assert!(!overset(&s, sid));
    }

    #[test]
    fn making_an_overset_story_the_primary_one_adds_pages() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 1})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": LINE.repeat(30), "caret": false})).unwrap();
        let (frame, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
        assert!(overset(&s, sid));
        assert_eq!(pages(&s), 1);
        s.execute("object.primaryTextFrame", &json!({"ids": [frame]})).unwrap();
        assert!(pages(&s) > 1, "pages added: {}", pages(&s));
        assert!(!overset(&s, sid));
    }

    #[test]
    fn showing_a_hidden_condition_adds_the_pages_its_text_needs() {
        let (mut s, sid) = primary_doc();
        let text = LINE.repeat(250);
        type_text(&mut s, sid, &text);
        let n = pages(&s);
        assert!(n >= 3, "pages added: {n}");
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": text.len()})).unwrap();
        s.execute("condition.apply", &json!({"name": "Draft"})).unwrap();
        s.execute("condition.options", &json!({"name": "Draft", "visible": false})).unwrap();
        assert_eq!(pages(&s), 1, "hidden text needs no pages");
        // An edit elsewhere, so the layout cache holds the story as it is now.
        s.execute("frame.create", &json!({"rect": [10, 10, 50, 50]})).unwrap();
        assert_eq!(pages(&s), 1);
        s.execute("condition.options", &json!({"name": "Draft", "visible": true})).unwrap();
        assert!(pages(&s) >= n, "the pages are back: {}", pages(&s));
        assert!(!overset(&s, sid));
    }

    fn reflowed() -> (Session, u64, usize) {
        let (mut s, sid) = primary_doc();
        type_text(&mut s, sid, &LINE.repeat(250));
        let n = pages(&s);
        assert!(n >= 3, "pages added: {n}");
        assert_eq!(frames(&s, sid).len(), n);
        let layout = s.cache.get(&s.doc().unwrap().doc, pagenor_doc::StoryId(sid), None);
        assert!(layout.frames.iter().all(|f| !f.range.is_empty()), "autoflow must discard predicted empty trailing pages in the typing undo step");
        (s, sid, n)
    }

    #[test]
    fn a_deleted_page_of_the_primary_story_stays_deleted() {
        let (mut s, sid, n) = reflowed();
        let len = s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().len();
        s.execute("layout.pages.delete", &json!({"pages": [1]})).unwrap();
        assert_eq!(pages(&s), n - 1, "the page stays deleted");
        assert_eq!(frames(&s, sid).len(), n - 1);
        assert!(overset(&s, sid), "its text is overset");
        assert_eq!(s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().len(), len, "no text is lost");
        s.doc().unwrap().doc.check().unwrap();
        // One undo brings the page back; redo deletes it again.
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(pages(&s), n);
        assert!(!overset(&s, sid));
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(pages(&s), n - 1);
    }

    #[test]
    fn a_deleted_frame_of_the_primary_story_brings_no_new_page() {
        let (mut s, sid, n) = reflowed();
        let last = frames(&s, sid)[n - 1].0;
        s.execute("edit.clear", &json!({"ids": [last]})).unwrap();
        assert_eq!(pages(&s), n, "no page is added for the deleted frame");
        assert_eq!(frames(&s, sid).len(), n - 1);
        assert!(overset(&s, sid));
        s.doc().unwrap().doc.check().unwrap();
    }

    #[test]
    fn an_edit_elsewhere_does_not_bring_deleted_pages_back() {
        let (mut s, sid, n) = reflowed();
        s.execute("layout.pages.delete", &json!({"pages": [1]})).unwrap();
        let other = s.execute("frame.create", &json!({"rect": [10, 10, 50, 50]})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(pages(&s), n - 1, "drawing a frame adds no pages");
        s.execute("transform.move", &json!({"dx": 5, "dy": 5, "ids": [other]})).unwrap();
        assert_eq!(pages(&s), n - 1, "moving it adds no pages");
        s.begin_interaction("Move").unwrap();
        s.preview("transform.move", json!({"dx": 20, "dy": 20, "ids": [other]})).unwrap();
        s.commit_interaction().unwrap();
        assert_eq!(pages(&s), n - 1, "dragging it adds no pages");
        assert!(overset(&s, sid));
    }

    #[test]
    fn renaming_a_style_does_not_bring_deleted_pages_back() {
        let (mut s, sid, _) = reflowed();
        // The story uses the style and has a footnote: a rename rewrites the story and bumps the
        // revision of every text in it.
        s.execute("style.paragraph.create", &json!({"name": "Body"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 0})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "Body"})).unwrap();
        s.execute("footnote.insert", &json!({"text": "A note."})).unwrap();
        let n = pages(&s);
        s.execute("layout.pages.delete", &json!({"pages": [1]})).unwrap();
        assert_eq!(pages(&s), n - 1);
        s.execute("style.paragraph.edit", &json!({"name": "Body", "rename": "Body Text"})).unwrap();
        assert_eq!(pages(&s), n - 1, "renaming a style the story uses adds no pages");
        assert!(overset(&s, sid));
    }

    #[test]
    fn formatting_the_text_reflows_again_after_a_deletion() {
        let (mut s, sid, n) = reflowed();
        s.execute("layout.pages.delete", &json!({"pages": [1]})).unwrap();
        assert_eq!(pages(&s), n - 1);
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": LINE.len() * 250})).unwrap();
        s.execute("type.char", &json!({"attrs": {"size": 14}})).unwrap();
        assert!(pages(&s) > n, "pages added: {}", pages(&s));
        assert!(!overset(&s, sid));
    }

    #[test]
    fn typing_in_a_footnote_reflows_again_after_a_deletion() {
        let (mut s, sid, _) = reflowed();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 0})).unwrap();
        s.execute("footnote.insert", &json!({"text": "A note."})).unwrap();
        let n = pages(&s);
        s.execute("layout.pages.delete", &json!({"pages": [1]})).unwrap();
        assert_eq!(pages(&s), n - 1);
        // The caret is in the footnote: the story's own text stays as it is.
        s.execute("text.insert", &json!({"text": "x"})).unwrap();
        assert!(pages(&s) >= n, "pages added: {}", pages(&s));
        assert!(!overset(&s, sid));
    }

    #[test]
    fn undoing_another_change_does_not_bring_deleted_pages_back() {
        let (mut s, sid, n) = reflowed();
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": LINE.len() * 250})).unwrap();
        s.execute("condition.apply", &json!({"name": "Draft"})).unwrap();
        s.execute("layout.pages.delete", &json!({"pages": [1]})).unwrap();
        assert_eq!(pages(&s), n - 1);
        // Hiding the text and undoing that leaves the layout of the hidden text in the cache.
        s.execute("condition.options", &json!({"name": "Draft", "visible": false})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(pages(&s), n - 1);
        s.execute("frame.create", &json!({"rect": [10, 10, 50, 50]})).unwrap();
        assert_eq!(pages(&s), n - 1, "an edit elsewhere after the undo adds no pages");
        assert!(overset(&s, sid));
    }

    #[test]
    fn shrinking_the_primary_frame_adds_pages_after_an_undo_too() {
        let (mut s, sid, n) = reflowed();
        // The last half of the text is conditional and hidden: it fits on fewer pages.
        let len = LINE.len() * 250;
        s.execute("condition.new", &json!({"name": "Draft"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": len / 2, "focus": len})).unwrap();
        s.execute("condition.apply", &json!({"name": "Draft"})).unwrap();
        s.execute("condition.options", &json!({"name": "Draft", "visible": false})).unwrap();
        let hidden = pages(&s);
        assert!(hidden < n && !overset(&s, sid), "pages with the text hidden: {hidden}");
        // Showing it and undoing that leaves the layout of the shown text in the cache.
        s.execute("condition.options", &json!({"name": "Draft", "visible": true})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(pages(&s), hidden);
        let frame = frames(&s, sid)[0].0;
        s.execute("transform.set", &json!({"height": 60, "ids": [frame]})).unwrap();
        assert!(pages(&s) > hidden, "pages added: {}", pages(&s));
        assert!(!overset(&s, sid));
    }

    #[test]
    fn an_edit_elsewhere_adds_no_pages_when_the_layout_cache_is_cold() {
        let (mut s, sid, n) = reflowed();
        s.execute("layout.pages.delete", &json!({"pages": [1]})).unwrap();
        // As after reopening the document: nothing remembers that the story was overset.
        s.cache.clear();
        s.execute("frame.create", &json!({"rect": [10, 10, 50, 50]})).unwrap();
        assert_eq!(pages(&s), n - 1);
        assert!(overset(&s, sid));
    }

    #[test]
    fn editing_the_text_reflows_again_after_a_deletion() {
        let (mut s, sid, n) = reflowed();
        s.execute("layout.pages.delete", &json!({"pages": [1]})).unwrap();
        assert_eq!(pages(&s), n - 1);
        type_text(&mut s, sid, "More. ");
        assert!(pages(&s) >= n, "pages added: {}", pages(&s));
        assert!(!overset(&s, sid));
        s.doc().unwrap().doc.check().unwrap();
    }
}

#[cfg(test)]
mod pdf_page_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn place_a_chosen_pdf_page() {
        let dir = std::env::temp_dir().join(format!("dc-pdf-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("two.pdf");
        // Page 1 white, page 2 a different size with a black square.
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 2, "facingPages": false, "width": 200, "height": 100})).unwrap();
        s.execute("layout.pageSize", &json!({"pages": [2], "width": 300, "height": 150})).unwrap();
        let id = s.execute("frame.create", &json!({"spread": 1, "rect": [0, 0, 300, 150]})).unwrap()["id"].as_u64().unwrap();
        s.execute("object.fill", &json!({"ids": [id], "swatch": "[Black]"})).unwrap();
        s.execute("file.exportPdf", &json!({"path": src.to_string_lossy()})).unwrap();
        s.execute("file.new", &json!({})).unwrap();
        assert!(s.execute("file.place", &json!({"path": src.to_string_lossy(), "pdfPage": 3})).is_err());
        s.execute("file.place", &json!({"path": src.to_string_lossy(), "pdfPage": 2, "x": 100, "y": 100})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        let it = d.spreads[0].items.last().unwrap();
        let b = it.bounds();
        assert!((b.width() - 300.0).abs() < 1.0 && (b.height() - 150.0).abs() < 1.0, "page 2's size: {b:?}");
        assert_eq!(d.assets.values().next().unwrap().page, 1);
        let mut rr = pagenor_render::Renderer::new();
        rr.threads = 0;
        let img = rr.render_page(&d, &s.cache, 0, 1.0, false, &Default::default()).unwrap();
        assert!(img.pixel(250, 170)[0] < 60, "page 2 (black) shows: {:?}", img.pixel(250, 170));
        let pdf = pagenor_pdf::export_pdf(&d, &s.cache, &Default::default()).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("/Subtype /Form") || String::from_utf8_lossy(&pdf).contains("/Subtype/Form"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_place_maps_styles_and_roundtrips_with_undo() {
        let b64 = crate::cmd::base64_encode(b"# Head\n\n**Strong** and plain\n\n- Item");
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Headline", "chars": {"size": 30}})).unwrap();
        s.execute("style.character.create", &json!({"name": "Emphatic", "chars": {"size": 17}})).unwrap();
        let before = s.doc().unwrap().doc.clone();
        let info = s.execute("place.styles", &json!({"base64": b64, "name": "a.markdown"})).unwrap();
        assert!(info["paragraph"].as_array().unwrap().contains(&json!("Heading 1")));
        assert!(info["character"].as_array().unwrap().contains(&json!("Strong")));
        let result = s
            .execute("file.place", &json!({"base64": b64, "name": "a.markdown", "styleMap": {"Heading 1": "Headline", "Strong": "Emphatic"}}))
            .unwrap();
        let placed = s.doc().unwrap().doc.clone();
        let story = placed.story(pagenor_doc::StoryId(result["story"].as_u64().unwrap())).unwrap();
        assert_eq!(story.text, "Head\nStrong and plain\nItem");
        assert_eq!(story.paras[0].style, "Headline");
        assert_eq!(placed.styles.resolve_char(&placed.styles.resolve_para(&story.paras[1]).1, story.format_after(5)).size, 17.0);
        assert!(placed.styles.para("Heading 1").is_none());
        assert!(placed.styles.char_style("Strong").is_none());
        story.check().unwrap();
        let bytes = pagenor_format::save(&placed).unwrap();
        assert_eq!(crate::cmd::from_bytes(&bytes).unwrap(), *placed);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(*s.doc().unwrap().doc, *before);
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(*s.doc().unwrap().doc, *placed);
    }

    fn word_file() -> Vec<u8> {
        use std::io::Write;
        const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
        let styles = format!(
            r#"<w:styles {W}><w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
            <w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:rPr><w:sz w:val="56"/></w:rPr></w:style>
            <w:style w:type="paragraph" w:styleId="Body"><w:name w:val="Body"/><w:rPr><w:sz w:val="20"/></w:rPr></w:style></w:styles>"#
        );
        let doc = format!(
            r#"<w:document {W}><w:body><w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>Head</w:t></w:r></w:p>
            <w:p><w:pPr><w:pStyle w:val="Body"/></w:pPr><w:r><w:t>Text</w:t></w:r></w:p></w:body></w:document>"#
        );
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        for (n, c) in [("word/document.xml", doc), ("word/styles.xml", styles)] {
            w.start_file(n, o).unwrap();
            w.write_all(c.as_bytes()).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn word_import_options_map_and_rename_styles() {
        let b64 = crate::cmd::base64_encode(&word_file());
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Body", "chars": {"size": 9}})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Headline", "chars": {"size": 30}})).unwrap();
        let info = s.execute("place.styles", &json!({"base64": b64, "name": "a.docx"})).unwrap();
        assert_eq!(info["conflicts"], json!(["Body"]));
        // Title → the document's Headline; Body clashes → imported as Body_wrd_1.
        let r = s
            .execute("file.place", &json!({"base64": b64, "name": "a.docx", "styleMap": {"Title": "Headline"}, "styleConflicts": "autoRename"}))
            .unwrap();
        let d = &s.doc().unwrap().doc;
        let st = d.story(pagenor_doc::StoryId(r["story"].as_u64().unwrap())).unwrap();
        assert_eq!(st.paras.iter().map(|p| p.style.as_str()).collect::<Vec<_>>(), ["Headline", "Body_wrd_1"]);
        assert!(d.styles.para("Title").is_none(), "mapped styles aren't imported");
        assert_eq!(d.styles.para("Body").unwrap().chars.size, Some(9.0), "the document's Body is untouched");
        // Redefine: the imported definition replaces the document's.
        s.execute("file.place", &json!({"base64": b64, "name": "a.docx", "styleConflicts": "redefine", "rect": [72, 400, 300, 500]})).unwrap();
        assert_eq!(s.doc().unwrap().doc.styles.para("Body").unwrap().chars.size, Some(10.0));
    }
    #[test]
    fn word_first_paragraph_into_empty_caret_keeps_mapped_style() {
        // Regression (#1208): placing into a new text frame (which leaves its caret selected) left the first paragraph unstyled.
        let b64 = crate::cmd::base64_encode(&word_file());
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Headline"})).unwrap();
        let fr = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text"})).unwrap();
        let sid = fr["story"].as_u64().unwrap();
        s.execute("file.place", &json!({"base64": b64, "name": "a.docx", "frame": fr["id"], "styleMap": {"Title": "Headline"}})).unwrap();
        let st = s.doc().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().clone();
        assert_eq!(st.paras.iter().map(|p| p.style.as_str()).collect::<Vec<_>>(), ["Headline", "Body"]);
    }
}

#[cfg(test)]
mod markdown_emphasis_tests {
    use super::*;

    const SOURCE: &str = "# plain *em* *`code`* **strong** ***both*** *~~struck~~* tail";

    fn assert_heading(s: &Session, result: &Value, style: &str, weight: &str, size: f64) {
        let d = &s.doc().unwrap().doc;
        let story = d.story(StoryId(result["story"].as_u64().unwrap())).unwrap();
        assert_eq!(story.text, "plain em code strong both struck tail");
        assert_eq!(story.paras[0].style, style);
        let (_, base) = d.styles.resolve_para(&story.paras[0]);
        assert_eq!(base.font_style, weight);
        let italic = if weight == "Bold" { "Bold Italic" } else { "Italic" };
        for (word, expected) in
            [("plain", weight), ("em", italic), ("code", italic), ("strong", "Bold"), ("both", "Bold Italic"), ("struck", italic), ("tail", weight)]
        {
            let format = story.format_after(story.text.find(word).unwrap());
            let actual = d.styles.resolve_char(&base, format);
            assert_eq!(actual.font_style, expected, "{style}: {word}");
            assert_eq!(actual.size, size, "{style}: {word}");
        }
        let em = story.format_after(story.text.find("em").unwrap());
        assert_eq!(em.style, "Emphasis", "italic markup must remain distinct from explicit strong");
        assert_eq!(em.over.font_style.as_deref(), (weight == "Bold").then_some("Bold Italic"));
        let strong = story.format_after(story.text.find("strong").unwrap());
        assert_eq!(strong.style, "Strong");
        assert!(strong.over.is_empty());
        let code = story.format_after(story.text.find("code").unwrap());
        assert_eq!(d.styles.resolve_char(&base, code).font_family, "JetBrains Mono");
        let struck = story.format_after(story.text.find("struck").unwrap());
        assert!(d.styles.resolve_char(&base, struck).strikethrough);
        story.check().unwrap();
    }

    #[test]
    fn mapped_regular_heading_keeps_emphasis_and_explicit_strong_through_roundtrip_and_undo() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        // Read the destination's inherited weight rather than its name or sparse attrs.
        s.execute("style.paragraph.create", &json!({"name": "Regular Base", "chars": {"font_style": "Regular"}})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Headline", "basedOn": "Regular Base", "chars": {"size": 30}})).unwrap();
        let before = s.doc().unwrap().doc.clone();
        let result = s
            .execute(
                "file.place",
                &json!({"name": "heading.md", "base64": crate::cmd::base64_encode(SOURCE.as_bytes()), "styleMap": {"Heading 1": "Headline"}}),
            )
            .unwrap();
        assert_heading(&s, &result, "Headline", "Regular", 30.0);
        let placed = s.doc().unwrap().doc.clone();
        assert!(placed.styles.para("Heading 1").is_none());
        let bytes = pagenor_format::save(&placed).unwrap();
        assert_eq!(crate::cmd::from_bytes(&bytes).unwrap(), *placed);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(*s.doc().unwrap().doc, *before);
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(*s.doc().unwrap().doc, *placed);
        assert_heading(&s, &result, "Headline", "Regular", 30.0);
    }

    #[test]
    fn existing_regular_heading_keeps_emphasis_and_explicit_strong() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Heading 1", "chars": {"font_style": "Regular", "size": 30}})).unwrap();
        let result = s.execute("file.place", &json!({"name": "heading.MARKDOWN", "base64": crate::cmd::base64_encode(SOURCE.as_bytes())})).unwrap();
        assert_heading(&s, &result, "Heading 1", "Regular", 30.0);
    }

    #[test]
    fn bold_destination_defaults_and_conflict_policies_keep_bold_italic_emphasis() {
        for conflict in ["useExisting", "redefine", "autoRename"] {
            let mut s = Session::new();
            s.execute("file.new", &json!({})).unwrap();
            s.execute(
                "style.paragraph.create",
                &json!({"name": "Heading 1", "chars": {"font_style": if conflict == "useExisting" { "Bold" } else { "Regular" }, "size": 30}}),
            )
            .unwrap();
            let result = s
                .execute(
                    "file.place",
                    &json!({"name": "heading.md", "base64": crate::cmd::base64_encode(SOURCE.as_bytes()), "styleConflicts": conflict}),
                )
                .unwrap();
            let name = if conflict == "autoRename" { "Heading 1_wrd_1" } else { "Heading 1" };
            assert_heading(&s, &result, name, "Bold", if conflict == "useExisting" { 30.0 } else { 24.0 });
        }
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Headline", "chars": {"font_style": "Bold", "size": 30}})).unwrap();
        let result = s
            .execute(
                "file.place",
                &json!({"name": "heading.md", "base64": crate::cmd::base64_encode(SOURCE.as_bytes()), "styleMap": {"Heading 1": "Headline"}}),
            )
            .unwrap();
        assert_heading(&s, &result, "Headline", "Bold", 30.0);
    }

    #[test]
    fn caret_insertion_uses_the_surviving_destination_paragraph_weight() {
        for weight in ["Regular", "Bold"] {
            let mut s = Session::new();
            s.execute("file.new", &json!({})).unwrap();
            s.execute("style.paragraph.create", &json!({"name": "Target", "chars": {"font_style": weight, "size": 30}})).unwrap();
            let frame = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "before  after"})).unwrap();
            let sid = frame["story"].as_u64().unwrap();
            s.execute("text.select", &json!({"story": sid, "anchor": 7, "focus": 7})).unwrap();
            s.execute("style.paragraph.apply", &json!({"name": "Target"})).unwrap();
            s.execute("file.place", &json!({"name": "heading.md", "base64": crate::cmd::base64_encode(b"# *em* **strong**")})).unwrap();
            let d = &s.doc().unwrap().doc;
            let story = d.story(StoryId(sid)).unwrap();
            assert_eq!(story.text, "before em strong after");
            assert_eq!(story.paras[0].style, "Target");
            let (_, base) = d.styles.resolve_para(&story.paras[0]);
            let em = d.styles.resolve_char(&base, story.format_after(7));
            assert_eq!(em.font_style, if weight == "Bold" { "Bold Italic" } else { "Italic" });
            assert_eq!(em.size, 30.0);
            let strong = d.styles.resolve_char(&base, story.format_after(10));
            assert_eq!(strong.font_style, "Bold");
            assert_eq!(strong.size, 30.0);
            story.check().unwrap();
        }
    }

    #[test]
    fn bold_mapped_body_style_adds_its_actual_weight_to_emphasis() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Bold Body", "chars": {"font_style": "Bold"}})).unwrap();
        let result = s
            .execute(
                "file.place",
                &json!({"name": "body.md", "base64": crate::cmd::base64_encode(b"*em* **strong**"), "styleMap": {"Body Text": "Bold Body"}}),
            )
            .unwrap();
        let d = &s.doc().unwrap().doc;
        let story = d.story(StoryId(result["story"].as_u64().unwrap())).unwrap();
        let (_, base) = d.styles.resolve_para(&story.paras[0]);
        assert_eq!(story.paras[0].style, "Bold Body");
        assert_eq!(d.styles.resolve_char(&base, story.format_after(0)).font_style, "Bold Italic");
        assert_eq!(d.styles.resolve_char(&base, story.format_after(3)).font_style, "Bold");
    }

    #[test]
    fn rtf_sniffed_from_markdown_filename_retains_its_local_font_style() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let result = s.execute("file.place", &json!({"name": "sniffed.md", "base64": crate::cmd::base64_encode(br"{\rtf1 {\b\i em}}")})).unwrap();
        let d = &s.doc().unwrap().doc;
        let story = d.story(StoryId(result["story"].as_u64().unwrap())).unwrap();
        assert_eq!(story.text, "em");
        assert_eq!(story.format_after(0).over.font_style.as_deref(), Some("Bold Italic"));
    }

    #[test]
    fn explicit_character_mapping_and_remove_styles_override_inherited_weight() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.character.create", &json!({"name": "Custom Emphasis", "chars": {"font_style": "Regular", "size": 18}})).unwrap();
        let result = s
            .execute(
                "file.place",
                &json!({"name": "heading.md", "base64": crate::cmd::base64_encode(b"# *em* **strong**"), "styleMap": {"Emphasis": "Custom Emphasis"}}),
            )
            .unwrap();
        let d = &s.doc().unwrap().doc;
        let story = d.story(StoryId(result["story"].as_u64().unwrap())).unwrap();
        let (_, base) = d.styles.resolve_para(&story.paras[0]);
        assert_eq!(base.font_style, "Bold");
        let em = story.format_after(0);
        assert_eq!(em.style, "Custom Emphasis");
        assert!(em.over.is_empty());
        let chars = d.styles.resolve_char(&base, em);
        assert_eq!(chars.font_style, "Regular");
        assert_eq!(chars.size, 18.0);
        assert_eq!(d.styles.resolve_char(&base, story.format_after(3)).font_style, "Bold");
        let result = s
            .execute("file.place", &json!({"name": "heading.md", "base64": crate::cmd::base64_encode(SOURCE.as_bytes()), "removeStyles": true}))
            .unwrap();
        let story = s.doc().unwrap().doc.story(StoryId(result["story"].as_u64().unwrap())).unwrap();
        assert_eq!(story.paras[0].style, pagenor_doc::BASIC_PARAGRAPH);
        assert!(story.chars.iter().all(|run| run.format.style == pagenor_doc::NO_CHAR_STYLE && run.format.over.is_empty()));
    }
}

#[cfg(test)]
mod r8_unmatched_table_session_tests {
    use pagenor_doc::{CharFormat, StoryId};
    use serde_json::json;

    use crate::Session;

    #[test]
    fn r8_unmatched_header_public_session_full_doc_undo_redo_and_native_zip() {
        let source = "**A**|`B\n---|---\n*C*|*D*";
        for map_body in [false, true] {
            let mut s = Session::new();
            s.execute("file.new", &json!({})).unwrap();
            s.execute("style.paragraph.create", &json!({"name": "Existing Body", "chars": {"size": 18, "font_style": "Bold"}})).unwrap();
            let before = s.doc().unwrap().doc.clone();
            let mut params = json!({"name": "unmatched-header.md", "base64": "KipBKip8YEIKLS0tfC0tLQoqQyp8KkQq"});
            if map_body {
                params["styleMap"] = json!({"Body Text": "Existing Body"});
            }
            let r = s.execute("file.place", &params).unwrap();
            let sid = StoryId(r["story"].as_u64().unwrap());
            let placed = s.doc().unwrap().doc.clone();
            let story = placed.story(sid).unwrap();
            assert_eq!(story.text, source);
            assert_eq!(story.paras.len(), 3);
            let style = if map_body { "Existing Body" } else { "Body Text" };
            assert!(story.paras.iter().all(|p| p.style == style && p.table.is_none()));
            for (at, _) in source.char_indices() {
                assert_eq!(story.format_after(at), &CharFormat::default());
            }
            assert_eq!(placed.styles.character, before.styles.character);
            assert_eq!(r["warnings"], json!(["Markdown quotes, tables, HTML, references and thematic breaks were kept as source text."]));
            placed.check().unwrap();

            s.execute("edit.undo", &json!({})).unwrap();
            assert_eq!(*s.doc().unwrap().doc, *before, "undo must restore the entire pre-placement document");
            s.execute("edit.redo", &json!({})).unwrap();
            assert_eq!(*s.doc().unwrap().doc, *placed, "redo must restore the entire literal import");

            let serialized = s.execute("file.serialize", &json!({})).unwrap();
            let bytes = crate::cmd::file::base64_decode(serialized["base64"].as_str().unwrap());
            assert!(bytes.starts_with(b"PK"), "exercise native ZIP bytes rather than a legacy JSON document");
            let mut reopened = Session::new();
            reopened.execute("file.openBytes", &json!({"base64": serialized["base64"]})).unwrap();
            assert_eq!(*reopened.doc().unwrap().doc, *placed, "public native reopen must retain the complete document");
            assert_eq!(reopened.doc().unwrap().doc.story(sid).unwrap().text, source);
            reopened.doc().unwrap().doc.check().unwrap();
        }
    }
}

#[cfg(test)]
#[path = "place_text_review9_tests.rs"]
mod place_text_review9_tests;

#[cfg(test)]
mod note_style_tests;

#[cfg(test)]
mod no_progress_regressions {
    use super::*;
    #[test]
    fn impossible_text_stays_overset_and_existing_blank_pages_survive() {
        for primary in [false, true] {
            let mut session = Session::new();
            session.execute("file.new", &json!({"pages":3,"facingPages":false})).unwrap();
            let f = session.execute("frame.create", &json!({"rect":[72,72,300,400],"content":"text","text":"X"})).unwrap();
            let sid = StoryId(f["story"].as_u64().unwrap());
            session
                .edit(|d, _| {
                    d.story_mut(sid).unwrap().format_chars(0..1, |f| f.over.size = Some(1000.0));
                    let added = flow(d, sid, 4, primary)?;
                    assert_eq!(added, 0);
                    assert_eq!(d.page_count(), 3);
                    assert_eq!(d.story(sid).unwrap().text, "X");
                    assert_eq!(d.story(sid).unwrap().frames.len(), 1);
                    assert!(fit(d, sid).0.is_some());
                    d.check().unwrap();
                    Ok(())
                })
                .unwrap();
        }
    }
    #[test]
    fn continuing_table_rows_count_as_progress_even_at_the_same_anchor() {
        let mut session = Session::new();
        session.execute("file.new", &json!({"facingPages":false})).unwrap();
        let f = session.execute("frame.create", &json!({"rect":[72,72,300,160],"content":"text"})).unwrap();
        let sid = StoryId(f["story"].as_u64().unwrap());
        session.execute("text.select", &json!({"story":sid.0,"anchor":0,"focus":0})).unwrap();
        session.execute("table.insert", &json!({"rows":80,"cols":2})).unwrap();
        session
            .edit(|d, _| {
                flow(d, sid, 6, false)?;
                assert!(fit(d, sid).0.is_none());
                d.check().unwrap();
                Ok(())
            })
            .unwrap();
    }
}

#[cfg(test)]
mod progress_highwater_regressions {
    use super::*;
    #[test]
    fn alternating_offsets_do_not_reset_stalling_but_real_table_rows_do() {
        let mut best = None;
        let mut stalled = 0usize;
        for current in [(100, 2), (99, 2), (100, 2), (99, 2)] {
            stalled = if flow_progress(&mut best, current) { 0 } else { stalled + 1 };
        }
        assert_eq!(stalled, 3);
        assert_eq!(best, Some((100, 2)));
        assert!(flow_progress(&mut best, (99, 3)));
        assert!(flow_progress(&mut best, (101, 3)));
    }
}
