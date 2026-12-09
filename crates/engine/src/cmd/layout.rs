//! Layout menu and Pages/Layers panels: pages, spreads, parents, margins & columns, layers.

use pagenor_doc::{LAYER_COLORS, Layer, LayerId, Margins, SpreadId};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_doc, ok, str_param};
use crate::{Result, Session};
mod cover;
mod duplicate_pages;
mod move_pages;
mod unused_layers;

/// A start page number parameter: a whole number in 1..=[`pagenor_doc::MAX_PAGE_NUMBER`].
fn start_number(cmd: &str, key: &str, v: &Value) -> Result<u32> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=pagenor_doc::MAX_PAGE_NUMBER).contains(n))
        .ok_or_else(|| bad(cmd, format!("`{key}` must be a whole number from 1 to {}", pagenor_doc::MAX_PAGE_NUMBER)))
}

/// Each page's margin box, by spread and page id.
pub(super) fn margin_boxes(d: &pagenor_doc::Document) -> Vec<(pagenor_doc::SpreadRef, pagenor_doc::PageId, pagenor_geom::Rect)> {
    d.spread_refs()
        .filter_map(|r| d.spread(r).map(|sp| (r, sp)))
        .flat_map(|(r, sp)| sp.pages.iter().map(move |pg| (r, pg.id, pg.margin_rect())))
        .collect()
}

/// Layout Adjustment: objects on each page move and resize from its old margin box to its new
/// one (content keeps its size; frames that auto-fit refit).
pub(super) fn adjust_layout(d: &mut pagenor_doc::Document, before: &[(pagenor_doc::SpreadRef, pagenor_doc::PageId, pagenor_geom::Rect)]) {
    use pagenor_geom::Affine;
    let after = margin_boxes(d);
    for (r, pid, old) in before {
        let Some((_, _, new)) = after.iter().find(|(r2, p2, _)| r2 == r && p2 == pid) else { continue };
        if old == new || old.width() < 1e-6 || old.height() < 1e-6 {
            continue;
        }
        let m = Affine::translate((new.x0, new.y0))
            * Affine::scale_non_uniform(new.width() / old.width(), new.height() / old.height())
            * Affine::translate((-old.x0, -old.y0));
        let Some(sp) = d.spread(*r) else { continue };
        // The page's objects (by centre, measured against the old boxes).
        let ids: Vec<pagenor_doc::ItemId> = sp
            .items
            .iter()
            .filter(|it| {
                let c = it.bounds().center();
                // Pages share a spread side by side: the margin box's page is the one under the centre's x.
                before
                    .iter()
                    .filter(|(r2, _, _)| r2 == r)
                    .min_by(|a, b| dist(a.2, c.x).total_cmp(&dist(b.2, c.x)))
                    .is_some_and(|(_, p2, _)| p2 == pid)
            })
            .map(|it| it.id)
            .collect();
        for id in ids {
            let Some(it) = d.item_mut(id) else { continue };
            if matches!(it.content, pagenor_doc::Content::Group { .. }) {
                it.xf = m * it.xf;
            } else {
                let inner = it.xf.inverse() * m * it.xf;
                it.path.transform(inner);
                if let Some(w) = &mut it.wrap.path {
                    w.transform(inner);
                }
                let ib = it.inner_bounds();
                if let pagenor_doc::Content::Graphic(g) = &mut it.content {
                    // Content keeps its size but moves with the frame; auto-fit refits.
                    let o = inner * pagenor_geom::Point::ZERO;
                    g.xf = Affine::translate(o.to_vec2()) * g.xf;
                    if let Some(xf) = g.fitted(ib, g.auto_fit) {
                        g.xf = xf;
                    }
                }
            }
        }
    }
}

