//! Formatted text slices: copy a range of a story (with paragraph and character formats,
//! footnotes, endnotes, editorial notes, cross-references, index markers and tables) and insert
//! it into another story.

use std::sync::Arc;

use crate::endnotes::{ENDNOTE_REF, NOTE_MARK};
use crate::ids::StoryId;
use crate::index::INDEX_MARK;
use crate::notes::FOOTNOTE_REF;
use crate::story::{CharRun, Story, TABLE_ANCHOR};
use crate::xref::{ANCHOR_MARK, XREF_MARK};

impl Story {
    /// A frameless story holding `range` with its formatting and the objects anchored in it.
    pub fn extract(&self, range: std::ops::Range<usize>) -> Story {
        let a = crate::story::floor_char_boundary(&self.text, range.start.min(self.len()));
        let b = crate::story::floor_char_boundary(&self.text, range.end.min(self.len())).max(a);
        let mut out = Story::new(StoryId(0));
        out.direction = self.direction;
        out.text = self.text[a..b].to_string();
        let (p0, p1) = (self.para_at(a), self.para_at(b));
        out.paras = self.paras[p0..=p1].to_vec();
        out.chars = Vec::new();
        for (r, f) in self.runs() {
            let s = r.start.max(a);
            let e = r.end.min(b);
            if s < e {
                out.chars.push(CharRun { len: e - s, format: f.clone() });
            }
        }
        if out.chars.is_empty() {
            out.chars.push(CharRun { len: 0, format: self.char_format_at(a).clone() });
        }
        let count = |m: char, upto: usize| self.text[..upto].matches(m).count();
        let span = |m: char| count(m, a)..count(m, b);
        // Imported files may contain more markers than payloads. Preserve the available
        // payloads in order and create empty entries for missing ones in the copied slice.
        out.notes = marked(&self.notes, span(FOOTNOTE_REF));
        out.endnotes = marked(&self.endnotes, span(ENDNOTE_REF));
        out.editorial = marked(&self.editorial, span(NOTE_MARK));
        out.anchors = marked(&self.anchors, span(ANCHOR_MARK));
        out.xrefs = marked(&self.xrefs, span(XREF_MARK));
        out.index_refs = marked(&self.index_refs, span(INDEX_MARK));
        out.objects = marked(&self.objects, span(crate::anchored::OBJECT_MARK));
        out.fix_notes();
        out.fix_endnotes();
        out.fix_marks();
        for p in &out.paras {
            if let Some(id) = p.table
                && let Some(t) = self.tables.get(&id)
                && out.text.contains(TABLE_ANCHOR)
            {
                out.tables.insert(id, t.clone());
            }
        }
        out.fix_tables();
        out
    }

