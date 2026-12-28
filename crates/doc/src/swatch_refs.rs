//! Every place a document names a swatch: renaming one makes them follow the new name, and objects
//! and text pasted from another document bring the swatches they name.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use pagenor_color::{Swatch, SwatchValue};

use crate::attrs::{CharAttrs, ParaAttrs};
use crate::item::{Fill, Item, Stroke, TextFrameOptions};
use crate::story::Story;
use crate::styles::{AltFillsAttrs, AltStrokesAttrs, CellStrokeAttrs};
use crate::table::{AltFills, AltStrokes, Cell, CellStroke, Table, TableOptions};
use crate::{Document, StoryId};

/// How deep into groups and nested texts the walks here go: past it a hostile document's nesting
/// is left alone rather than exhausting the stack.
const MAX_DEPTH: u32 = 64;

/// The stories of the text frames in `it` and its members.
fn frame_stories(it: &Item, depth: u32, out: &mut BTreeSet<StoryId>) {
    if depth > MAX_DEPTH {
        return;
    }
    out.extend(it.text_frame().map(|t| t.story));
    for k in it.children() {
        frame_stories(k, depth + 1, out);
    }
}

/// Visit the swatch names in `st` and the texts inside it (table cells, footnotes, endnotes), and
/// collect into `frames` the stories of the text frames anchored in any of them. What is visited
/// is a copy, a table one cell at a time, so a large table is never copied as a whole.
fn read_story(n: &Names, st: &Story, depth: u32, frames: &mut BTreeSet<StoryId>) {
    if depth > MAX_DEPTH {
        return;
    }
    let mut own = st.clone();
    own.tables.clear();
    own.notes.clear();
    own.endnotes.clear();
    n.story(&mut own);
    for o in &st.objects {
        frame_stories(&o.item, 0, frames);
    }
    for t in st.tables.values() {
        n.table_options(&mut t.options.clone());
        for c in &t.cells {
            n.cell(&mut c.clone());
            read_story(n, &c.text, depth + 1, frames);
        }
    }
    for note in st.notes.iter().chain(&st.endnotes) {
        read_story(n, &note.text, depth + 1, frames);
    }
}

/// Visits every swatch name in what it walks, as `visit` (which may change it) says.
struct Names<'a> {
    visit: &'a dyn Fn(&mut String),
}