/// Horizontal distance from `x` to a margin box (0 inside).
fn dist(r: pagenor_geom::Rect, x: f64) -> f64 {
    if x < r.x0 {
        r.x0 - x
    } else if x > r.x1 {
        x - r.x1
    } else {
        0.0
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "layout.parentPageSize",
            "Master Page Size",
            [],
            None,
            "{parent: spread id, page: 0-based, width?, height?, anchor?: 0–8} — resize one master page in one undo step",
            has_doc,
            parent_page_size
        ),
        cmd!(
            "layout.coverResize",
            "Resize Book Cover",
            [],
            None,
            "{page: 1-based, oldSpine, newSpine} — resize one flat cover and its spine-aware artwork in one undo step",
            has_doc,
            cover::cover_resize
        ),
        cmd!(
            "layout.pages.insert",
            "Insert Pages…",
            ["Layout", "Pages"],
            Some("Cmd+Shift+P"),
            "{count?: 1 (1 to 9999), after?: 0-based page index (default: last; past end appends), before?: page index (instead of after; 0 inserts first), parent?: master id|prefix|label|null}",
            has_doc,
            |s, p| {
                let count = match p.get("count").filter(|v| !v.is_null()) {
                    None => 1,
                    Some(v) => v
                        .as_u64()
                        .filter(|n| (1..=9999).contains(n))
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(|| bad("layout.pages.insert", format!("count {v}: 1 to 9999 pages")))?,
                };
                let st = s.doc()?;
                let n = st.doc.page_count();
                if p.get("after").is_some() && p.get("before").is_some() {
                    return Err(bad("layout.pages.insert", "give after or before, not both"));
                }
                let index = |key: &str| -> crate::Result<Option<usize>> {
                    match p.get(key) {
                        None => Ok(None),
                        Some(v) => v
                            .as_u64()
                            .map(|v| usize::try_from(v).unwrap_or(usize::MAX))
                            .filter(|i| key == "after" || *i < n)
                            .map(Some)
                            .ok_or_else(|| bad("layout.pages.insert", format!("{key}: expected a page index, got {v}"))),
                    }
                };
                let after = match (index("after")?, index("before")?) {
                    (_, Some(b)) => b.checked_sub(1),
                    (a, None) => Some(a.unwrap_or(n.saturating_sub(1))),
                };
                let parent = parent_ref(&st.doc, p.get("parent"))?.unwrap_or_else(|| st.doc.default_parent());
                s.edit(|d, _| {
                    let ids = d.insert_pages(after, count, parent)?;
                    Ok(json!({"pages": ids.len(), "total": d.page_count()}))
                })
            }
        ),
        cmd!(
            "layout.rotateSpreadView",
            "Rotate Spread",
            [],
            None,
            "{spread?: index (0), angle: 90 (clockwise) | -90 | 180 | 0 (clear)} — turn one spread on screen (output is unaffected)",
            has_doc,
            |s, p| {
                let si = p.get("spread").and_then(Value::as_u64).unwrap_or(0) as usize;
                let angle = p.get("angle").and_then(Value::as_i64).unwrap_or(90);
                s.edit(|d, _| {
                    let sp = d.spreads.get_mut(si).ok_or_else(|| bad("layout.rotateSpreadView", "no such spread"))?;
                    let pg = std::sync::Arc::make_mut(sp).pages.first_mut().ok_or_else(|| bad("layout.rotateSpreadView", "empty spread"))?;
                    pg.view_rotation = if angle == 0 { 0 } else { ((pg.view_rotation as i64 + angle.div_euclid(90)).rem_euclid(4)) as u8 };
                    Ok(json!({"rotation": pg.view_rotation as u32 * 90}))
                })
            }
        ),
        cmd!("layout.pages.delete", "Delete Pages", ["Layout", "Pages"], None, "{pages: [index]}", has_doc, |s, p| {
            let pages: Vec<usize> = p
                .get("pages")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).map(|v| v as usize).collect())
                .unwrap_or_default();
            s.edit(|d, sel| {
                d.delete_pages(&pages)?;
                sel.items.retain(|i| d.item(*i).is_some());
                sel.text = sel.text.filter(|t| d.story(t.story).is_some());
                ok()
            })
        }),
        cmd!(
            "layout.pages.move",
            "Move Pages…",
            ["Layout", "Pages"],
            None,
            "{from, to} or {pages: [0-based page indices] | 1-based range string, before?: 0..=pageCount, after?: 0-based page index, to?: final start index}",
            has_doc,
            move_pages::run
        ),
        cmd!(
            "layout.pages.duplicateSpread",
            "Duplicate Spread",
            ["Layout", "Pages"],
            None,
            "{spread?: index (0), atEnd?: false, to?: final page index} or {spreads: [0-based spread indices], atEnd?: false} → {page, pages: [copied page indices]}",
            has_doc,
            duplicate_pages::run
        ),
        cmd!(
            "layout.pages.applyParent",
            "Apply Master to Pages…",
            ["Layout", "Pages"],
            None,
            "{pages?: [0-based index] | 1-based range string (default all), parent: \"A\"|null, setDefault?: false}",
            has_doc,
            |s, p| {
                let d = &s.doc()?.doc;
                let pages = page_targets("layout.pages.applyParent", d, p.get("pages"))?;
                let parent = super::masters::parent_id(d, p.get("parent"), true)?;
                let set_default = p.get("setDefault").and_then(Value::as_bool).unwrap_or(false);
                if set_default && (parent.is_none() || pages.len() != d.page_count() || !(0..d.page_count()).all(|i| pages.contains(&i))) {
                    return Err(bad("layout.pages.applyParent", "a default master must apply to every page"));
                }
                s.edit(|d, _| {
                    d.apply_parent(&pages, parent)?;
                    if set_default {
                        d.settings.default_parent = parent;
                    }
                    Ok(json!({"applied":pages.len()}))
                })
            }
        ),
        cmd!("layout.parents.new", "New Master…", ["Layout", "Pages"], None, "{prefix?, name?: \"Master\", applyAll?: false}", has_doc, |s, p| {
            let name = str_param(p, "name").unwrap_or("Master").to_string();
            s.edit(|d, _| {
                let prefix = str_param(p, "prefix").map(str::to_string).unwrap_or_else(|| d.next_parent_prefix());
                if prefix.trim().is_empty()
                    || name.trim().is_empty()
                    || d.parents.iter().any(|sp| sp.parent.as_ref().is_some_and(|i| i.prefix == prefix))
                {
                    return Err(bad("layout.parents.new", "use a unique, non-empty prefix and a non-empty name"));
                }
                let m = d.page(0).map(|p| (p.columns.count, p.columns.gutter, p.margins)).unwrap_or((1, 12.0, Margins::uniform(36.0)));
                let id = d.add_parent(&prefix, &name, m.0, m.1, m.2);
                if p.get("applyAll").and_then(Value::as_bool).unwrap_or(false) {
                    d.apply_parent(&(0..d.page_count()).collect::<Vec<_>>(), Some(id))?;
                    d.settings.default_parent = Some(id);
                }
                Ok(json!({"id": id.0, "prefix": prefix}))
            })
        }),
        cmd!(
            "layout.parents.delete",
            "Delete Master",
            [],
            None,
            "{id: parent spread id} — unapply the parent and keep local overrides as ordinary items",
            has_doc,
            |s, p| {
                let id = p.get("id").and_then(Value::as_u64).map(SpreadId).ok_or_else(|| bad("layout.parents.delete", "missing parent id"))?;
                s.edit(|d, sel| {
                    d.delete_parent(id)?;
                    *sel = Default::default();
                    ok()
                })?;
                let st = s.doc_mut()?;
                if st.doc.parents.is_empty() {
                    st.editing_parents = false;
                }
                ok()
            }
        ),
        cmd!(noundo "layout.parents.edit", "Edit Masters", [], None, "{on: bool} — show parent spreads on the canvas", has_doc, |s, p| {
            let st = s.doc_mut()?;
            st.editing_parents = p.get("on").and_then(Value::as_bool).unwrap_or(!st.editing_parents);
            st.selection = Default::default();
            st.revision += 1;
            ok()
        }),
        cmd!(
            "layout.marginsAndColumns",
            "Margins and Columns…",
            ["Layout"],
            None,
            "{parent?: master prefix, side?: all|left|right|single (master only), pages?: [index] (default all), margins?: number|{top,bottom,inside,outside}, columns?, gutter?, adjustLayout?: bool (objects follow the margins)}",
            has_doc,
            |s, p| {
                if p.get("parent").is_some() {
                    return super::masters::settings(s, p);
                }
                let pages: Option<Vec<usize>> =
                    p.get("pages").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|v| v as usize).collect());
                let p = p.clone();
                let adjust = p.get("adjustLayout").and_then(Value::as_bool).unwrap_or(false);
                s.edit(|d, _| {
                    let before = adjust.then(|| margin_boxes(d));
                    let all: Vec<usize> = pages.clone().unwrap_or_else(|| (0..d.page_count()).collect());
                    for abs in all {
                        let Some((si, pi)) = d.page_loc(abs) else { continue };
                        let Some(pg) = d.spreads.get_mut(si).and_then(|sp| std::sync::Arc::make_mut(sp).pages.get_mut(pi)) else { continue };
                        if p.get("margins").is_some() || p.get("columns").is_some() || p.get("gutter").is_some() {
                            pg.inherit_parent_settings = false;
                        }
                        match p.get("margins") {
                            Some(Value::Number(n)) => pg.margins = Margins::uniform(n.as_f64().unwrap_or(36.0)),
                            Some(v @ Value::Object(_)) => {
                                if let Ok(m) = serde_json::from_value(v.clone()) {
                                    pg.margins = m;
                                }
                            }
                            _ => {}
                        }
                        if let Some(c) = p.get("columns").and_then(Value::as_u64) {
                            pg.columns.count = (c as u32).clamp(1, 216);
                        }
                        if let Some(g) = p.get("gutter").and_then(Value::as_f64) {
                            pg.columns.gutter = g.max(0.0);
                        }
                    }
                    if let Some(b) = before {
                        adjust_layout(d, &b);
                    }
                    ok()
                })
            }
        ),
        cmd!(
            "layout.documentSetup",
            "Document Setup…",
            ["File"],
            Some("Cmd+Alt+P"),
            "{width?, height?, pages?: count, startPage?: n, facingPages?, binding?: leftToRight|rightToLeft, intent?: print|web|mobile, bleed?, slug?: n | [top, bottom, inside, outside], adjustLayout?: bool (objects follow the new page size)} → the document setup",
            has_doc,
            |s, p| {
                let p = p.clone();
                if p.as_object().is_none_or(|o| o.is_empty()) {
                    return Ok(document_setup(&s.doc()?.doc));
                }
                let edges = |k: &str| -> Option<[f64; 4]> {
                    match p.get(k)? {
                        Value::Array(a) if a.len() == 4 => {
                            let v: Vec<f64> = a.iter().filter_map(Value::as_f64).map(|v| v.max(0.0)).collect();
                            (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
                        }
                        v => v.as_f64().map(|b| [b.max(0.0); 4]),
                    }
                };
                let (bleed, slug) = (edges("bleed"), edges("slug"));
                for k in ["width", "height"] {
                    if let Some(v) = p.get(k)
                        && !v.as_f64().is_some_and(|x| x > 0.0 && x <= 15552.0)
                    {
                        return Err(bad("layout.documentSetup", format!("{k}: page size out of range (0 < size ≤ 216 in)")));
                    }
                }
                let margins: Option<Margins> = match p.get("margins") {
                    None => None,
                    Some(Value::Number(n)) => n.as_f64().map(Margins::uniform),
                    Some(v) => serde_json::from_value(v.clone()).ok(),
                };
                if margins.is_some_and(|m| ![m.top, m.bottom, m.inside, m.outside].iter().all(|v| v.is_finite() && (0.0..=15552.0).contains(v))) {
                    return Err(bad("layout.documentSetup", "margins: 0 to 216 in"));
                }
                if p.get("margins").is_some() && margins.is_none() {
                    return Err(bad("layout.documentSetup", "margins: a number or {top, bottom, inside, outside}"));
                }
                let intent: Option<pagenor_doc::Intent> = p.get("intent").and_then(|v| serde_json::from_value(v.clone()).ok());
                let pages = p.get("pages").and_then(Value::as_u64).map(|n| n.clamp(1, 9999) as usize);
                let adjust = p.get("adjustLayout").and_then(Value::as_bool).unwrap_or(false);
                s.edit(|d, _| {
                    let before = adjust.then(|| margin_boxes(d));
                    if let Some(f) = p.get("facingPages").and_then(Value::as_bool) {
                        d.settings.facing_pages = f;
                    }
                    if let Some(b) = p.get("binding").and_then(Value::as_str) {
                        d.settings.right_to_left_binding = b == "rightToLeft";
                        d.order_parent_pages();
                    }
                    if let Some(b) = bleed {
                        d.settings.bleed = b;
                    }
                    if let Some(b) = slug {
                        d.settings.slug = b;
                    }
                    if let Some(i) = intent {
                        d.settings.intent = i;
                    }
                    if let Some(n) = p.get("startPage").map(|v| start_number("layout.documentSetup", "startPage", v)).transpose()? {
                        if !d.sections.iter().any(|x| x.start == 0) {
                            d.sections.insert(
                                0,
                                pagenor_doc::Section {
                                    start: 0,
                                    start_number: None,
                                    style: Default::default(),
                                    prefix: String::new(),
                                    marker: String::new(),
                                    include_prefix: false,
                                },
                            );
                        }
                        if let Some(first) = d.sections.iter_mut().find(|x| x.start == 0) {
                            first.start_number = Some(n);
                        }
                    }
                    // Number of Pages: add at the end (with the last page's parent) or remove from the end.
                    if let Some(n) = pages {
                        let have = d.page_count();
                        if n > have {
                            let parent = d.default_parent();
                            d.insert_pages(Some(have - 1), n - have, parent)?;
                        } else if n < have {
                            d.delete_pages(&(n..have).collect::<Vec<_>>())?;
                        }
                    }
                    let w = p.get("width").and_then(Value::as_f64);
                    let h = p.get("height").and_then(Value::as_f64);
                    // Pages with a liquid rule re-flow their objects (Adjust Layout aside).
                    let liquid_before: Vec<(usize, usize, pagenor_geom::Rect)> = if adjust {
                        vec![]
                    } else {
                        d.spreads
                            .iter()
                            .enumerate()
                            .flat_map(|(si, sp)| {
                                sp.pages.iter().enumerate().filter(|(_, pg)| !pg.liquid.is_off()).map(move |(pi, pg)| (si, pi, pg.bounds()))
                            })
                            .collect()
                    };
                    if w.is_some() || h.is_some() {
                        d.settings.page_width = w.unwrap_or(d.settings.page_width);
                        d.settings.page_height = h.unwrap_or(d.settings.page_height);
                        for sp in d.spreads.iter_mut().chain(d.parents.iter_mut()) {
                            let sp = std::sync::Arc::make_mut(sp);
                            for pg in &mut sp.pages {
                                pg.width = d.settings.page_width;
                                pg.height = d.settings.page_height;
                            }
                            sp.relayout();
                        }
                    }
                    if let Some(m) = margins {
                        for sp in d.spreads.iter_mut().chain(d.parents.iter_mut()) {
                            for pg in &mut std::sync::Arc::make_mut(sp).pages {
                                pg.margins = m;
                            }
                        }
                    }
                    d.repaginate();
                    if let Some(b) = before {
                        adjust_layout(d, &b);
                    }
                    for (si, pi, old) in liquid_before {
                        super::liquid::apply(d, pagenor_doc::SpreadRef::Doc(si), pi, old);
                    }
                    Ok(document_setup(d))
                })
            }
        ),
        cmd!(
            "layout.pages.toSpread",
            "Add Page to Spread",
            ["Layout", "Pages"],
            None,
            "{page (1-based), spread (0-based)} — the page joins that spread (up to 10 pages; the spread stops shuffling)",
            has_doc,
            |s, p| {
                let page =
                    p.get("page").and_then(Value::as_u64).filter(|n| *n >= 1).ok_or_else(|| bad("layout.pages.toSpread", "missing page"))? as usize;
                let spread = p.get("spread").and_then(Value::as_u64).ok_or_else(|| bad("layout.pages.toSpread", "missing spread"))? as usize;
                s.edit(|d, _| {
                    d.page_to_spread(page - 1, spread)?;
                    Ok(json!({"spreads": d.spreads.len()}))
                })
            }
        ),
        cmd!(
            "layout.spreadShuffle",
            "Allow Selected Spread to Shuffle",
            ["Layout", "Pages"],
            None,
            "{spread (0-based), allow: bool} — off keeps the spread's pages together when pages are added or removed",
            has_doc,
            |s, p| {
                let si = p.get("spread").and_then(Value::as_u64).unwrap_or(0) as usize;
                let allow = p.get("allow").and_then(Value::as_bool).unwrap_or(true);
                s.edit(|d, _| {
                    let sp = d.spreads.get_mut(si).ok_or_else(|| bad("layout.spreadShuffle", "no such spread"))?;
                    std::sync::Arc::make_mut(sp).allow_shuffle = allow;
                    if allow {
                        d.repaginate();
                    }
                    ok()
                })
            }
        ),
        cmd!(
            "layout.pageSize",
            "Page Size",
            [],
            None,
            "{pages: [1-based page numbers], width?, height?, preset?: \"A4\"|\"Letter\"|…} — pages of their own size (Page tool); objects on the pages keep their place on them",
            has_doc,
            page_size
        ),
        cmd!(
            "layout.section",
            "Numbering & Section Options…",
            ["Layout"],
            None,
            "{page (1-based; starts a section there), startNumber?: n|null (continue), style?: arabic|upperRoman|lowerRoman|upperLetters|lowerLetters|arabicLeadingZero|arabicThreeDigits|arabicFourDigits, prefix? (up to 8 characters; no + or comma), includePrefix?, marker?, remove?: bool}",
            has_doc,
            |s, p| {
                let page = p
                    .get("page")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or_else(|| bad("layout.section", "invalid or missing page"))?;
                let n = s.doc()?.doc.page_count();
                if page == 0 || page > n {
                    return Err(bad("layout.section", format!("no page {page}")));
                }
                let start = page - 1;
                if let Some(prefix) = p.get("prefix").and_then(Value::as_str)
                    && (prefix.chars().count() > 8 || prefix.contains(['+', ',']))
                {
                    return Err(bad("layout.section", "section prefix: up to 8 characters, without + or ,"));
                }
                let p = p.clone();
                s.edit(|d, _| {
                    if p.get("remove").and_then(Value::as_bool).unwrap_or(false) && start != 0 {
                        d.sections.retain(|x| x.start != start);
                        return ok();
                    }
                    let mut sec = d.sections.iter().find(|x| x.start == start).cloned().unwrap_or(pagenor_doc::Section {
                        start,
                        start_number: None,
                        style: Default::default(),
                        prefix: String::new(),
                        marker: String::new(),
                        include_prefix: false,
                    });
                    match p.get("startNumber") {
                        Some(Value::Null) => sec.start_number = None,
                        Some(v) => sec.start_number = Some(start_number("layout.section", "startNumber", v)?),
                        None => {}
                    }
                    if let Some(v) = p.get("style") {
                        sec.style = match serde_json::from_value(v.clone()) {
                            Ok(pagenor_doc::NumberStyle::Symbols) => return Err(bad("layout.section", "symbols don't number pages")),
                            Ok(style) => style,
                            Err(e) => return Err(bad("layout.section", e.to_string())),
                        };
                    }
                    if let Some(v) = p.get("prefix").and_then(Value::as_str) {
                        sec.prefix = v.into();
                    }
                    if let Some(v) = p.get("includePrefix").and_then(Value::as_bool) {
                        sec.include_prefix = v;
                    }
                    if let Some(v) = p.get("marker").and_then(Value::as_str) {
                        sec.marker = v.into();
                    }
                    d.sections.retain(|x| x.start != start);
                    d.sections.push(sec);
                    d.sections.sort_by_key(|x| x.start);
                    Ok(json!({"names": (0..d.page_count()).map(|i| d.page_name(i)).collect::<Vec<_>>()}))
                })
            }
        ),
        cmd!(
            "layout.numberingSection",
            "Apply Numbering & Section Options",
            [],
            None,
            "{section: {page, startNumber?, style?, prefix?, marker?, includePrefix?, remove?}, chapter: {style?, source?, start?}} — apply both parts atomically in one undo step",
            has_doc,
            |s, p| {
                let section =
                    p.get("section").filter(|v| v.is_object()).ok_or_else(|| bad("layout.numberingSection", "section must be an object"))?;
                let chapter =
                    p.get("chapter").filter(|v| v.is_object()).ok_or_else(|| bad("layout.numberingSection", "chapter must be an object"))?;
                // Prepare with the existing commands in an isolated session. Nothing
                // touches the live document/history/journal until both parts succeed.
                let mut prepared = Session::new();
                prepared.prefs.smart_text_reflow = false;
                prepared.add_document(s.doc()?.clone());
                prepared.execute("layout.section", section)?;
                prepared.execute("layout.chapterNumbering", chapter)?;
                let result = prepared.doc()?.doc.clone();
                s.edit(|d, _| {
                    *d = (*result).clone();
                    ok()
                })?;
                chapter_numbering(s)
            }
        ),
        cmd!(
            "layout.chapterNumbering",
            "Document Chapter Numbering",
            [],
            None,
            "{style?: arabic|upperRoman|lowerRoman|upperLetters|lowerLetters|arabicLeadingZero|arabicThreeDigits|arabicFourDigits, start?: n (Start Chapter Numbering at), source?: automatic|userDefined|sameAsPrevious} → {chapterNumber, label, style, source, book: the open book holding the document, or null}; no parameters reports the setting",
            has_doc,
            |s, p| {
                let fields = p.as_object().ok_or_else(|| bad("layout.chapterNumbering", "parameters must be an object"))?;
                if fields.is_empty() {
                    return chapter_numbering(s);
                }
                let style = match p.get("style") {
                    Some(v) => match serde_json::from_value::<pagenor_doc::NumberStyle>(v.clone()) {
                        Ok(pagenor_doc::NumberStyle::Symbols) | Err(_) => {
                            return Err(bad("layout.chapterNumbering", format!("unknown chapter style {v}")));
                        }
                        Ok(style) => Some(style),
                    },
                    None => None,
                };
                let mut source = match p.get("source") {
                    Some(v) => Some(
                        serde_json::from_value::<pagenor_doc::ChapterSource>(v.clone())
                            .map_err(|_| bad("layout.chapterNumbering", format!("unknown chapter number source {v}")))?,
                    ),
                    None => None,
                };
                let start = match p.get("start") {
                    Some(v) => Some(
                        v.as_u64()
                            .filter(|n| (1..=MAX_CHAPTER).contains(n))
                            .ok_or_else(|| bad("layout.chapterNumbering", format!("start: 1 to {MAX_CHAPTER}")))? as u32,
                    ),
                    None => None,
                };
                // A start number alone means Start Chapter Numbering at.
                if start.is_some() && source.is_none() {
                    source = Some(pagenor_doc::ChapterSource::UserDefined);
                }
                s.edit(|d, _| {
                    if let Some(style) = style {
                        d.settings.chapter_style = style;
                    }
                    if let Some(source) = source {
                        d.settings.chapter_source = source;
                    }
                    if let Some(n) = start {
                        d.settings.chapter_number = n;
                    }
                    ok()
                })?;
                chapter_numbering(s)
            }
        ),
        cmd!("layer.move", "Move Layer", [], None, "{id, to: index (0 = top/frontmost)}", has_doc, |s, p| {
            let id = LayerId(p.get("id").and_then(Value::as_u64).ok_or_else(|| bad("layer.move", "missing id"))?);
            let to = p.get("to").and_then(Value::as_u64).ok_or_else(|| bad("layer.move", "missing to"))?;
            s.edit(|d, _| {
                let i = d.layers.iter().position(|l| l.id == id).ok_or_else(|| bad("layer.move", "no such layer"))?;
                let to = usize::try_from(to).ok().filter(|t| *t < d.layers.len()).ok_or_else(|| bad("layer.move", "to out of range"))?;
                let l = d.layers.remove(i);
                d.layers.insert(to, l);
                ok()
            })
        }),
        cmd!(noundo "layer.selectItems", "Select All on Layer", [], None, "{id}", has_doc, |s, p| {
            let id = LayerId(p.get("id").and_then(Value::as_u64).unwrap_or(0));
            let st = s.doc_mut()?;
            let ids: Vec<_> = st.doc.spreads.iter().flat_map(|sp| sp.items.iter().filter(|i| i.layer == id && !i.locked).map(|i| i.id)).collect();
            st.selection = pagenor_doc::Selection::items(ids);
            st.revision += 1;
            ok()
        }),
        cmd!("layer.new", "New Layer…", [], None, "{name?}", has_doc, |s, p| {
            let name = str_param(p, "name").map(str::to_string);
            let r = s.edit(|d, _| {
                let id = LayerId(d.alloc());
                let n = d.layers.len();
                let name = name.clone().unwrap_or_else(|| format!("Layer {}", n + 1));
                d.layers.insert(
                    0,
                    Layer {
                        id,
                        name,
                        color: LAYER_COLORS[n % LAYER_COLORS.len()].1,
                        visible: true,
                        locked: false,
                        printable: true,
                        show_guides: true,
                        suppress_wrap_when_hidden: false,
                    },
                );
                Ok(id)
            })?;
            s.doc_mut()?.active_layer = r;
            Ok(json!({"id": r.0}))
        }),
        cmd!(
            "layer.duplicate",
            "Duplicate Layer",
            [],
            None,
            "{id} → {id} — duplicate the layer's settings, guides and objects above it",
            has_doc,
            duplicate_layer
        ),
        cmd!(
            "layer.set",
            "Layer Options…",
            [],
            None,
            "{id, name?, color?: [r,g,b] | layer colour name (\"Light Blue\", \"Red\", …), visible?, locked?, printable?, showGuides?, suppressWrapWhenHidden?} — names are unique and not empty",
            has_doc,
            set_layer
        ),
        cmd!("layer.delete", "Delete Layer", [], None, "{id}", has_doc, |s, p| {
            let id = LayerId(p.get("id").and_then(Value::as_u64).unwrap_or(0));
            s.edit(|d, sel| {
                if d.layers.len() < 2 {
                    return Err(bad("layer.delete", "a document needs at least one layer"));
                }
                let doomed: Vec<_> =
                    d.spreads.iter().chain(d.parents.iter()).flat_map(|sp| sp.items.iter().filter(|i| i.layer == id).map(|i| i.id)).collect();
                for i in doomed {
                    let _ = d.remove_item(i);
                }
                d.layers.retain(|l| l.id != id);
                *sel = Default::default();
                ok()
            })
        }),
        cmd!(
            "layer.merge",
            "Merge Layers",
            [],
            None,
            "{ids: [layer ids], into?: layer id (default: the first)} — their objects move to `into`, the other layers are deleted",
            has_doc,
            |s, p| {
                let ids: Vec<LayerId> =
                    p.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(LayerId).collect()).unwrap_or_default();
                let into = p
                    .get("into")
                    .and_then(Value::as_u64)
                    .map(LayerId)
                    .or_else(|| ids.first().copied())
                    .ok_or_else(|| bad("layer.merge", "no layers"))?;
                s.edit(|d, _| {
                    if d.layer(into).is_none() || ids.iter().any(|l| d.layer(*l).is_none()) {
                        return Err(bad("layer.merge", "no such layer"));
                    }
                    let gone: Vec<LayerId> = ids.iter().copied().filter(|l| *l != into).collect();
                    for sp in d.spreads.iter_mut().chain(d.parents.iter_mut()) {
                        if !sp.items.iter().any(|i| gone.contains(&i.layer)) {
                            continue;
                        }
                        for it in &mut std::sync::Arc::make_mut(sp).items {
                            if gone.contains(&it.layer) {
                                std::sync::Arc::make_mut(it).layer = into;
                            }
                        }
                    }
                    d.layers.retain(|l| !gone.contains(&l.id));
                    Ok(json!({"merged": gone.len()}))
                })
            }
        ),
        cmd!(
            "layer.deleteUnused",
            "Delete Unused Layers",
            [],
            None,
            "{} — layers without objects, including group/state/note/cell content (one layer always stays)",
            has_doc,
            |s, _| {
                let result = s.edit(|d, _| {
                    let used = unused_layers::used(d);
                    let before = d.layers.len();
                    if d.layers.iter().any(|layer| used.contains(&layer.id)) {
                        d.layers.retain(|layer| used.contains(&layer.id));
                    } else {
                        d.layers.truncate(1);
                    }
                    Ok(json!({"deleted": before - d.layers.len()}))
                })?;
                let state = s.doc_mut()?;
                if state.doc.layer(state.active_layer).is_none() {
                    state.active_layer = state.doc.default_layer();
                }
                Ok(result)
            }
        ),
        cmd!(
            "layer.others",
            "Hide/Lock Others",
            [],
            None,
            "{id, hide?: bool, lock?: bool, show?: true (Show All Layers), unlock?: true (Unlock All Layers)} — Hide Others / Lock Others act on every layer but `id`",
            has_doc,
            |s, p| {
                let id = LayerId(p.get("id").and_then(Value::as_u64).unwrap_or(0));
                let f = |k: &str| p.get(k).and_then(Value::as_bool).unwrap_or(false);
                let (hide, lock, show, unlock) = (f("hide"), f("lock"), f("show"), f("unlock"));
                s.edit(|d, _| {
                    for l in &mut d.layers {
                        if show {
                            l.visible = true;
                        }
                        if unlock {
                            l.locked = false;
                        }
                        if l.id != id {
                            if hide {
                                l.visible = false;
                            }
                            if lock {
                                l.locked = true;
                            }
                        }
                    }
                    ok()
                })
            }
        ),
        cmd!(noundo "layer.activate", "Set Active Layer", [], None, "{id}", has_doc, |s, p| {
            let id = LayerId(p.get("id").and_then(Value::as_u64).unwrap_or(0));
            let st = s.doc_mut()?;
            if st.doc.layer(id).is_none() {
                return Err(bad("layer.activate", "no such layer"));
            }
            st.active_layer = id;
            st.revision += 1;
            ok()
        }),
    ]
}

