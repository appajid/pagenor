//! Copy spreads into their final page positions with shared story remapping.
use super::{Result, Session, bad};
use pagenor_doc::{Document, PageId, Spread, SpreadRef};
use pagenor_geom::Vec2;
use serde_json::{Value, json};
use std::{collections::HashSet, sync::Arc};
const ID: &str = "layout.pages.duplicateSpread";
fn index(value: &Value) -> Result<usize> {
    value.as_u64().and_then(|n| usize::try_from(n).ok()).ok_or_else(|| bad(ID, "spread indices must be nonnegative whole numbers"))
}
pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let at_end = match p.get("atEnd") {
        None => false,
        Some(Value::Bool(v)) => *v,
        _ => return Err(bad(ID, "atEnd must be true or false")),
    };
    let to = p.get("to").map(index).transpose()?;
    let mut seen = HashSet::new();
    let mut requested = Vec::new();
    if let Some(raw) = p.get("spreads") {
        if p.get("spread").is_some() || to.is_some() {
            return Err(bad(ID, "spreads cannot be combined with spread or to"));
        }
        let raw = raw.as_array().ok_or_else(|| bad(ID, "spreads must be an array of spread indices"))?;
        if raw.is_empty() {
            return Err(bad(ID, "spreads must not be empty"));
        }
        for v in raw {
            let i = index(v)?;
            if seen.insert(i) {
                requested.push(i);
            }
        }
    } else {
        requested.push(p.get("spread").map(index).transpose()?.unwrap_or(0));
    }
    let d = &s.doc()?.doc;
    if to.is_some_and(|to| to > d.page_count()) || requested.iter().any(|i| d.spreads.get(*i).is_none_or(|sp| sp.pages.is_empty())) {
        return Err(bad(ID, "no such spread or destination page"));
    }
    s.edit(|d, _| copy(d, &requested, at_end, to))
}
fn locate(d: &Document, id: PageId) -> Option<(usize, usize)> {
    d.spreads.iter().enumerate().find_map(|(si, s)| s.pages.iter().position(|p| p.id == id).map(|pi| (si, pi)))
}
fn copy(d: &mut Document, requested: &[usize], at_end: bool, to: Option<usize>) -> Result<Value> {
    let source = d.clone();
    let sections: Vec<_> = source.sections.iter().map(|s| (s.clone(), source.page(s.start).map(|p| p.id))).collect();
    let mut copies: Vec<(Arc<Spread>, Vec<PageId>)> = Vec::new();
    for &si in requested {
        let sp = source.spreads.get(si).cloned().ok_or_else(|| bad(ID, "no such spread"))?;
        let after = if at_end {
            d.page_count().saturating_sub(1)
        } else {
            let last = sp.pages.last().ok_or_else(|| bad(ID, "source spread is empty"))?.id;
            d.pages().find_map(|(i, _, p)| (p.id == last).then_some(i)).ok_or_else(|| bad(ID, "source page no longer exists"))?
        };
        let ids = d.insert_pages(Some(after), sp.pages.len(), sp.pages.first().and_then(|p| p.parent))?;
        copies.push((sp, ids));
    }
    // Retain original section starts by page identity as inserts shift their absolute positions.
    d.sections = sections
        .into_iter()
        .map(|(mut s, id)| {
            if let Some(i) = id.and_then(|id| d.pages().find_map(|(i, _, p)| (p.id == id).then_some(i))) {
                s.start = i;
            }
            s
        })
        .collect();
    for (sp, ids) in &copies {
        for (source, &id) in sp.pages.iter().zip(ids) {
            let (si, pi) = locate(d, id).ok_or_else(|| bad(ID, "copied page no longer exists"))?;
            let spread = Arc::make_mut(d.spreads.get_mut(si).ok_or_else(|| bad(ID, "copied spread no longer exists"))?);
            let page = spread.pages.get_mut(pi).ok_or_else(|| bad(ID, "copied page no longer exists"))?;
            let (new_id, side, x) = (page.id, page.side, page.x);
            *page = source.clone();
            page.id = new_id;
            page.side = side;
            page.x = x;
        }
    }
    for spread in &mut d.spreads {
        Arc::make_mut(spread).relayout();
    }
    let mut entries = Vec::new();
    let mut all_ids = Vec::new();
    for (sp, ids) in &copies {
        let mut destinations = Vec::with_capacity(ids.len());
        for (source, &id) in sp.pages.iter().zip(ids) {
            let (si, pi) = locate(d, id).ok_or_else(|| bad(ID, "copied page no longer exists"))?;
            let spread = Arc::make_mut(d.spreads.get_mut(si).ok_or_else(|| bad(ID, "copied spread no longer exists"))?);
            let page = spread.pages.get_mut(pi).ok_or_else(|| bad(ID, "copied page no longer exists"))?;
            let dx = page.x - source.x;
            for guide in &mut page.guides {
                if guide.orientation == pagenor_doc::Orientation::Vertical {
                    guide.position += dx;
                }
            }
            destinations.push((si, page.x));
            all_ids.push(id);
        }
        for item in &sp.items {
            let pi = sp.page_at_x(item.bounds().center().x).unwrap_or(0);
            let source = sp.pages.get(pi).ok_or_else(|| bad(ID, "source page no longer exists"))?;
            let &(si, x) = destinations.get(pi).ok_or_else(|| bad(ID, "copied page no longer exists"))?;
            entries.push((item.id, SpreadRef::Doc(si), Vec2::new(x - source.x, 0.0)));
        }
    }
    super::super::object::duplicate_from_placed(d, &source, &entries)?;
    let copied: HashSet<_> = all_ids.iter().copied().collect();
    if let Some(dest) = to {
        let mut moving: Vec<_> = d.pages().filter_map(|(i, _, p)| copied.contains(&p.id).then_some(i)).collect();
        moving.sort_unstable();
        let before = (0..d.page_count()).filter(|i| moving.binary_search(i).is_err()).nth(dest).unwrap_or(d.page_count());
        d.move_pages(&moving, before)?;
    }
    let pages: Vec<_> = d.pages().filter_map(|(i, _, p)| copied.contains(&p.id).then_some(i)).collect();
    let first =
        all_ids.first().and_then(|id| d.pages().find_map(|(i, _, p)| (p.id == *id).then_some(i))).ok_or_else(|| bad(ID, "no pages were copied"))?;
    Ok(json!({"page":first,"pages":pages}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pagenor_doc::{Guide, ItemId, Orientation};
    fn session(pages: usize) -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages":pages,"facingPages":true,"width":400,"height":600})).unwrap();
        s
    }
    fn frame(s: &mut Session, page: usize, offset: f64, text: &str) -> ItemId {
        let d = &s.doc().unwrap().doc;
        let (si, pi) = d.page_loc(page).unwrap();
        let x = d.spreads[si].pages[pi].x;
        let r = s
            .execute("frame.create", &json!({"spread":si,"rect":[x+offset,50.0,x+offset+100.0,150.0],"content":"text","text":text,"caret":false}))
            .unwrap();
        ItemId(r["id"].as_u64().unwrap())
    }
    #[test]
    fn page_copies_at_end_keep_each_pages_geometry_guides_master_and_raw_text() {
        let mut s = session(4);
        s.execute("layout.pageSize", &json!({"pages":[2],"width":550})).unwrap();
        s.execute("layout.parents.new", &json!({"prefix":"B"})).unwrap();
        s.execute("layout.pages.applyParent", &json!({"pages":[2],"parent":"B"})).unwrap();
        s.edit(|d, _| {
            let (si, pi) = d.page_loc(1).unwrap();
            let pg = &mut Arc::make_mut(&mut d.spreads[si]).pages[pi];
            pg.guides.push(Guide {
                orientation: Orientation::Vertical,
                position: pg.x + 25.0,
                spread: false,
                locked: false,
                layer: None,
                liquid: false,
            });
            Ok(())
        })
        .unwrap();
        let a = frame(&mut s, 1, 50.0, "Source  తెలుగు");
        let b = frame(&mut s, 2, 80.0, "");
        s.execute("text.thread", &json!({"from":a.0,"to":b.0})).unwrap();
        let original = s.doc().unwrap().doc.clone();
        let source_story = original.item(a).unwrap().text_frame().unwrap().story;
        let undo = s.doc().unwrap().history.undo.len();
        let result = s.execute(ID, &json!({"spread":1,"atEnd":true})).unwrap();
        assert_eq!(result["page"], 4);
        assert_eq!(result["pages"], json!([4, 5]));
        let d = &s.doc().unwrap().doc;
        assert_eq!(d.page_count(), 6);
        let copied: Vec<_> = d.spreads.iter().flat_map(|sp| sp.items.iter()).filter(|i| i.id != a && i.id != b).collect();
        assert_eq!(copied.len(), 2);
        let ca = copied.iter().find(|i| d.page_of_item(i.id) == Some(4)).unwrap();
        let cb = copied.iter().find(|i| d.page_of_item(i.id) == Some(5)).unwrap();
        assert!((ca.bounds().center().x - d.page(4).unwrap().x - 100.0).abs() < 1e-8);
        assert!((cb.bounds().center().x - d.page(5).unwrap().x - 130.0).abs() < 1e-8);
        for (copy, source) in [(4, 1), (5, 2)] {
            assert_eq!(d.page(copy).unwrap().width, original.page(source).unwrap().width);
            assert_eq!(d.page(copy).unwrap().parent, original.page(source).unwrap().parent);
            assert_eq!(d.page(copy).unwrap().margins, original.page(source).unwrap().margins);
        }
        assert!((d.page(4).unwrap().guides[0].position - d.page(4).unwrap().x - 25.0).abs() < 1e-8);
        let story = ca.text_frame().unwrap().story;
        assert_ne!(story, source_story);
        assert_eq!(cb.text_frame().unwrap().story, story);
        assert_eq!(d.story(story).unwrap().text, original.story(source_story).unwrap().text);
        assert_eq!(d.story(story).unwrap().frames, vec![ca.id, cb.id]);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.page_count(), 4);
        assert_eq!(s.doc().unwrap().doc.stories.len(), original.stories.len());
    }
    #[test]
    fn page_copies_share_threads_across_spreads_and_keep_source_frame_order() {
        let mut s = session(8);
        let a = frame(&mut s, 0, 50.0, "First ");
        let b = frame(&mut s, 7, 80.0, "last");
        s.execute("text.thread", &json!({"from":a.0,"to":b.0})).unwrap();
        let source = s.doc().unwrap().doc.clone();
        let old_story = source.item(a).unwrap().text_frame().unwrap().story;
        let result = s.execute(ID, &json!({"spreads":[4,0]})).unwrap();
        assert_eq!(result["page"], 9);
        assert_eq!(result["pages"], json!([1, 9]));
        let d = &s.doc().unwrap().doc;
        let copy_a = d.spreads.iter().flat_map(|sp| sp.items.iter()).find(|i| d.page_of_item(i.id) == Some(1)).unwrap();
        let copy_b = d.spreads.iter().flat_map(|sp| sp.items.iter()).find(|i| d.page_of_item(i.id) == Some(9)).unwrap();
        let new_story = copy_a.text_frame().unwrap().story;
        assert_ne!(new_story, old_story);
        assert_eq!(copy_b.text_frame().unwrap().story, new_story);
        assert_eq!(d.story(new_story).unwrap().frames, vec![copy_a.id, copy_b.id]);
        assert_eq!(d.story(new_story).unwrap().text, source.story(old_story).unwrap().text);
        assert_eq!(d.page_of_item(a), Some(0));
        assert_eq!(d.page_of_item(b), Some(8));
    }
    #[test]
    fn page_copy_to_a_gap_keeps_one_undo_and_bad_requests_do_not_edit() {
        let mut s = session(4);
        let item = frame(&mut s, 0, 50.0, "Cover");
        let original = s.doc().unwrap().doc.clone();
        let undo = s.doc().unwrap().history.undo.len();
        for p in [
            json!({"spread":-1}),
            json!({"spread":0,"to":5}),
            json!({"spreads":[]}),
            json!({"spreads":[0,99]}),
            json!({"spreads":[0],"spread":0}),
            json!({"spreads":[0],"to":0}),
            json!({"spread":0,"atEnd":"yes"}),
        ] {
            assert!(s.execute(ID, &p).is_err());
            assert_eq!(s.doc().unwrap().doc, original);
            assert_eq!(s.doc().unwrap().history.undo.len(), undo);
        }
        let r = s.execute(ID, &json!({"spread":0,"to":4})).unwrap();
        assert_eq!(r["page"], 4);
        let d = &s.doc().unwrap().doc;
        assert_eq!(d.page_count(), 5);
        let copy = d.spreads.iter().flat_map(|sp| sp.items.iter()).find(|i| i.id != item).unwrap();
        assert_eq!(d.page_of_item(copy.id), Some(4));
        assert!((copy.bounds().center().x - d.page(4).unwrap().x - 100.0).abs() < 1e-8);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
    }
}