    /// Insert a slice made by [`Story::extract`] at `pos`, keeping its formatting: the first
    /// pasted paragraph merges into the paragraph at `pos` (it keeps that paragraph's format, as
    /// in InDesign), later paragraphs keep their own formats. Returns the end of the insertion.
    pub fn insert_story(&mut self, pos: usize, src: &Story) -> usize {
        let pos = crate::story::floor_char_boundary(&self.text, pos.min(self.len()));
        if src.text.is_empty() {
            return pos;
        }
        let p0 = self.para_at(pos);
        let own = self.paras.get(p0).and_then(|p| p.table).and_then(|id| {
            let r = self.para_ranges().get(p0)?.clone();
            Some((r.start + self.text.get(r)?.find(TABLE_ANCHOR)?, id))
        });
        // Text first (creates empty marker entries), then formats and marker payloads.
        let mut at = pos;
        for (r, f) in src.runs() {
            if r.is_empty() {
                continue;
            }
            self.insert_with_raw(at, &src.text[r.clone()], f.clone());
            at += r.len();
        }
        let end = at;
        let mut claims: Vec<(usize, u64)> = own.map(|(a, id)| (if a >= pos { a + (end - pos) } else { a }, id)).into_iter().collect();
        // Paragraph formats of the pasted paragraphs after the first.
        let consumed_eof = src.slice_has_eof_stage && src.text.ends_with('\n') && end < self.len();
        for (k, pf) in src.paras.iter().enumerate().skip(1) {
            if let Some(p) = self.paras.get_mut(p0 + k) {
                *p = crate::story::ParaFormat { table: None, ..pf.clone() };
                if consumed_eof && k + 1 == src.paras.len() {
                    p.chars = p.eof_inherited_chars.take().unwrap_or_default();
                }
            }
        }
        // Marker payloads in text order. Note and anchor ids belong to the destination.
        let first = |m: char| self.text[..pos].matches(m).count();
        let (nf, nx, ni, na) = (first(FOOTNOTE_REF), first(XREF_MARK), first(INDEX_MARK), first(ANCHOR_MARK));
        let no = first(crate::anchored::OBJECT_MARK);
        for (k, o) in src.objects.iter().enumerate() {
            if let Some(slot) = self.objects.get_mut(no + k) {
                *slot = o.clone();
            }
        }
        for (k, n) in src.notes.iter().enumerate() {
            if let Some(slot) = self.notes.get_mut(nf + k) {
                let id = slot.id;
                *slot = Arc::new(crate::notes::Footnote { id, text: n.text.clone() });
            }
        }
        if !src.endnotes.is_empty() {
            let ne = first(ENDNOTE_REF);
            for (k, n) in src.endnotes.iter().enumerate() {
                if let Some(slot) = self.endnotes.get_mut(ne + k) {
                    let id = slot.id;
                    *slot = Arc::new(crate::notes::Footnote { id, text: n.text.clone() });
                }
            }
        }
        if !src.editorial.is_empty() {
            let nn = first(NOTE_MARK);
            for (k, n) in src.editorial.iter().enumerate() {
                if let Some(slot) = self.editorial.get_mut(nn + k) {
                    let id = slot.id;
                    *slot = Arc::new(crate::endnotes::EditorialNote { id, ..(**n).clone() });
                }
            }
        }
        for (k, x) in src.xrefs.iter().enumerate() {
            if let Some(slot) = self.xrefs.get_mut(nx + k) {
                *slot = x.clone();
            }
        }
        for (k, r) in src.index_refs.iter().enumerate() {
            if let Some(slot) = self.index_refs.get_mut(ni + k) {
                *slot = r.clone();
            }
        }
        // Anchors are new destinations (fresh ids) with the copied names.
        for (k, a) in src.anchors.iter().enumerate() {
            if let Some(slot) = self.anchors.get_mut(na + k) {
                let id = slot.id;
                *slot = Arc::new(crate::xref::TextAnchor { id, name: a.name.clone() });
            }
        }
        // Attach pasted tables at their exact anchors, once, after all runs and formats.
        if !src.tables.is_empty() {
            let mut next = self.tables.keys().max().copied().unwrap_or(0).wrapping_add(1).max(1);
            for (pf, r) in src.paras.iter().zip(src.para_ranges()) {
                let Some(tid) = pf.table else { continue };
                let Some(t) = src.tables.get(&tid) else { continue };
                let Some(k) = src.text.get(r.clone()).and_then(|text| text.find(TABLE_ANCHOR)) else { continue };
                // A native file may contain u64::MAX: wrapping to the first free id is safe.
                while self.tables.contains_key(&next) {
                    next = next.wrapping_add(1).max(1);
                }
                let mut t = (**t).clone();
                t.id = next;
                next = next.wrapping_add(1).max(1);
                claims.push((pos + r.start + k, t.id));
                self.tables.insert(t.id, Arc::new(t));
            }
        }
        let splits = self.fix_tables_with(&claims);
        self.rev = self.rev.wrapping_add(1);
        end + splits.iter().filter(|&&s| s < end).count()
    }