/// `"A"` → that parent's id; `null` → Some(None) (= [None]); missing → None (use default).
fn parent_ref(d: &pagenor_doc::Document, v: Option<&Value>) -> crate::Result<Option<Option<SpreadId>>> {
    let Some(v) = v else { return Ok(None) };
    if v.is_null() || v.as_str() == Some("[None]") {
        return Ok(Some(None));
    }
    let matches: Vec<_> = d
        .parents
        .iter()
        .filter(|parent| match v {
            Value::Number(_) => v.as_u64() == Some(parent.id.0),
            Value::String(name) => parent.parent.as_ref().is_some_and(|p| p.prefix == *name || p.label() == *name),
            _ => false,
        })
        .map(|p| p.id)
        .collect();
    match matches.as_slice() {
        [id] => Ok(Some(Some(*id))),
        [] => Err(bad("layout.pages.insert", format!("no master {v}"))),
        _ => Err(bad("layout.pages.insert", format!("ambiguous master {v}; use its id"))),
    }
}

#[allow(dead_code)]
fn _r(_: Result<()>) {}

/// Layout › Page Size (the Page tool): resize pages one by one. Left pages grow to the left
/// (the spine stays put); objects move with their page.
fn page_size(s: &mut crate::Session, p: &Value) -> Result<Value> {
    let pages: Vec<usize> = p
        .get("pages")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().map(|v| v.as_u64().and_then(|n| usize::try_from(n).ok())).collect::<Option<Vec<_>>>())
        .unwrap_or_default();
    let n = s.doc()?.doc.page_count();
    if pages.is_empty() || pages.iter().any(|x| *x == 0 || *x > n) {
        return Err(bad("layout.pageSize", "give `pages` (1-based)"));
    }
    let (mut w, mut h) = (p.get("width").and_then(Value::as_f64), p.get("height").and_then(Value::as_f64));
    if let Some(name) = str_param(p, "preset") {
        let pr = pagenor_doc::build::PRESETS
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| bad("layout.pageSize", format!("no preset `{name}`")))?;
        w = Some(pr.width);
        h = Some(pr.height);
    }
    s.edit(|d, _| {
        resize_pages(d, &pages, w, h);
        Ok(json!({"pages": pages.len()}))
    })
}