impl Names<'_> {
    fn s(&self, v: &mut String) {
        (self.visit)(v);
    }
    fn o(&self, v: &mut Option<String>) {
        if let Some(v) = v {
            self.s(v);
        }
    }
    fn fill(&self, f: &mut Fill) {
        self.s(&mut f.swatch);
    }
    fn stroke(&self, s: &mut Stroke) {
        self.s(&mut s.swatch);
        self.s(&mut s.gap_swatch);
    }
    fn frame(&self, o: &mut TextFrameOptions) {
        self.s(&mut o.column_rule_color);
    }
    fn chars(&self, c: &mut CharAttrs) {
        for v in [&mut c.fill, &mut c.stroke, &mut c.underline_color, &mut c.strikethrough_color] {
            self.o(v);
        }
    }
    fn para(&self, p: &mut ParaAttrs) {
        for r in [&mut p.rule_above, &mut p.rule_below].into_iter().flatten() {
            self.s(&mut r.color);
        }
        self.o(&mut p.shading_color);
        self.o(&mut p.border_color);
        self.o(&mut p.border_gap_color);
    }
    fn cell_stroke(&self, s: &mut CellStroke) {
        self.s(&mut s.color);
        self.s(&mut s.gap_color);
    }
    fn alt_fills(&self, f: &mut AltFills) {
        self.s(&mut f.first_color);
        self.s(&mut f.next_color);
    }
    fn alt_strokes(&self, s: &mut AltStrokes) {
        self.cell_stroke(&mut s.first_stroke);
        self.cell_stroke(&mut s.next_stroke);
    }
    fn stroke_attrs(&self, s: &mut CellStrokeAttrs) {
        self.o(&mut s.color);
    }
    fn alt_fill_attrs(&self, f: &mut AltFillsAttrs) {
        self.o(&mut f.first_color);
        self.o(&mut f.next_color);
    }
    fn alt_stroke_attrs(&self, s: &mut AltStrokesAttrs) {
        self.stroke_attrs(&mut s.first_stroke);
        self.stroke_attrs(&mut s.next_stroke);
    }
    /// An item and everything inside it (group members). Depth-bounded for hostile documents.
    fn item(&self, it: &mut Item, depth: u32) {
        if depth > MAX_DEPTH {
            return;
        }
        self.fill(&mut it.fill);
        self.stroke(&mut it.stroke);
        let e = &mut it.effects;
        for c in [
            &mut e.drop_shadow.color,
            &mut e.inner_shadow.color,
            &mut e.outer_glow.color,
            &mut e.inner_glow.color,
            &mut e.satin.color,
            &mut e.bevel.highlight,
            &mut e.bevel.shadow,
        ] {
            self.s(c);
        }
        if let Some(tf) = it.text_frame_mut() {
            self.frame(&mut tf.options);
        }
        if let Some(kids) = it.children_mut() {
            for k in kids {
                self.item(Arc::make_mut(k), depth + 1);
            }
        }
    }
    fn table(&self, t: &mut Table) {
        self.table_options(&mut t.options);
        for c in &mut t.cells {
            self.cell(c);
        }
    }
    /// A table's own borders, alternating fills and strokes.
    fn table_options(&self, o: &mut TableOptions) {
        self.cell_stroke(&mut o.border);
        for b in o.borders.iter_mut().flatten() {
            self.cell_stroke(b);
        }
        for f in [&mut o.alt_rows, &mut o.alt_cols].into_iter().flatten() {
            self.alt_fills(f);
        }
        for s in [&mut o.row_strokes, &mut o.column_strokes].into_iter().flatten() {
            self.alt_strokes(s);
        }
    }
    /// One cell's fill and strokes (its text is visited separately).
    fn cell(&self, c: &mut Cell) {
        self.s(&mut c.fill);
        for s in &mut c.strokes {
            self.cell_stroke(s);
        }
    }
    /// One story's own text, objects and tables (cell and note text are visited separately).
    fn story(&self, st: &mut Story) {
        for f in &mut st.paras {
            self.para(&mut f.para);
            self.chars(&mut f.chars);
            if let Some(inherited) = &mut f.eof_inherited_chars {
                self.chars(inherited);
            }
        }
        for r in &mut st.chars {
            self.chars(&mut r.format.over);
        }
        for o in &mut st.objects {
            self.item(&mut Arc::make_mut(o).item, 0);
        }
        for t in st.tables.values_mut() {
            self.table(Arc::make_mut(t));
        }
        st.rev = st.rev.wrapping_add(1);
    }
}

impl Document {
    /// Point every reference to swatch `from` at `to`: tints based on it, colour groups, inks,
    /// styles, page items (fills, strokes, gaps, effects, column rules), text colours, rules,
    /// shading and borders, tables and the footnote rule. The swatch itself is renamed by the
    /// caller.
    pub fn rename_swatch_refs(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        let rename = |v: &mut String| {
            if v == from {
                *v = to.to_string();
            }
        };
        self.visit_swatch_refs(&Names { visit: &rename });
    }

    /// Whether anything uses swatch `name`: a tint based on it, a style, a new-object default, a
    /// page item, text, a table or a note. Its colour group and its own ink settings don't count.
    /// Reads a copy of the document, so it is for a command, not for every frame.
    pub fn swatch_in_use(&self, name: &str) -> bool {
        let found = std::cell::Cell::new(false);
        let seen = |v: &mut String| {
            if v == name {
                found.set(true);
            }
        };
        let mut copy = self.clone();
        copy.color_groups.clear();
        copy.inks.to_process.clear();
        copy.inks.aliases.retain(|(ink, _)| ink != name);
        copy.visit_swatch_refs(&Names { visit: &seen });
        found.get()
    }

    /// Copy from `src` the swatches that `items` name and this document lacks: in their fills,
    /// strokes and effects, in the text, tables and anchored objects of their frames (whose
    /// stories are this document's), and the base of a tint. A name this document already has
    /// keeps this document's colour. Returns how many were added.
    pub fn adopt_item_swatches(&mut self, src: &[Swatch], items: &[Item]) -> usize {
        self.adopt_swatches(src, |n, stories| {
            for it in items {
                frame_stories(it, 0, stories);
                n.item(&mut it.clone(), 0);
            }
        })
    }

