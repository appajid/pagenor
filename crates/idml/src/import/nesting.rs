//! Import-only nesting limits, before the recursive model conversion walks a part.
use crate::xml::{El, Node};
use std::collections::BTreeMap;

const MAX_TABLES: usize = 8;
const MAX_ITEMS: usize = 32;
const MAX_ELEMENTS: usize = 96;

#[derive(Clone, Copy, Default)]
struct Depth {
    elements: usize,
    tables: usize,
    items: usize,
}
impl Depth {
    fn enter(mut self, name: &str) -> Option<Self> {
        self.elements += 1;
        if matches!(name, "Table" | "Footnote") {
            self.tables += 1;
        }
        if matches!(name, "Rectangle" | "TextFrame" | "Oval" | "Polygon" | "GraphicLine" | "Group") {
            self.items += 1;
        }
        (self.elements <= MAX_ELEMENTS && self.tables <= MAX_TABLES && self.items <= MAX_ITEMS).then_some(self)
    }
}

pub(super) fn limit(parts: &mut [El]) -> Option<String> {
    let mut dropped = BTreeMap::new();
    for part in parts {
        prune(part, Depth::default(), &mut dropped);
    }
    if dropped.is_empty() {
        return None;
    }
    let mut names: Vec<_> = dropped.iter().take(8).map(|(name, count)| format!("{name} ({count})")).collect();
    if dropped.len() > 8 {
        names.push(format!("{} other kinds", dropped.len() - 8));
    }
    Some(format!(
        "Content nested too deeply was left out, with everything inside it: {} (limits: {MAX_TABLES} tables/footnotes, {MAX_ITEMS} page items, {MAX_ELEMENTS} elements).",
        names.join(", ")
    ))
}
fn prune(el: &mut El, depth: Depth, dropped: &mut BTreeMap<String, usize>) {
    el.children.retain_mut(|node| {
        let Node::El(child) = node else {
            return true;
        };
        match depth.enter(child.local()) {
            Some(inside) => {
                prune(child, inside, dropped);
                true
            }
            None => {
                *dropped.entry(child.local().chars().take(40).collect()).or_insert(0) += 1;
                false
            }
        }
    });
}