/// Give `pages` (1-based) their own size. Objects stay on their page; pages with a liquid rule
/// re-flow their objects by it.
pub(crate) fn resize_pages(d: &mut pagenor_doc::Document, pages: &[usize], w: Option<f64>, h: Option<f64>) {
    for page in pages {
        if let Some((si, pi)) = d.page_loc(page.saturating_sub(1)) {
            resize_spread_page(d, pagenor_doc::SpreadRef::Doc(si), pi, w, h);
        }
    }
}
fn resize_spread_page(d: &mut pagenor_doc::Document, target: pagenor_doc::SpreadRef, pi: usize, w: Option<f64>, h: Option<f64>) {
    let Some(sp) = d.spread_mut(target) else { return };
    let old: Vec<f64> = sp.pages.iter().map(|x| x.x).collect();
    let old_bounds = sp.pages[pi].bounds();
    let pg = &mut sp.pages[pi];
    let dw = w.map_or(0.0, |w| w.max(1.0) - pg.width);
    if let Some(w) = w {
        pg.width = w.max(1.0);
    }
    if let Some(h) = h {
        pg.height = h.max(1.0);
    }
    let left = pg.side == pagenor_doc::PageSide::Left;
    sp.relayout();
    // Keep the spine: shift the whole spread back when a left page grows.
    if left && dw != 0.0 {
        for q in &mut sp.pages {
            q.x -= dw;
        }
    }
    let new: Vec<f64> = sp.pages.iter().map(|x| x.x).collect();
    // Objects follow their page.
    let shifts: Vec<(f64, f64, f64)> =
        sp.pages.iter().enumerate().map(|(k, q)| (old[k], old[k] + q.width - if k == pi { dw } else { 0.0 }, new[k] - old[k])).collect();
    for it in &mut sp.items {
        let cx = it.bounds().center().x;
        if let Some((_, _, dx)) = shifts.iter().find(|(a, b, _)| cx >= *a && cx < *b)
            && *dx != 0.0
        {
            let it = std::sync::Arc::make_mut(it);
            it.xf = pagenor_geom::Affine::translate((*dx, 0.0)) * it.xf;
        }
    }
    // Page guides move with their page.
    for (k, q) in sp.pages.iter_mut().enumerate() {
        let dx = new[k] - old[k];
        if dx != 0.0 {
            for g in q.guides.iter_mut().filter(|g| g.orientation == pagenor_doc::Orientation::Vertical) {
                g.position += dx;
            }
        }
    }
    // Liquid rules: objects were carried along with the page's left edge.
    let moved = old_bounds + pagenor_geom::Vec2::new(new[pi] - old[pi], 0.0);
    super::liquid::apply(d, target, pi, moved);
}

/// File › Document Setup values.
fn document_setup(d: &pagenor_doc::Document) -> Value {
    let st = &d.settings;
    let start = d.sections.iter().find(|x| x.start == 0).and_then(|x| x.start_number).unwrap_or(1);
    json!({"width": st.page_width, "height": st.page_height, "pages": d.page_count(), "startPage": start, "facingPages": st.facing_pages,
        "binding": if st.right_to_left_binding { "rightToLeft" } else { "leftToRight" }, "intent": st.intent, "bleed": st.bleed, "slug": st.slug,
        "margins": d.page(0).map(|p| p.margins), "primaryTextFrame": st.primary_text_frame})
}

/// The largest chapter number (as for page numbers).
const MAX_CHAPTER: u64 = 99_999;

/// The active document's chapter numbering, and the open book that holds it.
pub fn chapter_numbering(s: &Session) -> Result<Value> {
    let st = s.doc()?;
    let set = &st.doc.settings;
    let book = s
        .book
        .as_ref()
        .filter(|b| st.path.as_deref().is_some_and(|p| b.documents.iter().any(|d| super::book::document_path(d) == super::book::document_path(p))))
        .map(|b| std::path::Path::new(&b.path).file_stem().map_or_else(|| b.path.clone(), |n| n.to_string_lossy().to_string()));
    Ok(
        json!({"chapterNumber": set.chapter_number.clamp(1, 99_999), "label": st.doc.chapter_label(), "style": set.chapter_style, "source": set.chapter_source, "book": book}),
    )
}

/// Layer Options: every field in one undo step; a bad name or colour changes nothing.
fn set_layer(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "layer.set";
    let id = LayerId(p.get("id").and_then(Value::as_u64).ok_or_else(|| bad(ID, "missing id"))?);
    let name = match p.get("name") {
        Some(v) => Some(v.as_str().map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| bad(ID, "a layer needs a name"))?.to_string()),
        None => None,
    };
    let color: Option<[u8; 3]> = match p.get("color") {
        None => None,
        Some(Value::String(n)) => Some(
            LAYER_COLORS
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(n))
                .map(|(_, c)| *c)
                .ok_or_else(|| bad(ID, format!("unknown layer colour `{n}`")))?,
        ),
        Some(v) => Some(serde_json::from_value(v.clone()).map_err(|_| bad(ID, "color is [r,g,b] (0–255) or a layer colour name"))?),
    };
    let flag = |k: &str| match p.get(k) {
        None => Ok(None),
        Some(v) => v.as_bool().map(Some).ok_or_else(|| bad(ID, format!("`{k}` is true or false"))),
    };
    let (visible, locked, printable) = (flag("visible")?, flag("locked")?, flag("printable")?);
    let (guides, wrap) = (flag("showGuides")?, flag("suppressWrapWhenHidden")?);
    s.edit(|d, _| {
        if let Some(n) = &name
            && d.layers.iter().any(|l| l.id != id && l.name == *n)
        {
            return Err(bad(ID, format!("a layer named `{n}` exists")));
        }
        let l = d.layer_mut(id).ok_or_else(|| bad(ID, "no such layer"))?;
        if let Some(n) = name {
            l.name = n;
        }
        if let Some(c) = color {
            l.color = c;
        }
        for (slot, v) in [
            (&mut l.visible, visible),
            (&mut l.locked, locked),
            (&mut l.printable, printable),
            (&mut l.show_guides, guides),
            (&mut l.suppress_wrap_when_hidden, wrap),
        ] {
            if let Some(v) = v {
                *slot = v;
            }
        }
        ok()
    })
}