    /// Give the text anchors of `src`, just moved to `pos` with [`Story::insert_story`], the ids they
    /// had there: the originals are gone, and cross-references still name them. An id in use by
    /// another anchor of this story is left alone.
    pub fn restore_anchor_ids(&mut self, pos: usize, src: &Story) {
        let first = self.text.get(..pos).map_or(0, |t| t.matches(ANCHOR_MARK).count());
        for (k, a) in src.anchors.iter().enumerate() {
            if self.anchors.iter().any(|x| x.id == a.id) {
                continue;
            }
            if let Some(slot) = self.anchors.get_mut(first + k) {
                Arc::make_mut(slot).id = a.id;
            }
        }
    }

    /// Append the whole of `other` as new paragraphs after this story's text (threading two
    /// stories merges them this way). Its formatting, notes, endnotes, editorial notes, markers,
    /// anchored objects and tables come along; footnotes, endnotes, editorial notes and tables get
    /// ids that are free in this story. An empty story simply takes `other`'s content. Frames stay.
    pub fn append_story(&mut self, mut other: Story) {
        if other.text.is_empty() {
            return;
        }
        if self.text.is_empty() {
            let (id, frames, rev, link) = (self.id, std::mem::take(&mut self.frames), self.rev, self.link.take());
            *self = Story { id, frames, rev: rev.saturating_add(1), link, ..other };
            return;
        }
        if !other.tables.is_empty() {
            let mut next = self.tables.keys().max().copied().unwrap_or(0).saturating_add(1);
            let mut ids = std::collections::HashMap::new();
            for (old, t) in std::mem::take(&mut other.tables) {
                let new = next;
                next = next.saturating_add(1);
                let mut t = Arc::unwrap_or_clone(t);
                t.id = new;
                ids.insert(old, new);
                self.tables.insert(new, Arc::new(t));
            }
            for p in &mut other.paras {
                p.table = p.table.and_then(|id| ids.get(&id).copied());
            }
        }
        let separator = self.typing_format(self.len());
        if self.text.ends_with('\n')
            && let Some(pf) = self.paras.last_mut()
            && (!pf.chars.is_empty() || pf.eof_inherited_chars.is_some())
        {
            pf.chars = pf.eof_inherited_chars.take().unwrap_or_default();
        }
        self.text.push('\n');
        self.text.push_str(&other.text);
        if let Some(last) = self.chars.last_mut().filter(|last| last.format == separator) {
            last.len += 1;
        } else {
            self.chars.push(CharRun { len: 1, format: separator });
        }
        self.chars.extend(other.chars.into_iter().filter(|r| r.len > 0));
        self.paras.extend(other.paras);
        for n in other.notes {
            let id = self.next_note_id();
            self.notes.push(Arc::new(crate::notes::Footnote { id, text: n.text.clone() }));
        }
        for n in other.endnotes {
            let id = self.endnotes.iter().map(|x| x.id).max().unwrap_or(0).saturating_add(1);
            self.endnotes.push(Arc::new(crate::notes::Footnote { id, text: n.text.clone() }));
        }
        for n in other.editorial {
            let id = self.editorial.iter().map(|x| x.id).max().unwrap_or(0).saturating_add(1);
            self.editorial.push(Arc::new(crate::endnotes::EditorialNote { id, ..(*n).clone() }));
        }
        self.anchors.extend(other.anchors);
        self.xrefs.extend(other.xrefs);
        self.index_refs.extend(other.index_refs);
        self.objects.extend(other.objects);
        self.rev = self.rev.wrapping_add(1);
    }
}