    /// [`Document::adopt_item_swatches`] for formatted text about to be pasted (a copied story
    /// slice whose anchored text frames already have their stories here).
    pub fn adopt_text_swatches(&mut self, src: &[Swatch], text: &Story) -> usize {
        self.adopt_swatches(src, |n, stories| read_story(n, text, 0, stories))
    }

    /// The swatches of `src` that `read` visits and this document lacks. `read` also gives the
    /// stories to read next.
    fn adopt_swatches(&mut self, src: &[Swatch], read: impl FnOnce(&Names, &mut BTreeSet<StoryId>)) -> usize {
        let used = RefCell::new(BTreeSet::new());
        let collect = |v: &mut String| {
            used.borrow_mut().insert(v.clone());
        };
        let n = Names { visit: &collect };
        let mut seen = BTreeSet::new();
        read(&n, &mut seen);
        let mut todo: Vec<StoryId> = seen.iter().copied().collect();
        while let Some(sid) = todo.pop() {
            let Some(st) = self.story(sid) else { continue };
            let mut inner = BTreeSet::new();
            read_story(&n, st, 0, &mut inner);
            todo.extend(inner.into_iter().filter(|s| seen.insert(*s)));
        }
        let mut needed = BTreeSet::new();
        let mut todo: Vec<String> = used.into_inner().into_iter().collect();
        while let Some(name) = todo.pop() {
            if self.swatch(&name).is_some() || !needed.insert(name.clone()) {
                continue;
            }
            if let Some(SwatchValue::Tint { base, .. }) = src.iter().find(|w| w.name == name).map(|w| &w.value) {
                todo.push(base.clone());
            }
        }
        // In the source's order, so they line up in the Swatches panel as they did there.
        let mut added = 0;
        for w in src {
            if needed.remove(&w.name) {
                self.swatches.push(w.clone());
                added += 1;
            }
        }
        added
    }

    /// Every swatch name the document holds outside the swatch list's own names, through `n`.
    fn visit_swatch_refs(&mut self, n: &Names) {
        n.s(&mut self.settings.new_object.fill);
        n.s(&mut self.settings.new_object.stroke);
        for w in &mut self.swatches {
            if let SwatchValue::Tint { base, .. } = &mut w.value {
                n.s(base);
            }
        }
        for g in &mut self.color_groups {
            for w in &mut g.swatches {
                n.s(w);
            }
        }
        for w in &mut self.inks.to_process {
            n.s(w);
        }
        for (a, b) in &mut self.inks.aliases {
            n.s(a);
            n.s(b);
        }
        n.s(&mut self.footnote_options.rule.color);
        let styles = self.styles_mut();
        for p in &mut styles.paragraph {
            n.para(&mut p.para);
            n.chars(&mut p.chars);
        }
        for c in &mut styles.character {
            n.chars(&mut c.chars);
        }
        for o in &mut styles.object {
            if let Some(f) = &mut o.fill {
                n.fill(f);
            }
            if let Some(s) = &mut o.stroke {
                n.stroke(s);
            }
            if let Some(tf) = &mut o.text_frame {
                n.frame(tf);
            }
        }
        for c in &mut styles.cell {
            n.o(&mut c.fill);
            if let Some(s) = &mut c.stroke {
                n.cell_stroke(s);
            }
            for s in &mut c.strokes {
                n.stroke_attrs(s);
            }
        }
        for t in &mut styles.table {
            if let Some(b) = &mut t.border {
                n.cell_stroke(b);
            }
            for b in &mut t.borders {
                n.stroke_attrs(b);
            }
            if let Some(f) = &mut t.alt_rows {
                n.alt_fills(f);
            }
            n.alt_fill_attrs(&mut t.row_fills);
            n.alt_fill_attrs(&mut t.column_fills);
            n.alt_stroke_attrs(&mut t.row_strokes);
            n.alt_stroke_attrs(&mut t.column_strokes);
        }
        for sp in self.spreads.iter_mut().chain(self.parents.iter_mut()) {
            for it in &mut Arc::make_mut(sp).items {
                n.item(Arc::make_mut(it), 0);
            }
        }
        for sid in self.stories.keys().copied().collect::<Vec<_>>() {
            if let Some(story) = self.story_mut(sid) {
                story.for_each_text_mut(&mut |st| n.story(st));
            }
        }
    }
}