#[cfg(test)]
mod setup_tests {
    #[test]
    fn document_setup_sets_every_pages_margins_in_one_step() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages": 3, "margins": 36})).unwrap();
        let f = s.execute("frame.create", &json!({"rect": [36, 36, 576, 756], "content": "text"})).unwrap();
        let r = s.execute("layout.documentSetup", &json!({})).unwrap();
        assert_eq!(r["margins"], json!({"top": 36.0, "bottom": 36.0, "inside": 36.0, "outside": 36.0}));
        let m = json!({"top": 72, "bottom": 54, "inside": 72, "outside": 72});
        let r = s.execute("layout.documentSetup", &json!({"margins": m, "bleed": 9, "adjustLayout": true})).unwrap();
        assert_eq!(r["margins"]["bottom"], 54.0);
        let d = &s.doc().unwrap().doc;
        assert!(
            d.spreads.iter().chain(&d.parents).flat_map(|sp| &sp.pages).all(|pg| pg.margins.top == 72.0 && pg.margins.bottom == 54.0),
            "every page and parent page"
        );
        let b = d.item(pagenor_doc::ItemId(f["id"].as_u64().unwrap())).unwrap().bounds();
        assert!((b.y0 - 72.0).abs() < 1e-6, "Adjust Layout: the frame follows the margins ({b:?})");
        // One step: undo brings back the margins and the bleed.
        s.execute("edit.undo", &json!({})).unwrap();
        let r = s.execute("layout.documentSetup", &json!({})).unwrap();
        assert_eq!((r["margins"]["top"].clone(), r["bleed"][0].clone()), (json!(36.0), json!(0.0)));
        for bad in [
            json!({"width": 0}),
            json!({"height": -5}),
            json!({"width": 1e9}),
            json!({"width": "wide"}),
            json!({"margins": -1}),
            json!({"margins": {"top": 1}}),
        ] {
            assert!(s.execute("layout.documentSetup", &bad).is_err(), "{bad}");
        }
        assert_eq!(s.execute("layout.documentSetup", &json!({})).unwrap()["width"], 612.0, "refused values change nothing");
    }

    use serde_json::json;

    #[test]
    fn numbering_queries_and_refused_changes_preserve_history_and_sections() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages": 2})).unwrap();
        s.execute(
            "layout.section",
            &json!({"page": 2, "startNumber": 4, "style": "upperRoman", "prefix": "A-", "includePrefix": true, "marker": "Appendix"}),
        )
        .unwrap();
        s.execute("layout.section", &json!({"page": 2, "prefix": "తెలుగు"})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        assert_eq!(d.page_name(1), "తెలుగుIV");
        let history = s.doc().unwrap().history.undo.len();
        let revision = s.doc().unwrap().revision;
        s.execute("layout.chapterNumbering", &json!({})).unwrap();
        for params in [
            json!({"page": 2, "style": "symbols"}),
            json!({"page": 2, "startNumber": u64::MAX}),
            json!({"page": 2, "prefix": "తెలుగుతెలుగుతెలుగు"}),
            json!({"page": u64::MAX}),
        ] {
            assert!(s.execute("layout.section", &params).is_err());
        }
        for params in [json!(null), json!([]), json!({"start": u64::MAX}), json!({"style": "arabicFourDigits", "source": "bad"})] {
            assert!(s.execute("layout.chapterNumbering", &params).is_err());
        }
        assert!(std::sync::Arc::ptr_eq(&d, &s.doc().unwrap().doc));
        assert_eq!(s.doc().unwrap().revision, revision);
        assert_eq!(s.doc().unwrap().history.undo.len(), history);
    }

    #[test]
    fn chapter_numbering_sets_style_and_start() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("layout.chapterNumbering", &json!({})).unwrap();
        assert_eq!(r, json!({"chapterNumber": 1, "label": "1", "style": "arabic", "source": "automatic", "book": null}));
        let r = s.execute("layout.chapterNumbering", &json!({"start": 4, "style": "upperRoman"})).unwrap();
        assert_eq!((&r["label"], &r["source"]), (&json!("IV"), &json!("userDefined")), "a start number means Start Chapter Numbering at");
        s.execute("variables.define", &json!({"name": "Chapter", "type": "chapterNumber"})).unwrap();
        let d = &s.doc().unwrap().doc;
        let chapter = d.variable("Chapter").unwrap();
        assert_eq!(d.variable_value(chapter, Some(0)).as_deref(), Some("IV"), "the Chapter Number variable uses the style");
        for bad in [json!({"style": "symbols"}), json!({"start": 0}), json!({"start": 100_000}), json!({"source": "nextBook"})] {
            assert!(s.execute("layout.chapterNumbering", &bad).is_err(), "{bad}");
        }
        s.execute("layout.chapterNumbering", &json!({"source": "sameAsPrevious"})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("layout.chapterNumbering", &json!({})).unwrap()["source"], "userDefined", "undoable");
    }

    #[test]
    fn document_setup_pages_start_bleed_slug() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages": 2})).unwrap();
        let r = s.execute("layout.documentSetup", &json!({})).unwrap();
        assert_eq!(r["pages"], 2);
        assert_eq!(r["startPage"], 1);
        let r = s.execute("layout.documentSetup", &json!({"pages": 5, "startPage": 2, "bleed": 9, "slug": [0, 18, 0, 0], "intent": "web"})).unwrap();
        assert_eq!(r["pages"], 5);
        assert_eq!(r["startPage"], 2);
        assert_eq!(r["bleed"], json!([9.0, 9.0, 9.0, 9.0]));
        assert_eq!(r["slug"], json!([0.0, 18.0, 0.0, 0.0]));
        assert_eq!(r["intent"], "web");
        let d = &s.doc().unwrap().doc;
        assert_eq!(d.page_name(0), "2");
        assert_eq!(d.page(0).unwrap().side, pagenor_doc::PageSide::Left);
        assert_eq!(d.spreads[0].pages.len(), 2, "pages 2–3 form the first spread");
        let r = s.execute("layout.documentSetup", &json!({"pages": 3})).unwrap();
        assert_eq!(r["pages"], 3);
        s.doc().unwrap().doc.check().unwrap();
    }

    #[test]
    fn right_to_left_binding_reverses_spreads() {
        use pagenor_doc::PageSide::{Left, Right};
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages": 4})).unwrap();
        // A frame on page 2 stays on page 2.
        let w = s.doc().unwrap().doc.settings.page_width;
        let f = s.execute("frame.create", &json!({"rect": [w + 72.0, 72, w + 200.0, 200], "content": "text", "text": "two"})).unwrap();
        let r = s.execute("layout.documentSetup", &json!({"binding": "rightToLeft"})).unwrap();
        assert_eq!(r["binding"], "rightToLeft");
        let d = &s.doc().unwrap().doc;
        let shape: Vec<Vec<(pagenor_doc::PageSide, f64)>> = d.spreads.iter().map(|sp| sp.pages.iter().map(|p| (p.side, p.x)).collect()).collect();
        // Page 1 alone on the left; pages 2–3 with 2 on the right; page 4 alone on the right.
        assert_eq!(shape, vec![vec![(Left, 0.0)], vec![(Right, w), (Left, 0.0)], vec![(Right, 0.0)]]);
        let (si, _) = d.page_loc(1).unwrap();
        assert_eq!(si, 1);
        let it = d.item(pagenor_doc::ItemId(f["id"].as_u64().unwrap())).unwrap();
        assert_eq!(d.spreads[si].page_at_x(it.bounds().center().x), Some(0), "the frame is still on page 2");
        assert!(it.bounds().x0 >= w, "page 2 is the right page now");
        d.check().unwrap();
        // And back.
        s.execute("layout.documentSetup", &json!({"binding": "leftToRight"})).unwrap();
        let d = &s.doc().unwrap().doc;
        assert_eq!(d.spreads[1].pages.iter().map(|p| (p.side, p.x)).collect::<Vec<_>>(), vec![(Left, 0.0), (Right, w)]);
    }

    /// Bound right to left, a parent spread lists its right page first; each document page still
    /// shows the parent page on its own side, at its own position, also after an IDML round trip.
    #[test]
    fn right_to_left_binding_shows_the_parent_page_of_the_same_side() {
        use pagenor_doc::PageSide::{Left, Right};
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages": 4})).unwrap();
        s.execute("layout.documentSetup", &json!({"binding": "rightToLeft"})).unwrap();
        let w = s.doc().unwrap().doc.settings.page_width;
        let parent = json!({"kind": "parent", "index": 0});
        for (rect, text) in [(json!([72, 36, 200, 60]), "left head"), (json!([w + 72.0, 36, w + 200.0, 60]), "right head")] {
            s.execute("frame.create", &json!({"spread": parent, "rect": rect, "content": "text", "text": text})).unwrap();
        }
        let d = s.doc().unwrap().doc.clone();
        assert_eq!(d.parents[0].pages.iter().map(|p| (p.side, p.x)).collect::<Vec<_>>(), vec![(Right, w), (Left, 0.0)]);
        let docs = [(*d).clone(), pagenor_idml::import_idml(&pagenor_idml::export_idml(&d)).unwrap()];
        for d in docs {
            let mut s = crate::Session::new();
            s.add_document(crate::DocState::new(d, None));
            for (page, side, text) in [(0, Left, "left head"), (1, Right, "right head"), (2, Left, "left head"), (3, Right, "right head")] {
                let r = s.execute("layout.overrideParentItems", &json!({"page": page})).unwrap();
                let d = &s.doc().unwrap().doc;
                let ids = r["ids"].as_array().unwrap();
                assert_eq!(ids.len(), 1, "page {}", page + 1);
                let it = d.item(pagenor_doc::ItemId(ids[0].as_u64().unwrap())).unwrap();
                let story = d.story(it.text_frame().unwrap().story).unwrap();
                assert_eq!((d.page(page).unwrap().side, story.text.trim_end()), (side, text), "page {}", page + 1);
                assert_eq!(d.page_of_item(it.id), Some(page), "page {}", page + 1);
            }
        }
    }

    /// Multi-column frames filled the left column first in a right-to-left document (#100):
    /// stories made in a right-to-left-bound document start their columns on the right.
    #[test]
    fn new_stories_follow_the_binding_direction() {
        use pagenor_doc::TextDirection::{LeftToRight, RightToLeft};
        let text = (1..=12).map(|i| format!("الفقرة {i}")).collect::<Vec<_>>().join("\n");
        for (binding, expected) in [("rightToLeft", RightToLeft), ("leftToRight", LeftToRight)] {
            let mut s = crate::Session::new();
            s.execute("file.new", &json!({"preset": "A4", "pages": 1})).unwrap();
            s.execute("layout.documentSetup", &json!({"binding": binding})).unwrap();
            let f = s.execute("frame.create", &json!({"rect": [40, 170, 555, 260], "content": "text", "text": text})).unwrap();
            s.execute("object.textFrameOptions", &json!({"ids": [f["id"]], "columns": 2, "gutter": 20})).unwrap();
            let sid = pagenor_doc::StoryId(f["story"].as_u64().unwrap());
            let st = s.doc().unwrap();
            assert_eq!(st.doc.story(sid).unwrap().direction, expected, "{binding}");
            let cs = s.cache.get(&st.doc, sid, None);
            let fr = &cs.frames[0];
            let (first, last) = (fr.lines.first().unwrap(), fr.lines.last().unwrap());
            assert!(fr.columns.len() == 2 && first.x0 != last.x0, "the text fills both columns: {:?}", fr.columns);
            assert_eq!(first.x0 > last.x0, expected == RightToLeft, "{binding}: the first line is in the first column");
            // An empty frame given text content starts a story too.
            let g = s.execute("frame.create", &json!({"rect": [40, 400, 555, 500]})).unwrap();
            s.execute("object.content", &json!({"ids": [g["id"]], "type": "text"})).unwrap();
            let d = &s.doc().unwrap().doc;
            let tf = d.item(pagenor_doc::ItemId(g["id"].as_u64().unwrap())).unwrap().text_frame().unwrap().story;
            assert_eq!(d.story(tf).unwrap().direction, expected, "{binding}: object.content");
        }
    }
}