/// Payloads corresponding to marker indices, clipped to the entries actually present.
fn marked<T: Clone>(list: &[T], span: std::ops::Range<usize>) -> Vec<T> {
    list.get(span.start.min(list.len())..span.end.min(list.len())).map(<[T]>::to_vec).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pasting_a_table_next_to_another_gives_each_its_own_paragraph() {
        let mut s = Story::with_text(StoryId(1), "x", ParaFormat::default());
        let a = s.insert_table(1, crate::Table::new(5, 1, 1, 0, 0, 10.0));
        let n = TABLE_ANCHOR.len_utf8();
        let copy = s.extract(a..a + n);
        // After the anchor: the copy follows the original.
        let mut after = s.clone();
        let end = after.insert_story(a + n, &copy);
        after.check().unwrap();
        assert_eq!(after.text, format!("x\n{TABLE_ANCHOR}\n{TABLE_ANCHOR}\n"));
        assert_eq!((after.table_anchor(5), after.table_anchor(6)), (Some(a), Some(a + n + 1)));
        assert_eq!(end, a + 2 * n + 1);
        // Before the anchor: the copy comes first and the original keeps its table.
        let mut before = s.clone();
        let end = before.insert_story(a, &copy);
        before.check().unwrap();
        assert_eq!((before.table_anchor(6), before.table_anchor(5)), (Some(a), Some(a + n + 1)));
        assert_eq!(end, a + n);
        // Paragraphs pasted before the anchor keep the table too.
        let mut text = s.clone();
        text.insert_story(a, &Story::with_text(StoryId(2), "Hello\nWorld", ParaFormat::default()));
        text.check().unwrap();
        assert_eq!(text.table_anchor(5), Some(a + "Hello\nWorld".len()));
    }

    #[test]
    fn pasted_table_id_wraps_without_colliding() {
        let mut s = Story::with_text(StoryId(1), "x", ParaFormat::default());
        let a = s.insert_table(1, crate::Table::new(u64::MAX, 1, 1, 0, 0, 10.0));
        let copy = s.extract(a..a + TABLE_ANCHOR.len_utf8());
        s.insert_story(a, &copy);
        s.check().unwrap();
        assert!(s.table_anchor(u64::MAX).is_some());
        assert!(s.table_anchor(1).is_some());
    }

    #[test]
    fn extract_survives_more_markers_than_payloads() {
        let mut a = Story::with_text(StoryId(1), "a b c d e f", ParaFormat::default());
        for (pos, m) in [(1, FOOTNOTE_REF), (4, ENDNOTE_REF), (7, NOTE_MARK), (10, XREF_MARK)] {
            a.insert(pos, &format!("{m}{m}"));
        }
        // A hostile file: two markers of each kind, at most one payload.
        a.notes.truncate(1);
        a.endnotes.truncate(1);
        a.editorial.clear();
        a.xrefs.clear();
        for r in [0..a.len(), 2..a.len(), 0..3] {
            let slice = a.extract(r);
            slice.check().unwrap();
            let mut b = Story::with_text(StoryId(2), "z", ParaFormat::default());
            b.insert_story(1, &slice);
            b.check().unwrap();
        }
    }
    use crate::endnotes::NOTE_MARK;
    use crate::story::ParaFormat;

    #[test]
    fn copy_paste_keeps_formatting_and_notes() {
        let mut a = Story::with_text(StoryId(1), "Alpha beta\nGamma delta", ParaFormat::default());
        a.format_chars(0..5, |f| f.over.size = Some(20.0));
        a.format_paras(11..11, |p| p.style = "Head".into());
        a.insert_note(8, "A note.", ParaFormat::default());
        a.check().unwrap();
        let slice = a.extract(0..a.len());
        slice.check().unwrap();
        assert_eq!(slice.notes.len(), 1);
        let mut b = Story::with_text(StoryId(2), "Start: end", ParaFormat::default());
        let end = b.insert_story(7, &slice);
        b.check().unwrap();
        assert_eq!(&b.text[7..end], slice.text.as_str());
        assert_eq!(b.char_format_at(8).over.size, Some(20.0));
        assert_eq!(b.paras[1].style, "Head");
        assert_eq!(b.notes.len(), 1);
        assert_eq!(b.notes[0].text.text, "A note.");
        // A partial slice.
        let e = 8 + FOOTNOTE_REF.len_utf8();
        let part = a.extract(2..e);
        part.check().unwrap();
        assert_eq!(part.text, a.text[2..e]);
        assert_eq!(part.notes.len(), 1);
        assert!(a.extract(2..8).notes.is_empty());
    }

    #[test]
    fn append_story_with_maximal_ids_does_not_overflow() {
        let mut a = Story::with_text(StoryId(1), "Alpha", ParaFormat::default());
        a.tables.insert(u64::MAX, Arc::new(crate::table::Table::new(u64::MAX, 1, 1, 0, 0, 100.0)));
        let note = |id| Arc::new(crate::notes::Footnote { id, text: Story::with_text(StoryId(0), "n", ParaFormat::default()) });
        a.endnotes.push(note(u64::MAX));
        a.notes.push(note(u64::MAX));
        a.rev = u64::MAX;
        let mut b = Story::with_text(StoryId(2), "Beta", ParaFormat::default());
        b.tables.insert(1, Arc::new(crate::table::Table::new(1, 1, 1, 0, 0, 100.0)));
        b.endnotes.push(note(1));
        b.notes.push(note(1));
        a.append_story(b);
        assert_eq!(a.text, "Alpha\nBeta");
        assert_eq!(a.endnotes.len(), 2);
        assert_eq!(a.notes.len(), 2);
    }

    fn append_editorial(st: &mut Story, text: &str, author: &str) {
        st.insert(st.len(), &NOTE_MARK.to_string());
        let n = Arc::make_mut(st.editorial.last_mut().unwrap());
        n.text = text.into();
        n.author = author.into();
    }

    fn rich_citation() -> Story {
        let mut st = Story::with_text(StoryId(0), "Café citation\n第二段", ParaFormat::default());
        st.direction = crate::TextDirection::RightToLeft;
        st.vertical = true;
        st.format_chars(0..5, |f| {
            f.style = "Citation character".into();
            f.over.size = Some(19.0);
            f.over.change = Some(crate::ChangeMark::Inserted);
        });
        st.format_paras(0..st.len(), |p| {
            p.style = "Citation paragraph".into();
            p.chars.tracking = Some(17.0);
        });
        st.insert_note(st.len(), "Nested footnote", ParaFormat::default());
        st.insert_endnote(st.len(), "Nested endnote", ParaFormat::default());
        append_editorial(&mut st, "Nested comment", "Nested author");
        let anchor = st.insert_anchor(st.len(), "Nested destination");
        st.insert_xref(st.len(), crate::xref::CrossRef { target: anchor, format: "Page Number".into() });
        st.insert_index_ref(st.len(), crate::index::IndexRef { topics: vec!["Citation".into()], ..Default::default() });
        st.insert_object(st.len(), crate::anchored::AnchoredObject::default());
        st.insert_table(st.len(), crate::table::Table::new(7, 1, 1, 0, 0, 100.0));
        st.check().unwrap();
        st
    }

    #[test]
    fn clipped_note_payloads_survive_copy_with_destination_ids_and_nested_content() {
        let mut source = Story::with_text(StoryId(1), "Before é", ParaFormat::default());
        source.insert_endnote(source.len(), "Outside before", ParaFormat::default());
        append_editorial(&mut source, "Outside before", "Other");
        let a = source.len();
        source.insert(a, "正文");
        source.insert_note(source.len(), "Footnote control", ParaFormat::default());
        let id = source.insert_endnote(source.len(), "Replaced by rich citation", ParaFormat::default()).unwrap();
        source.endnote_mut(id).unwrap().text = rich_citation();
        append_editorial(&mut source, "Keep this comment — é", "Reviewer 李");
        let b = source.len();
        source.insert_endnote(b, "Outside after", ParaFormat::default());
        append_editorial(&mut source, "Outside after", "Other");
        source.format_chars(a..b, |f| f.over.change = Some(crate::ChangeMark::Deleted));
        let original = source.clone();
        let slice = source.extract(a..b);
        assert_eq!(slice.endnotes.len(), 1, "copy includes the selected citation payload, not just its marker");
        assert_eq!(slice.editorial.len(), 1);
        assert_eq!(slice.endnotes[0].text, rich_citation());
        assert_eq!((slice.editorial[0].text.as_str(), slice.editorial[0].author.as_str()), ("Keep this comment — é", "Reviewer 李"));
        assert_eq!(slice.notes[0].text.text, "Footnote control");
        slice.check().unwrap();
        let mut dest = Story::with_text(StoryId(2), "Destination", ParaFormat::default());
        dest.insert_note(dest.len(), "Existing footnote", ParaFormat::default());
        // Force destination ids above the source ids; copies must not import outer ids.
        for _ in 0..4 {
            dest.insert_endnote(dest.len(), "Existing citation", ParaFormat::default());
            append_editorial(&mut dest, "Existing comment", "Existing author");
        }
        let prefix = dest.clone();
        let at = dest.len();
        let end = dest.insert_story(at, &slice);
        assert_eq!(&dest.text[at..end], slice.text);
        assert_eq!(dest.endnotes[4].text, slice.endnotes[0].text, "all nested Story data, formats, changes and payloads survive");
        assert_eq!(dest.editorial[4].text, slice.editorial[0].text);
        assert_eq!(dest.editorial[4].author, slice.editorial[0].author);
        assert_eq!(dest.endnotes[4].id, 5);
        assert_eq!(dest.editorial[4].id, 5);
        assert_ne!(dest.endnotes[4].id, slice.endnotes[0].id);
        assert_ne!(dest.editorial[4].id, slice.editorial[0].id);
        assert_eq!(dest.endnotes[..4], prefix.endnotes);
        assert_eq!(dest.editorial[..4], prefix.editorial);
        assert_eq!(dest.notes[0], prefix.notes[0]);
        assert_eq!(dest.notes[1].text, slice.notes[0].text);
        assert_eq!(dest.format_after(at), slice.format_after(0));
        dest.insert_story(dest.len(), &slice);
        assert_eq!(dest.endnotes[5].id, 6);
        assert_eq!(dest.editorial[5].id, 6);
        dest.endnote_mut(5).unwrap().text.insert(0, "Edited copy: ");
        Arc::make_mut(&mut dest.editorial[4]).text = "Edited copy".into();
        assert_eq!(source, original, "editing a copy must leave the entire source unchanged");
        assert_eq!(dest.endnotes[5].text, slice.endnotes[0].text);
        assert_eq!(dest.editorial[5].text, slice.editorial[0].text);
        dest.check().unwrap();
    }

    #[test]
    fn note_fix_keeps_existing_slice_payload_and_table_policies() {
        let source = rich_citation();
        let slice = source.extract(0..source.len());
        let mut dest = Story::new(StoryId(3));
        dest.insert_anchor(0, "Existing destination");
        let old_anchor = dest.anchors[0].clone();
        let at = dest.len();
        let end = dest.insert_story(at, &slice);
        assert_eq!(&dest.text[at..end], source.text);
        assert_eq!(dest.notes[0].text, source.notes[0].text);
        assert_eq!(dest.endnotes[0].text, source.endnotes[0].text);
        assert_eq!(dest.editorial[0].text, source.editorial[0].text);
        assert_eq!(dest.editorial[0].author, source.editorial[0].author);
        assert_eq!(dest.anchors[0], old_anchor);
        assert_ne!(dest.anchors[1].id, source.anchors[0].id);
        assert_eq!(dest.anchors[1].name, source.anchors[0].name);
        assert_eq!(dest.xrefs, source.xrefs, "cross-reference targets retain the existing policy");
        assert_eq!(dest.index_refs, source.index_refs);
        assert_eq!(dest.objects, source.objects);
        let copied_table = dest.tables.values().next().unwrap();
        let source_table = source.tables.values().next().unwrap();
        let mut expected = (**source_table).clone();
        expected.id = copied_table.id;
        assert_eq!(**copied_table, expected);
        assert_ne!(copied_table.id, source_table.id);
        dest.check().unwrap();
    }
}