#[cfg(test)]
mod layer_tests {
    use serde_json::json;

    #[test]
    fn layer_move_reorders_and_rejects_bad_input() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let l1 = s.doc().unwrap().doc.layers[0].id.0;
        let l2 = s.execute("layer.new", &json!({})).unwrap()["id"].as_u64().unwrap();
        let order = |s: &crate::Session| s.doc().unwrap().doc.layers.iter().map(|l| l.id.0).collect::<Vec<_>>();
        assert_eq!(order(&s), [l2, l1]);
        for bad in [json!({"id": l1, "to": 2}), json!({"id": 999, "to": 0}), json!({"id": l1}), json!({"to": 0})] {
            assert!(s.execute("layer.move", &bad).is_err(), "{bad}");
            assert_eq!(order(&s), [l2, l1]);
        }
        s.execute("layer.move", &json!({"id": l1, "to": 0})).unwrap();
        assert_eq!(order(&s), [l1, l2]);
    }

    #[test]
    fn merge_delete_unused_hide_and_lock_others() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let l1 = s.doc().unwrap().doc.layers[0].id.0;
        let l2 = s.execute("layer.new", &json!({"name": "Art"})).unwrap()["id"].as_u64().unwrap();
        let l3 = s.execute("layer.new", &json!({"name": "Empty"})).unwrap()["id"].as_u64().unwrap();
        s.execute("layer.activate", &json!({"id": l2})).unwrap();
        let f = s.execute("frame.create", &json!({"rect": [0, 0, 10, 10]})).unwrap()["id"].as_u64().unwrap();
        s.execute("layer.others", &json!({"id": l2, "hide": true, "lock": true})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        assert!(d.layers.iter().all(|l| (l.id.0 == l2) == l.visible && (l.id.0 != l2) == l.locked));
        s.execute("layer.others", &json!({"id": l2, "show": true, "unlock": true})).unwrap();
        assert!(s.doc().unwrap().doc.layers.iter().all(|l| l.visible && !l.locked));
        let r = s.execute("layer.deleteUnused", &json!({})).unwrap();
        assert_eq!(r["deleted"], 2, "the empty default layer and Empty");
        let _ = (l1, l3);
        let l4 = s.execute("layer.new", &json!({"name": "Into"})).unwrap()["id"].as_u64().unwrap();
        s.execute("layer.merge", &json!({"ids": [l4, l2]})).unwrap();
        let d = &s.doc().unwrap().doc;
        assert_eq!(d.layers.len(), 1);
        assert_eq!(d.item(pagenor_doc::ItemId(f)).unwrap().layer.0, l4);
    }
}

#[cfg(test)]
mod page_size_tests {
    use serde_json::json;

    #[test]
    fn page_size_per_page_keeps_objects_on_their_page() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages": 3})).unwrap();
        // Page 3 is the right page of spread 2 (pages 2–3); an object on it.
        let d = s.doc().unwrap().doc.clone();
        let (si, pi) = d.page_loc(2).unwrap();
        let x0 = d.spreads[si].pages[pi].x;
        let id = s.execute("frame.create", &json!({"spread": si, "rect": [x0 + 100.0, 100, x0 + 200.0, 200]})).unwrap()["id"].as_u64().unwrap();
        s.execute("layout.pageSize", &json!({"pages": [2], "width": 300, "height": 500})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        let left = &d.spreads[si].pages[0];
        assert_eq!((left.width, left.height), (300.0, 500.0));
        assert_eq!(d.spreads[si].pages[1].x, x0, "the spine stays");
        let it = d.item(pagenor_doc::ItemId(id)).unwrap();
        assert_eq!(it.bounds().x0, x0 + 100.0);
        assert_eq!(d.page_of_item(it.id), Some(2));
        s.execute("layout.pageSize", &json!({"pages": [3], "preset": "A4"})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        assert!((d.spreads[si].pages[1].width - 595.276).abs() < 0.01);
        assert!(s.execute("layout.pageSize", &json!({"pages": [9], "width": 100})).is_err());
    }
}

#[cfg(test)]
mod spread_tests {
    use serde_json::json;

    #[test]
    fn three_page_spread_survives_page_inserts() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages": 5})).unwrap();
        // [1] [2 3] [4 5]: page 4 joins spread 1 → [1] [2 3 4] [5].
        let d = s.doc().unwrap().doc.clone();
        let (si, pi) = d.page_loc(3).unwrap();
        let x = d.spreads[si].pages[pi].x;
        let id = s.execute("frame.create", &json!({"spread": si, "rect": [x + 50.0, 50, x + 150.0, 150]})).unwrap()["id"].as_u64().unwrap();
        s.execute("layout.pages.toSpread", &json!({"page": 4, "spread": 1})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        assert_eq!(d.spreads[1].pages.len(), 3);
        assert!(!d.spreads[1].allow_shuffle);
        assert_eq!(d.page_of_item(pagenor_doc::ItemId(id)), Some(3), "the object went with its page");
        // Adding a page at the start reshuffles the others but keeps the 3-page spread.
        s.execute("layout.pages.insert", &json!({"after": 0, "count": 1})).unwrap();
        let d = s.doc().unwrap().doc.clone();
        assert!(d.spreads.iter().any(|sp| sp.pages.len() == 3 && !sp.allow_shuffle));
        assert_eq!(d.page_count(), 6);
        d.check().unwrap();
    }
}

#[cfg(test)]
mod page_numbering_view_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn section_start_numbers_are_bounded() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 2})).unwrap();
        let before = s.doc().unwrap().doc.clone();
        for n in [json!(0), json!(100_000), json!(u32::MAX), json!(u64::from(u32::MAX) + 2), json!(-1), json!(2.5), json!("7")] {
            let e = s.execute("layout.section", &json!({"page": 1, "startNumber": n})).unwrap_err().to_string();
            assert!(e.contains("startNumber"), "{n}: {e}");
            assert!(s.execute("layout.documentSetup", &json!({"startPage": n, "width": 400})).is_err(), "{n}");
            assert!(std::sync::Arc::ptr_eq(&before, &s.doc().unwrap().doc));
            assert!(s.doc().unwrap().history.undo.is_empty());
        }
        assert_eq!((0..2).map(|i| s.page_label(i)).collect::<Vec<_>>(), ["1", "2"]);
        let r = s.execute("layout.section", &json!({"page": 1, "startNumber": 99_999})).unwrap();
        assert_eq!(r["names"], json!(["99999", "100000"]));
    }

    #[test]
    fn section_and_absolute_page_numbering_view() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 4})).unwrap();
        s.execute("layout.section", &json!({"page": 1, "startNumber": 1, "style": "lowerRoman"})).unwrap();
        s.execute("layout.section", &json!({"page": 3, "startNumber": 1})).unwrap();
        assert_eq!((0..4).map(|i| s.page_label(i)).collect::<Vec<_>>(), ["i", "ii", "1", "2"]);
        assert_eq!(s.resolve_page("ii"), Some(1));
        assert_eq!(s.resolve_page("1"), Some(2), "section name first");
        assert_eq!(s.resolve_page("+1"), Some(0), "+n is a position");
        s.execute("prefs.set", &json!({"absolutePageNumbers": true})).unwrap();
        assert_eq!((0..4).map(|i| s.page_label(i)).collect::<Vec<_>>(), ["1", "2", "3", "4"]);
        assert_eq!(s.resolve_page("1"), Some(0));
        assert_eq!(s.resolve_page("9"), None);
    }

    #[test]
    fn section_prefixes_are_short_and_avoid_plus_and_comma() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages": 2})).unwrap();
        for prefix in ["A-", "Appendix", "§ 1"] {
            s.execute("layout.section", &json!({"page": 2, "prefix": prefix})).unwrap();
        }
        for prefix in ["Appendix1", "A+", "1,2"] {
            assert!(s.execute("layout.section", &json!({"page": 2, "prefix": prefix})).is_err(), "{prefix}");
        }
        assert!(s.execute("layout.section", &json!({"page": 2, "style": "symbols"})).is_err());
        assert_eq!(s.doc().unwrap().doc.sections.iter().find(|x| x.start == 1).unwrap().prefix, "§ 1", "a refused prefix changes nothing");
    }
}

#[cfg(test)]
mod adjust_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn adjust_layout_follows_the_new_page_size_and_margins() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 1, "facingPages": false})).unwrap();
        // Letter, 36 pt margins: a frame filling the left half of the margin box.
        let id = s.execute("frame.create", &json!({"rect": [36, 36, 306, 756]})).unwrap()["id"].as_u64().unwrap();
        s.execute("layout.documentSetup", &json!({"width": 1224, "adjustLayout": true})).unwrap();
        let b = s.doc().unwrap().doc.item(pagenor_doc::ItemId(id)).unwrap().bounds();
        assert!((b.x0 - 36.0).abs() < 1e-6 && (b.x1 - 612.0).abs() < 1e-6, "half of the wider margin box: {b:?}");
        s.execute("layout.marginsAndColumns", &json!({"margins": 72, "adjustLayout": true})).unwrap();
        let b = s.doc().unwrap().doc.item(pagenor_doc::ItemId(id)).unwrap().bounds();
        assert!((b.x0 - 72.0).abs() < 1e-6 && (b.y0 - 72.0).abs() < 1e-6 && (b.y1 - 720.0).abs() < 1e-6, "{b:?}");
        // Without the option objects stay put.
        s.execute("layout.marginsAndColumns", &json!({"margins": 36})).unwrap();
        let b2 = s.doc().unwrap().doc.item(pagenor_doc::ItemId(id)).unwrap().bounds();
        assert_eq!(b, b2);
    }
}

#[cfg(test)]
mod layer_options_tests {
    use serde_json::json;

    #[test]
    fn layer_set_sets_every_field_and_rejects_bad_names() {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let first = s.doc().unwrap().doc.layers[0].id.0;
        let id = s.execute("layer.new", &json!({"name": "Art"})).unwrap()["id"].as_u64().unwrap();
        let all = json!({"id": id, "name": "  Artwork ", "color": "Gold", "visible": false, "locked": true, "printable": false,
            "showGuides": false, "suppressWrapWhenHidden": true});
        s.execute("layer.set", &all).unwrap();
        let l = s.doc().unwrap().doc.layer(pagenor_doc::LayerId(id)).cloned().unwrap();
        assert_eq!(l.name, "Artwork");
        assert_eq!(l.color, [255, 153, 0]);
        assert!(!l.visible && l.locked && !l.printable && !l.show_guides && l.suppress_wrap_when_hidden);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.layer(pagenor_doc::LayerId(id)).unwrap().name, "Art", "one undo step");
        let first_name = s.doc().unwrap().doc.layers.iter().find(|l| l.id.0 == first).unwrap().name.clone();
        let before = s.doc().unwrap().doc.layers.clone();
        for p in [
            json!({"id": id, "name": ""}),
            json!({"id": id, "name": "   "}),
            json!({"id": id, "name": first_name}),
            json!({"id": id, "name": "Fine", "color": "Plaid"}),
            json!({"id": id, "color": [300, 0, 0]}),
            json!({"id": id, "visible": "yes"}),
            json!({"id": 999_999, "name": "Ghost"}),
        ] {
            assert!(s.execute("layer.set", &p).is_err(), "{p}");
        }
        assert_eq!(s.doc().unwrap().doc.layers, before);
        // Keeping its own name is fine.
        s.execute("layer.set", &json!({"id": id, "name": "Art", "color": [1, 2, 3]})).unwrap();
    }
}

#[cfg(test)]
mod insert_count_tests {
    use serde_json::json;

    use crate::Session;

    /// A count that is given but is not a number of pages used to insert one page anyway:
    /// `{"count": 0}` added a page, `-1` and `1.5` added one each, and `10000` was quietly capped
    /// to 9999. A position past the last page appends, which is deliberate.
    #[test]
    fn a_page_count_insert_pages_cannot_mean_is_refused() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 2, "facingPages": false})).unwrap();
        let total = |s: &mut Session| s.execute("layout.pages.insert", &json!({"count": 1})).unwrap()["total"].as_u64().unwrap();
        assert_eq!(total(&mut s), 3, "one page added");

        for params in [json!({"count": 0}), json!({"count": -1}), json!({"count": 1.5}), json!({"count": 10000}), json!({"count": "two"})] {
            let e = s.execute("layout.pages.insert", &params).expect_err("refused").to_string();
            assert!(e.contains("1 to 9999 pages"), "{params}: {e}");
        }
        // Nothing was inserted by any of those.
        assert_eq!(s.doc().unwrap().doc.page_count(), 3);
        // A position past the last page still appends, which `insert_pages_bounds.rs` pins.
        let r = s.execute("layout.pages.insert", &json!({"after": 99})).unwrap();
        assert_eq!((r["pages"].as_u64(), r["total"].as_u64()), (Some(1), Some(4)));
        // The positions it does have still work: after the first page of three.
        let r = s.execute("layout.pages.insert", &json!({"count": 2, "after": 0})).unwrap();
        assert_eq!((r["pages"].as_u64(), r["total"].as_u64()), (Some(2), Some(6)));
    }
}

#[cfg(test)]
mod insert_placement_tests {
    use super::*;
    #[test]
    fn pages_go_in_before_a_page_or_at_the_start() {
        let mut s = Session::new();
        // Facing: [1] [2 3].
        s.execute("file.new", &json!({"pages": 3})).unwrap();
        let b = s.execute("layout.parents.new", &json!({"prefix": "B"})).unwrap()["id"].as_u64().unwrap();
        let ids = |s: &Session| -> Vec<u64> {
            let d = &s.doc().unwrap().doc;
            (0..d.page_count()).map(|i| d.page(i).unwrap().id.0).collect()
        };
        let parent = |s: &Session, i: usize| s.doc().unwrap().doc.page(i).unwrap().parent.map(|p| p.0);
        let old = ids(&s);
        s.execute("layout.pages.insert", &json!({"before": 0, "parent": "B"})).unwrap();
        let now = ids(&s);
        assert_eq!(now.len(), 4);
        assert_eq!(now[1..], old[..], "the old pages follow the new first page");
        assert_eq!(parent(&s, 0), Some(b));
        // Before page 4 (index 3, the old page 3): two pages without a parent.
        s.execute("layout.pages.insert", &json!({"before": 3, "count": 2, "parent": null})).unwrap();
        let then = ids(&s);
        assert_eq!(then.len(), 6);
        assert_eq!(then[..3], now[..3]);
        assert_eq!(then[5], old[2]);
        assert_eq!((parent(&s, 3), parent(&s, 4)), (None, None));
        // Refused without a change or an undo step: both placements, even one of them null, and a
        // placement that isn't a page index.
        let undo = s.doc().unwrap().history.undo.len();
        for bad in [
            json!({"after": 0, "before": 1}),
            json!({"after": 0, "before": null}),
            json!({"after": null, "before": 1}),
            json!({"before": -1}),
            json!({"before": "0"}),
            json!({"before": null}),
            json!({"after": 1.5}),
            json!({"before": 6}),
            json!({"before": 99}),
        ] {
            assert!(s.execute("layout.pages.insert", &bad).is_err(), "{bad}");
            assert_eq!(s.doc().unwrap().history.undo.len(), undo, "{bad}");
            assert_eq!(ids(&s), then, "{bad}");
        }
    }
}

#[cfg(test)]
#[path = "parent_delete_tests.rs"]
mod parent_delete_tests;

#[cfg(test)]
mod stable_master_tests {
    use super::*;
    #[test]
    fn insert_uses_chosen_default_and_refuses_missing_or_ambiguous_masters_atomically() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages":3})).unwrap();
        let b = s.execute("layout.parents.new", &json!({"prefix":"B","name":"Book","applyAll":true})).unwrap()["id"].as_u64().unwrap();
        s.execute("layout.pages.insert", &json!({"before":0})).unwrap();
        assert_eq!(s.doc().unwrap().doc.page(0).unwrap().parent, Some(SpreadId(b)));
        let before = s.doc().unwrap().doc.clone();
        let undo = s.doc().unwrap().history.undo.len();
        for parent in [json!(999999), json!("Missing"), json!({}), json!(true)] {
            assert!(s.execute("layout.pages.insert", &json!({"parent":parent})).is_err());
            assert_eq!(s.doc().unwrap().doc, before);
            assert_eq!(s.doc().unwrap().history.undo.len(), undo);
        }
        s.edit(|d, _| {
            std::sync::Arc::make_mut(&mut d.parents[0]).parent.as_mut().unwrap().prefix = "B".into();
            Ok(())
        })
        .unwrap();
        let before = s.doc().unwrap().doc.clone();
        let undo = s.doc().unwrap().history.undo.len();
        assert!(s.execute("layout.pages.insert", &json!({"parent":"B"})).unwrap_err().to_string().contains("ambiguous"));
        assert_eq!(s.doc().unwrap().doc, before);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo);
        s.execute("layout.pages.insert", &json!({"before":0,"parent":b})).unwrap();
        assert_eq!(s.doc().unwrap().doc.page(0).unwrap().parent, Some(SpreadId(b)));
        let after = s.doc().unwrap().doc.clone();
        s.execute("edit.undo", &Value::Null).unwrap();
        assert_eq!(s.doc().unwrap().doc, before);
        s.execute("edit.redo", &Value::Null).unwrap();
        assert_eq!(s.doc().unwrap().doc, after);
        after.check().unwrap();
    }
    #[test]
    fn deleting_master_preserves_other_default_and_undo_restores_deleted_default() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages":4})).unwrap();
        let a = s.doc().unwrap().doc.parents[0].id;
        let b = SpreadId(s.execute("layout.parents.new", &json!({"prefix":"B","applyAll":true})).unwrap()["id"].as_u64().unwrap());
        assert_eq!(s.doc().unwrap().doc.settings.default_parent, Some(b));
        s.execute("layout.parents.delete", &json!({"id":a.0})).unwrap();
        assert_eq!(s.doc().unwrap().doc.settings.default_parent, Some(b));
        s.execute("layout.parents.delete", &json!({"id":b.0})).unwrap();
        assert_eq!(s.doc().unwrap().doc.settings.default_parent, None);
        s.execute("edit.undo", &Value::Null).unwrap();
        assert_eq!(s.doc().unwrap().doc.settings.default_parent, Some(b));
        s.doc().unwrap().doc.check().unwrap();
    }
}

/// Duplicate one layer atomically, keeping the copied stories threaded together.
fn duplicate_layer(s: &mut Session, p: &Value) -> Result<Value> {
    use pagenor_doc::{HyperlinkSource, Item, ItemId, SpreadRef, StoryId};
    use std::collections::HashMap;
    use std::sync::Arc;
    fn map_ids(a: &Item, b: &Item, out: &mut HashMap<ItemId, ItemId>) {
        out.insert(a.id, b.id);
        for (a, b) in a.children().iter().zip(b.children()) {
            map_ids(a, b, out);
        }
    }
    fn map_story_ids(a: &pagenor_doc::Story, b: &pagenor_doc::Story, out: &mut HashMap<ItemId, ItemId>, depth: usize) {
        if depth >= 64 {
            return;
        }
        for (a, b) in a.objects.iter().zip(&b.objects) {
            map_ids(&a.item, &b.item, out);
        }
        for (a, b) in a.tables.values().zip(b.tables.values()) {
            for (a, b) in a.cells.iter().zip(&b.cells) {
                map_story_ids(&a.text, &b.text, out, depth + 1);
            }
        }
        for (a, b) in a.notes.iter().zip(&b.notes).chain(a.endnotes.iter().zip(&b.endnotes)) {
            map_story_ids(&a.text, &b.text, out, depth + 1);
        }
    }
    fn move_item(it: &mut Item, layer: LayerId, ids: &HashMap<ItemId, ItemId>) {
        it.layer = layer;
        it.overrides = it.overrides.and_then(|id| ids.get(&id).copied());
        if let Some(caption) = &mut it.live_caption
            && let Some(id) = ids.get(&caption.source)
        {
            caption.source = *id;
        }
        for child in it.children_mut().into_iter().flatten() {
            move_item(Arc::make_mut(child), layer, ids);
        }
    }
    let id = LayerId(p.get("id").and_then(Value::as_u64).ok_or_else(|| bad("layer.duplicate", "missing id"))?);
    let new = s.edit(|d, _| {
        let index = d.layers.iter().position(|l| l.id == id).ok_or_else(|| bad("layer.duplicate", "no such layer"))?;
        let source = d.clone();
        let mut layer = d.layers.get(index).cloned().ok_or_else(|| bad("layer.duplicate", "no such layer"))?;
        let new = LayerId(d.alloc());
        layer.id = new;
        let base = format!("{} copy", layer.name);
        layer.name = base.clone();
        for number in 2..=d.layers.len().saturating_add(2) {
            if !d.layers.iter().any(|l| l.name.eq_ignore_ascii_case(&layer.name)) {
                break;
            }
            layer.name = format!("{base} {number}");
        }
        d.layers.insert(index, layer);
        let mut stories: HashMap<StoryId, StoryId> = HashMap::new();
        let mut ids = HashMap::new();
        let mut copies = Vec::new();
        for spread in (0..source.parents.len()).map(SpreadRef::Parent).chain((0..source.spreads.len()).map(SpreadRef::Doc)) {
            let Some(sp) = source.spread(spread) else { continue };
            for item in sp.items.iter().filter(|item| item.layer == id) {
                let mut copy = Item::clone(item);
                if !super::object::renumber(d, &source, &mut copy, &mut stories) {
                    return Err(bad("layer.duplicate", "objects nest too deeply to copy"));
                }
                map_ids(item, &copy, &mut ids);
                copies.push((spread, copy));
            }
        }
        // Anchored objects and their text frames were copied by the common renumber routine.
        for (old, new_story) in &stories {
            if let (Some(a), Some(b)) = (source.story(*old), d.story(*new_story)) {
                map_story_ids(a, b, &mut ids, 0);
            }
        }
        for (spread, mut item) in copies {
            move_item(&mut item, new, &ids);
            d.insert_item(spread, item, None)?;
        }
        for (old, new_story) in &stories {
            if let Some(story) = d.story_mut(*new_story) {
                story.frames = source.story(*old).map(|st| st.frames.iter().filter_map(|id| ids.get(id).copied()).collect()).unwrap_or_default();
                if let Some((linked, revision)) = story.link {
                    story.link = Some((stories.get(&linked).copied().unwrap_or(linked), revision));
                }
                story.for_each_text_mut(&mut |st| {
                    for object in &mut st.objects {
                        move_item(&mut Arc::make_mut(object).item, new, &ids);
                    }
                });
            }
        }
        for spread in d.spreads.iter_mut().chain(&mut d.parents) {
            let spread = Arc::make_mut(spread);
            for page in &mut spread.pages {
                let guides: Vec<_> = page
                    .guides
                    .iter()
                    .filter(|g| g.layer == Some(id))
                    .cloned()
                    .map(|mut g| {
                        g.layer = Some(new);
                        g
                    })
                    .collect();
                page.guides.extend(guides);
                let hidden: Vec<_> = page.overridden.iter().filter_map(|id| ids.get(id).copied()).collect();
                page.overridden.extend(hidden);
            }
        }
        for link in &source.hyperlinks {
            let target = match &link.source {
                HyperlinkSource::Item { id } => ids.get(id).map(|id| HyperlinkSource::Item { id: *id }),
                HyperlinkSource::Text { story, start, end } => {
                    stories.get(story).map(|id| HyperlinkSource::Text { story: *id, start: *start, end: *end })
                }
            };
            if let Some(target) = target {
                let mut link = link.clone();
                link.id = d.alloc();
                link.source = target;
                d.hyperlinks.push(link);
            }
        }
        Ok(new)
    })?;
    s.doc_mut()?.active_layer = new;
    Ok(json!({"id":new.0}))
}

fn parent_page_size(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "layout.parentPageSize";
    let parent = SpreadId(p.get("parent").and_then(Value::as_u64).ok_or_else(|| bad(ID, "give a master spread id"))?);
    let si = s.doc()?.doc.parent_index(parent).ok_or_else(|| bad(ID, "no such master spread"))?;
    let pi = p
        .get("page")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .filter(|i| s.doc().is_ok_and(|st| st.doc.parents.get(si).is_some_and(|sp| *i < sp.pages.len())))
        .ok_or_else(|| bad(ID, "no such master page"))?;
    let measure = |key: &str| {
        p.get(key)
            .map(|v| {
                v.as_f64().filter(|v| v.is_finite() && *v > 0.0 && *v <= 15552.0).ok_or_else(|| bad(ID, "size must be positive and at most 216 in"))
            })
            .transpose()
    };
    let (width, height) = (measure("width")?, measure("height")?);
    if width.is_none() && height.is_none() {
        return Err(bad(ID, "give width or height"));
    }
    let anchor = p.get("anchor").map(|v| v.as_u64().filter(|n| *n <= 8).ok_or_else(|| bad(ID, "anchor must be 0–8"))).transpose()?.unwrap_or(0);
    s.edit(|doc, _| {
        let target = pagenor_doc::SpreadRef::Parent(si);
        let old = doc.parents.get(si).and_then(|sp| sp.pages.get(pi)).ok_or_else(|| bad(ID, "master page disappeared"))?.bounds();
        let items: Vec<_> =
            doc.parents.get(si).into_iter().flat_map(|sp| &sp.items).filter(|it| old.contains(it.bounds().center())).map(|it| it.id).collect();
        resize_spread_page(doc, target, pi, width, height);
        let page = doc.parents.get(si).and_then(|sp| sp.pages.get(pi)).ok_or_else(|| bad(ID, "master page disappeared"))?;
        let shift =
            pagenor_geom::Vec2::new((page.width - old.width()) * (anchor % 3) as f64 / 2.0, (page.height - old.height()) * (anchor / 3) as f64 / 2.0);
        if shift.x != 0.0 || shift.y != 0.0 {
            for id in items {
                if let Some(item) = doc.item_mut(id) {
                    item.xf = pagenor_geom::Affine::translate(shift) * item.xf;
                }
            }
            if let Some(page) = doc.spread_mut(target).and_then(|sp| sp.pages.get_mut(pi)) {
                for guide in &mut page.guides {
                    guide.position += if guide.orientation == pagenor_doc::Orientation::Vertical { shift.x } else { shift.y };
                }
            }
        }
        doc.sync_parent_settings();
        Ok(json!({"parent":parent.0,"page":pi}))
    })
}

/// Keep the legacy omitted/0-based array API, and accept explicit 1-based UI ranges.
fn page_targets(command: &str, doc: &pagenor_doc::Document, value: Option<&Value>) -> Result<Vec<usize>> {
    let Some(Value::String(range)) = value else { return super::masters::document_pages(doc, value) };
    let range = range.trim();
    if range.is_empty() || (!range.eq_ignore_ascii_case("all") && range.split(',').any(|part| matches!(part.trim(), "" | "-"))) {
        return Err(bad(command, "enter a page range such as 1-5, 8, or all"));
    }
    let mut pages = pagenor_pdf::parse_page_range(range, doc.page_count()).map_err(|e| bad(command, e.to_string()))?;
    pages.sort_unstable();
    pages.dedup();
    if pages.is_empty() {
        return Err(bad(command, "the range contains no pages"));
    }
    Ok(pages)
}

#[cfg(test)]
mod master_range_tests {
    use serde_json::json;
    fn setup() -> crate::Session {
        let mut s = crate::Session::new();
        s.execute("file.new", &json!({"pages":6,"facingPages":true})).unwrap();
        s.execute("layout.parents.new", &json!({"prefix":"B","name":"Alternate"})).unwrap();
        s
    }
    fn parents(s: &crate::Session) -> Vec<Option<pagenor_doc::SpreadId>> {
        (0..6).map(|i| s.doc().unwrap().doc.page(i).unwrap().parent).collect()
    }
    #[test]
    fn master_ranges_apply_once_undo_and_keep_left_right_defaults() {
        let mut s = setup();
        let original = parents(&s);
        let default = s.doc().unwrap().doc.settings.default_parent;
        let b = s.doc().unwrap().doc.parents[1].id;
        let undo = s.doc().unwrap().history.undo.len();
        let r = s.execute("layout.pages.applyParent", &json!({"pages":"1-3, 5, 2-3","parent":"B"})).unwrap();
        assert_eq!(r["applied"], 4);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        let mut expected = original.clone();
        for i in [0, 1, 2, 4] {
            expected[i] = Some(b);
        }
        assert_eq!(parents(&s), expected);
        assert_eq!(s.doc().unwrap().doc.settings.default_parent, default);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(parents(&s), original);
        s.execute("layout.pages.applyParent", &json!({"pages":"5-","parent":"B"})).unwrap();
        assert_eq!(parents(&s)[4..], [Some(b); 2]);
        s.execute("layout.pages.applyParent", &json!({"pages":"-2","parent":null})).unwrap();
        assert_eq!(parents(&s)[..2], [None; 2]);
        s.execute("layout.pages.applyParent", &json!({"pages":"ALL","parent":null})).unwrap();
        assert_eq!(parents(&s), vec![None; 6]);
        s.execute("layout.pages.applyParent", &json!({"parent":"B","setDefault":true})).unwrap();
        assert_eq!(parents(&s), vec![Some(b); 6]);
        assert_eq!(s.doc().unwrap().doc.settings.default_parent, Some(b));
        s.execute("layout.pages.applyParent", &json!({"pages":[0,2,2],"parent":null})).unwrap();
        assert_eq!(parents(&s), [None, Some(b), None, Some(b), Some(b), Some(b)]);
    }
    #[test]
    fn malformed_master_ranges_and_partial_defaults_are_atomic() {
        let mut s = setup();
        let before = serde_json::to_value(&*s.doc().unwrap().doc).unwrap();
        let undo = s.doc().unwrap().history.undo.len();
        for pages in [
            json!(""),
            json!(" "),
            json!(","),
            json!("1,"),
            json!(",2"),
            json!("1,,3"),
            json!("-"),
            json!("1,-"),
            json!("0"),
            json!("4-2"),
            json!("1-2-3"),
            json!("abc"),
            json!("7"),
            json!("2-7"),
            json!("7-"),
            json!(true),
            json!(4),
            json!(null),
            json!({}),
            json!([0, 6]),
        ] {
            assert!(s.execute("layout.pages.applyParent", &json!({"pages":pages,"parent":"B"})).is_err(), "{pages}");
            assert_eq!(serde_json::to_value(&*s.doc().unwrap().doc).unwrap(), before, "{pages}");
            assert_eq!(s.doc().unwrap().history.undo.len(), undo);
        }
        assert!(s.execute("layout.pages.applyParent", &json!({"pages":"1-2","parent":"B","setDefault":true})).is_err());
        assert_eq!(serde_json::to_value(&*s.doc().unwrap().doc).unwrap(), before);
    }
}
