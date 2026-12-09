//! Window › Links: placed graphics with their status, effective resolution and uses; relink,
//! update, embed, go to.
//!
//! Every placed graphic keeps its bytes in the document; a linked graphic also remembers its
//! file. Its status compares that file with the copy in the document: missing, modified (the
//! file's bytes differ) or OK.

use std::sync::Arc;

use pagenor_doc::{AssetId, Content, Document, Item, ItemId, Selection};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_doc, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "links.list", "Links", [], None, "{} → [{asset, name, path, status: ok|modified|missing|embedded, pixels, colorMode (stored asset), pdfCrop (placed PDFs: the box shown), uses: [{id, page, ppi}]}]", has_doc, |s, _| {
            Ok(Value::Array(list(&s.doc()?.doc)))
        }),
        cmd!(query "links.info", "Link Information", [], None, "{asset} → {colorMode, iccProfile, metadataSource: storedAsset}; reads stored headers, not screen pixels or a changed external file", has_doc, |s, p| {
            let aid = asset_param(p, "links.info")?;
            let a = s.doc()?.doc.assets.get(&aid).ok_or_else(|| bad("links.info", "no such graphic"))?;
            let info = pagenor_images::color_info(&a.data);
            Ok(json!({"colorMode":info.mode,"iccProfile":info.profile,"metadataSource":"storedAsset"}))
        }),
        cmd!(query "links.details", "Link File Information", [], None, "{asset} → {name, path?, type: MIME, bytes, pixels?, pdfCrop?, colorMode, iccProfile, metadataSource: storedAsset}; describes the stored copy without reading an external file", has_doc, |s, p| {
            let aid = asset_param(p, "links.details")?;
            let a = s.doc()?.doc.assets.get(&aid).ok_or_else(|| bad("links.details", "no such graphic"))?;
            let info = pagenor_images::color_info(&a.data);
            Ok(json!({"name":a.name,"path":a.link,"type":a.mime,"bytes":a.data.len(),"pixels":a.pixels,"pdfCrop":if a.mime=="application/pdf"{Some(a.pdf_crop.name())}else{None},"colorMode":info.mode,"iccProfile":info.profile,"metadataSource":"storedAsset"}))
        }),
        cmd!(
            "links.relink",
            "Relink…",
            ["Window", "Links"],
            None,
            "{path, exactly one of asset | item} — asset relinks every placement; item relinks only that placed graphic. Keeps placement geometry and the selected PDF page (error if missing)",
            has_doc,
            relink
        ),
        cmd!(
            "links.relinkFolder",
            "Relink to Folder…",
            ["Window", "Links"],
            None,
            "{dir?: folder to look in (default: each link's own folder), extension?: e.g. \"tif\" (Relink File Extension), assets?: [ids], missingOnly?: bool (default true with `dir`)} → {relinked, notFound: [names]}",
            has_doc,
            relink_folder
        ),
        cmd!(
            "links.update",
            "Update Link",
            ["Window", "Links"],
            None,
            "{asset?} — reload modified links from their files (all when no asset)",
            has_doc,
            update
        ),
        cmd!("links.embed", "Embed Link", ["Window", "Links"], None, "{asset} — keep only the copy in the document", has_doc, |s, p| {
            let aid = asset_param(p, "links.embed")?;
            s.edit(|d, _| {
                let a = d.assets.get_mut(&aid).ok_or_else(|| bad("links.embed", "no such graphic"))?;
                Arc::make_mut(a).link = None;
                Ok(Value::Null)
            })
        }),
        cmd!(noundo "links.goTo", "Go To Link", ["Window", "Links"], None, "{exactly one of asset | item} — selects all placements of a source, or one placed graphic", has_doc, |s, p| {
            let selector=link_selector(p,"links.goTo")?;
            let st=s.doc_mut()?;
            let ids=match selector{LinkSelector::Asset(aid)=>uses(&st.doc,aid),LinkSelector::Item(id)=>{let it=st.doc.item(id).ok_or_else(||bad("links.goTo","no such item"))?;if it.graphic().is_none(){return Err(bad("links.goTo","item is not a placed graphic"));}vec![id]}};
            if ids.is_empty() {
                return Err(bad("links.goTo", "the graphic isn't placed"));
            }
            st.selection = Selection::items(ids.clone());
            st.revision += 1;
            Ok(json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
        }),
    ]
}

#[derive(Clone, Copy)]
enum LinkSelector {
    Asset(AssetId),
    Item(ItemId),
}
fn link_selector(p: &Value, cmd: &str) -> Result<LinkSelector> {
    let id = |key: &str| -> Result<Option<u64>> {
        match p.get(key) {
            None => Ok(None),
            Some(v) => v.as_u64().map(Some).ok_or_else(|| bad(cmd, format!("`{key}` must be an integer id"))),
        }
    };
    let (asset, item) = (id("asset")?, id("item")?);
    if p.get("story").is_some() {
        return Err(bad(cmd, "use the story-link commands for linked text; asset and item selectors are mutually exclusive"));
    }
    match (asset, item) {
        (Some(id), None) => Ok(LinkSelector::Asset(AssetId(id))),
        (None, Some(id)) => Ok(LinkSelector::Item(ItemId(id))),
        (None, None) => Err(bad(cmd, "give exactly one of `asset` or `item`")),
        _ => Err(bad(cmd, "`asset` and `item` are mutually exclusive")),
    }
}

fn asset_param(p: &Value, cmd: &str) -> Result<AssetId> {
    p.get("asset").and_then(Value::as_u64).map(AssetId).ok_or_else(|| bad(cmd, "missing asset"))
}

/// Frames (graphic content) showing an asset, top-level or in groups.
fn uses(d: &Document, aid: AssetId) -> Vec<ItemId> {
    let mut out = Vec::new();
    for sp in d.spreads.iter().chain(&d.parents) {
        for it in &sp.items {
            it.walk(&mut |i| {
                if let Content::Graphic(g) = &i.content
                    && g.asset == aid
                {
                    out.push(i.id);
                }
            });
        }
    }
    out
}

/// Link status of an asset.
pub fn status(a: &pagenor_doc::Asset) -> &'static str {
    let Some(path) = &a.link else { return "embedded" };
    #[cfg(not(target_arch = "wasm32"))]
    {
        match std::fs::metadata(path) {
            Err(_) => "missing",
            Ok(m) if m.len() != a.data.len() as u64 => "modified",
            // Same size: compare the bytes (cheap for the sizes involved, and exact).
            Ok(_) => match file_matches(path, &a.data) {
                Ok(true) => "ok",
                Ok(false) => "modified",
                Err(_) => "missing",
            },
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        "ok"
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn file_matches(path: &str, data: &[u8]) -> std::io::Result<bool> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut block = [0u8; 64 * 1024];
    for expected in data.chunks(block.len()) {
        file.read_exact(&mut block[..expected.len()])?;
        if &block[..expected.len()] != expected {
            return Ok(false);
        }
    }
    Ok(file.read(&mut block[..1])? == 0)
}

fn list(d: &Document) -> Vec<Value> {
    list_mode(d, &mut LinkListChecks::default(), false)
}

/// File status checks owned by one worker; byte identity prevents stale reuse after relinking.
#[derive(Default)]
pub struct LinkListChecks {
    graphics: std::collections::HashMap<String, (std::sync::Weak<Vec<u8>>, u64, std::time::SystemTime, &'static str)>,
}

pub fn preview_document_links(d: &Document, _cache: &pagenor_compose::Cache, _document: Option<&std::path::Path>) -> Vec<Value> {
    list_mode(d, &mut LinkListChecks::default(), true)
}
pub fn list_document_links(
    d: &Document,
    _cache: &pagenor_compose::Cache,
    _document: Option<&std::path::Path>,
    checks: &mut LinkListChecks,
) -> Vec<Value> {
    // Drop obsolete entries as documents are edited or links removed.
    checks.graphics.retain(|_, (data, ..)| data.strong_count() > 0);
    list_mode(d, checks, false)
}

fn cached_status(a: &pagenor_doc::Asset, checks: &mut LinkListChecks) -> &'static str {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = &a.link {
        let Ok(m) = std::fs::metadata(path) else { return "missing" };
        if m.len() != a.data.len() as u64 {
            return "modified";
        }
        let Ok(time) = m.modified() else { return status(a) };
        // Recent timestamps may conceal another same-size write within filesystem precision.
        let settled = time.elapsed().is_ok_and(|age| age > std::time::Duration::from_secs(2));
        if settled
            && let Some((bytes, size, at, status)) = checks.graphics.get(path)
            && *size == m.len()
            && *at == time
            && bytes.upgrade().is_some_and(|bytes| Arc::ptr_eq(&bytes, &a.data))
        {
            return status;
        }
        let result = status(a);
        if settled && result != "missing" {
            checks.graphics.insert(path.clone(), (Arc::downgrade(&a.data), m.len(), time, result));
        }
        return result;
    }
    let _ = checks;
    status(a)
}

fn list_mode(d: &Document, checks: &mut LinkListChecks, preview: bool) -> Vec<Value> {
    let used = d.used_assets();
    d.assets
        .values()
        .filter(|a| used.contains(&a.id))
        .map(|a| {
            let uses: Vec<Value> = uses(d, a.id)
                .into_iter()
                .map(|id| {
                    // Effective resolution: image pixels over the size it is shown at.
                    let ppi = (|| {
                        let loc = d.find(id)?;
                        let it = d.item_at(&loc)?;
                        let Content::Graphic(g) = &it.content else { return None };
                        // Vector (placed PDF or SVG): no effective resolution.
                        if a.mime == "application/pdf" || a.mime == "image/svg+xml" {
                            return None;
                        }
                        let (pw, _) = a.pixels?;
                        let xf = d.parent_xf(&loc) * it.xf * g.xf;
                        let shown_w = xf.transform_rect_bbox(pagenor_geom::Rect::new(0.0, 0.0, g.size.0, g.size.1)).width();
                        (shown_w > 0.0).then(|| (pw as f64 / (shown_w / 72.0)).round())
                    })();
                    let page = d.page_of_item(id).map(|p| d.page_name(p));
                    json!({"id": id.0, "page": page, "ppi": ppi})
                })
                .collect();
            let pdf_crop = (a.mime == "application/pdf").then(|| a.pdf_crop.name());
            json!({"asset": a.id.0, "name": a.name, "path": a.link, "status": if preview && a.link.is_some() { "checking" } else { cached_status(a, checks) }, "pixels": a.pixels, "colorMode": pagenor_images::color_mode(&a.data), "pdfCrop": pdf_crop, "uses": uses})
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn reload(path: &str) -> Result<(Vec<u8>, (u32, u32))> {
    let b = super::file::read_asset_file(path, super::file::MAX_ASSET_FILE_BYTES)?;
    let px = pagenor_render::image_size(&b).ok_or_else(|| bad("links", format!("{path}: unsupported or corrupt image")))?;
    Ok((b, px))
}

#[cfg(target_arch = "wasm32")]
fn reload(path: &str) -> Result<(Vec<u8>, (u32, u32))> {
    Err(bad("links", format!("{path}: files can't be read on the web")))
}

fn relinked_asset(a: &pagenor_doc::Asset, path: &str, update: bool) -> Result<Arc<pagenor_doc::Asset>> {
    let (bytes, px) = reload(path)?;
    let page = if pagenor_render::is_pdf(&bytes) { a.page } else { 0 };
    let px = if page > 0 {
        pagenor_render::pdf_page_size(&bytes, page as usize)
            .map(|(w, h)| (w.round().max(1.0) as u32, h.round().max(1.0) as u32))
            .ok_or_else(|| bad("links", format!("{path}: can't read PDF page {}", u64::from(page) + 1)))?
    } else {
        px
    };
    let mut a = a.clone();
    a.mime = pagenor_render::image_mime(&bytes).to_string();
    a.data = Arc::new(bytes);
    a.pixels = Some(px);
    a.page = page;
    a.name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string());
    a.link = Some(path.to_string());
    if !update || a.mime != "application/pdf" {
        a.pdf_recorded_box = None;
    }
    super::file::crop_pdf(&mut a);
    Ok(Arc::new(a))
}

fn relink(s: &mut Session, p: &Value) -> Result<Value> {
    let selector = link_selector(p, "links.relink")?;
    let path = str_param(p, "path").ok_or_else(|| bad("links.relink", "missing path"))?.to_string();

    if let LinkSelector::Item(iid) = selector {
        // Validate the target and source asset before reading or allocating anything. A failed
        // item check must leave both the asset map and the document id counter untouched.
        let (aid, only_use, fresh) = {
            let d = &s.doc()?.doc;
            let it = d.item(iid).ok_or_else(|| bad("links.relink", "no such item"))?;
            let g = it.graphic().ok_or_else(|| bad("links.relink", "item is not a placed graphic"))?;
            let a = d.assets.get(&g.asset).ok_or_else(|| bad("links.relink", "placed graphic refers to a missing asset"))?;
            let aid = g.asset;
            let only_use = d.asset_ref_count(aid) == Some(1);
            let fresh = relinked_asset(a, &path, false)?;
            (aid, only_use, fresh)
        };

        let r = s.edit(|d, _| {
            // Revalidate before mutating: a stale placement target must not allocate or add an asset.
            let current = d.item(iid).and_then(Item::graphic).map(|g| g.asset).ok_or_else(|| bad("links.relink", "item is not a placed graphic"))?;
            if current != aid {
                return Err(bad("links.relink", "placed graphic changed before relink"));
            }

            let name = fresh.name.clone();
            // Reuse an identical target already in the document. If this placement is the source
            // asset's only reference, keep its id stable instead of splitting it unnecessarily.
            let replacement_id = if let Some(existing) = pagenor_doc::find_same_asset(&d.assets, fresh.as_ref()) {
                existing
            } else if only_use {
                d.assets.insert(aid, fresh.clone());
                aid
            } else {
                let mut replacement = (*fresh).clone();
                replacement.id = AssetId(d.alloc());
                d.add_asset(replacement)
            };

            if replacement_id != aid {
                let it = d.item_mut(iid).ok_or_else(|| bad("links.relink", "no such item"))?;
                let Content::Graphic(g) = &mut it.content else {
                    return Err(bad("links.relink", "item is not a placed graphic"));
                };
                if g.asset != aid {
                    return Err(bad("links.relink", "placed graphic changed before relink"));
                }
                g.asset = replacement_id;

                // Repeated placement-only relinks must not accumulate unused intermediate assets.
                if !d.used_assets().contains(&aid) {
                    d.assets.remove(&aid);
                }
            }
            Ok(json!({"name": name, "warnings": [], "asset": replacement_id.0, "item": iid.0}))
        });
        return r;
    }

    let aid = match selector {
        LinkSelector::Asset(aid) => aid,
        LinkSelector::Item(_) => return Err(bad("links.relink", "unsupported selector")),
    };
    let a = s.doc()?.doc.assets.get(&aid).ok_or_else(|| bad("links.relink", "no such graphic"))?;
    // Build the replacement before the edit: a file that cannot be read leaves the document as it was.
    let fresh = relinked_asset(a, &path, false)?;
    s.edit(|d, _| {
        let name = fresh.name.clone();
        d.assets.insert(aid, fresh);
        Ok(json!({"name": name, "warnings": [], "asset": aid.0}))
    })
}

fn relink_folder(s: &mut Session, p: &Value) -> Result<Value> {
    let dir = str_param(p, "dir").map(std::path::PathBuf::from);
    let ext = str_param(p, "extension").map(|e| e.trim_start_matches('.').to_string());
    if ext.as_ref().is_some_and(|e| e.contains(['/', '\\', '\0'])) {
        return Err(bad("links.relinkFolder", "extension must not contain path separators or NUL"));
    }
    if dir.is_none() && ext.is_none() {
        return Err(bad("links.relinkFolder", "give `dir` and/or `extension`"));
    }
    let missing_only = p.get("missingOnly").and_then(Value::as_bool).unwrap_or(dir.is_some() && ext.is_none());
    let only: Option<Vec<u64>> = p.get("assets").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect());
    let d = &s.doc()?.doc;
    let mut todo: Vec<(AssetId, std::path::PathBuf)> = Vec::new();
    let mut not_found = Vec::new();
    for a in d.assets.values() {
        if only.as_ref().is_some_and(|o| !o.contains(&a.id.0)) || (missing_only && status(a) != "missing") {
            continue;
        }
        let old = std::path::PathBuf::from(a.link.clone().unwrap_or_else(|| a.name.clone()));
        let mut name = old.file_name().map(|n| n.to_os_string()).unwrap_or_else(|| a.name.clone().into());
        if let Some(e) = &ext {
            name = std::path::Path::new(&name).with_extension(e).into_os_string();
        }
        let folder = dir.clone().or_else(|| old.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        let cand = folder.join(&name);
        if cand.exists() {
            todo.push((a.id, cand));
        } else {
            not_found.push(name.to_string_lossy().to_string());
        }
    }
    // Load every replacement before committing any of them: a bad file must not leave an
    // unrecorded partial edit. Successful batches commit once and have one undo step.
    let mut fresh = Vec::new();
    let mut prepared_bytes = 0usize;
    for (aid, path) in todo {
        let a = d.assets.get(&aid).ok_or_else(|| bad("links.relinkFolder", "no such graphic"))?;
        let replacement = relinked_asset(a, &path.to_string_lossy(), false)?;
        prepared_bytes = prepared_bytes.saturating_add(replacement.data.len());
        if prepared_bytes > 512 * 1024 * 1024 {
            return Err(bad("links.relinkFolder", "replacement batch exceeds 512 MiB"));
        }
        fresh.push((aid, replacement));
    }
    let n = fresh.len();
    if n > 0 {
        s.edit(|d, _| {
            for (aid, a) in fresh {
                d.assets.insert(aid, a);
            }
            Ok(())
        })?;
    }
    Ok(json!({"relinked": n, "notFound": not_found}))
}

fn update(s: &mut Session, p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let mut fresh = Vec::new();
    let mut prepared_bytes = 0usize;
    for a in d.assets.values().filter(|a| p.get("asset").and_then(Value::as_u64).is_none_or(|x| x == a.id.0)).filter(|a| status(a) == "modified") {
        if let Some(path) = &a.link {
            let replacement = relinked_asset(a, path, true)?;
            prepared_bytes = prepared_bytes.saturating_add(replacement.data.len());
            if prepared_bytes > 512 * 1024 * 1024 {
                return Err(bad("links.update", "replacement batch exceeds 512 MiB"));
            }
            fresh.push((a.id, replacement));
        }
    }
    let n = fresh.len();
    if n == 0 {
        return Ok(json!({"updated": 0}));
    }
    s.edit(|d, _| {
        for (aid, a) in fresh {
            d.assets.insert(aid, a);
        }
        Ok(json!({"updated": n}))
    })
}

#[cfg(test)]
mod tests {

    #[test]
    fn relinking_a_page_placement_preserves_an_anchored_reference() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.png");
        let b = dir.path().join("b.png");
        std::fs::write(&a, png(10, 10)).unwrap();
        std::fs::write(&b, png(20, 10)).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let text = s.execute("frame.create", &json!({"rect":[72,72,400,400],"content":"text","text":"Before after"})).unwrap();
        let first = s.execute("file.place", &json!({"path":a.to_string_lossy()})).unwrap();
        let second = s.execute("file.place", &json!({"path":a.to_string_lossy(),"x":400})).unwrap();
        let original = AssetId(first["asset"].as_u64().unwrap());
        let anchor = ItemId(first["id"].as_u64().unwrap());
        s.execute("anchored.insert", &json!({"ids":[anchor.0],"story":text["story"],"pos":3})).unwrap();
        assert_eq!(s.doc().unwrap().doc.asset_ref_count(original), Some(2));
        s.execute("links.relink", &json!({"item":second["id"],"path":b.to_string_lossy()})).unwrap();
        assert_eq!(s.doc().unwrap().doc.anchored_item(anchor).unwrap().graphic().unwrap().asset, original);
        assert_ne!(s.doc().unwrap().doc.item(ItemId(second["id"].as_u64().unwrap())).unwrap().graphic().unwrap().asset, original);
        let back = pagenor_format::load(&pagenor_format::save(&s.doc().unwrap().doc).unwrap()).unwrap();
        assert!(back.assets.contains_key(&original));
        assert_eq!(back.anchored_item(anchor).unwrap().graphic().unwrap().asset, original);
    }
    #[test]
    fn relink_one_placement_is_atomic_reuses_assets_and_cleans_orphans() {
        let dir = std::env::temp_dir().join(format!("pagenor-links-placement-relink-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        let c = dir.join("c.png");
        std::fs::write(&a, png(10, 10)).unwrap();
        std::fs::write(&b, png(20, 10)).unwrap();
        std::fs::write(&c, png(30, 10)).unwrap();

        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let first = s.execute("file.place", &json!({"path": a.to_string_lossy(), "x": 72, "y": 72, "width": 72})).unwrap();
        let second = s.execute("file.place", &json!({"path": a.to_string_lossy(), "x": 180, "y": 72, "width": 72})).unwrap();
        let first_id = ItemId(first["id"].as_u64().unwrap());
        let second_id = ItemId(second["id"].as_u64().unwrap());

        let shared = s.doc().unwrap().doc.item(first_id).and_then(Item::graphic).unwrap().asset;
        assert_eq!(s.doc().unwrap().doc.item(second_id).and_then(Item::graphic).unwrap().asset, shared);
        assert_eq!(s.doc().unwrap().doc.assets.len(), 1);
        let before_second = s.doc().unwrap().doc.item(second_id).unwrap().clone();

        // A failed file read is atomic: no asset/id split and no placement change.
        let missing = dir.join("missing.png");
        assert!(s.execute("links.relink", &json!({"item": second_id.0, "path": missing.to_string_lossy()})).is_err());
        assert_eq!(s.doc().unwrap().doc.assets.len(), 1);
        assert_eq!(s.doc().unwrap().doc.item(second_id).unwrap(), &before_second);

        let relinked = s.execute("links.relink", &json!({"item": second_id.0, "path": b.to_string_lossy()})).unwrap();
        let replacement = AssetId(relinked["asset"].as_u64().unwrap());
        assert_ne!(replacement, shared);
        assert_eq!(relinked["warnings"], json!([]));
        assert_eq!(s.doc().unwrap().doc.assets.len(), 2);
        assert_eq!(s.doc().unwrap().doc.item(first_id).and_then(Item::graphic).unwrap().asset, shared, "the first placement keeps A");
        assert_eq!(s.doc().unwrap().doc.item(second_id).and_then(Item::graphic).unwrap().asset, replacement, "only the second placement changes");

        // Frame and placement geometry/fitting stay byte-for-byte the same except for Graphic.asset.
        let mut after_second = s.doc().unwrap().doc.item(second_id).unwrap().clone();
        let Content::Graphic(after_graphic) = &mut after_second.content else { panic!("the placed item must remain a graphic") };
        after_graphic.asset = shared;
        assert_eq!(after_second, before_second);

        let go = s.execute("links.goTo", &json!({"item": second_id.0})).unwrap();
        assert_eq!(go["ids"], json!([second_id.0]), "placement Go To selects only that item");

        // After the first split, B has one placement, so relinking that placement to C keeps
        // the same asset id and changes only the source held by that asset.
        let c_result = s.execute("links.relink", &json!({"item": second_id.0, "path": c.to_string_lossy()})).unwrap();
        let c_asset = AssetId(c_result["asset"].as_u64().unwrap());
        assert_eq!(c_asset, replacement);
        assert_eq!(s.doc().unwrap().doc.assets.len(), 2, "A + the in-place C replacement");
        assert_eq!(s.doc().unwrap().doc.assets[&replacement].link.as_deref(), c.to_str());

        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.item(second_id).and_then(Item::graphic).unwrap().asset, replacement);
        assert_eq!(s.doc().unwrap().doc.assets[&replacement].link.as_deref(), b.to_str(), "undo restores B in the same asset id");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.item(second_id).and_then(Item::graphic).unwrap().asset, shared, "undo restores the shared source");
        assert_eq!(s.doc().unwrap().doc.assets.len(), 1, "undo removes the split asset");

        // If the target file already exists as another asset, placement relink reuses that asset id.
        let third = s.execute("file.place", &json!({"path": b.to_string_lossy(), "x": 280, "y": 72, "width": 72})).unwrap();
        let third_id = ItemId(third["id"].as_u64().unwrap());
        let existing_b = s.doc().unwrap().doc.item(third_id).and_then(Item::graphic).unwrap().asset;
        let reused = s.execute("links.relink", &json!({"item": second_id.0, "path": b.to_string_lossy()})).unwrap();
        assert_eq!(AssetId(reused["asset"].as_u64().unwrap()), existing_b);
        assert_eq!(s.doc().unwrap().doc.assets.len(), 2, "A and the reused B asset");

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn relink_single_placement_keeps_its_asset_id() {
        let dir = std::env::temp_dir().join(format!("pagenor-links-single-relink-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        std::fs::write(&a, png(10, 10)).unwrap();
        std::fs::write(&b, png(20, 10)).unwrap();

        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let placed = s.execute("file.place", &json!({"path": a.to_string_lossy()})).unwrap();
        let item = ItemId(placed["id"].as_u64().unwrap());
        let aid = s.doc().unwrap().doc.item(item).and_then(Item::graphic).unwrap().asset;
        let r = s.execute("links.relink", &json!({"item": item.0, "path": b.to_string_lossy()})).unwrap();
        assert_eq!(AssetId(r["asset"].as_u64().unwrap()), aid);
        assert_eq!(s.doc().unwrap().doc.assets.len(), 1);
        assert_eq!(s.doc().unwrap().doc.assets[&aid].link.as_deref(), b.to_str());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn relink_single_placement_to_existing_asset_removes_orphan_source() {
        let dir = std::env::temp_dir().join(format!("pagenor-links-orphan-relink-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        std::fs::write(&a, png(10, 10)).unwrap();
        std::fs::write(&b, png(20, 10)).unwrap();

        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let first = s.execute("file.place", &json!({"path": a.to_string_lossy(), "x": 72, "y": 72})).unwrap();
        let second = s.execute("file.place", &json!({"path": b.to_string_lossy(), "x": 180, "y": 72})).unwrap();
        let first_id = ItemId(first["id"].as_u64().unwrap());
        let second_id = ItemId(second["id"].as_u64().unwrap());
        let a_asset = s.doc().unwrap().doc.item(first_id).and_then(Item::graphic).unwrap().asset;
        let b_asset = s.doc().unwrap().doc.item(second_id).and_then(Item::graphic).unwrap().asset;
        assert_ne!(a_asset, b_asset);
        assert_eq!(s.doc().unwrap().doc.assets.len(), 2);

        let r = s.execute("links.relink", &json!({"item": first_id.0, "path": b.to_string_lossy()})).unwrap();
        assert_eq!(AssetId(r["asset"].as_u64().unwrap()), b_asset, "existing B asset is reused");
        assert_eq!(s.doc().unwrap().doc.item(first_id).and_then(Item::graphic).unwrap().asset, b_asset);
        assert_eq!(s.doc().unwrap().doc.assets.len(), 1, "the now-unused A asset is removed");
        assert!(!s.doc().unwrap().doc.assets.contains_key(&a_asset));

        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.item(first_id).and_then(Item::graphic).unwrap().asset, a_asset);
        assert_eq!(s.doc().unwrap().doc.assets.len(), 2, "undo restores the removed source asset");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn link_commands_reject_conflicting_and_invalid_item_targets() {
        let dir = std::env::temp_dir().join(format!("pagenor-links-invalid-target-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.png");
        std::fs::write(&path, png(10, 10)).unwrap();

        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let frame = ItemId(s.execute("frame.create", &json!({"rect": [72, 72, 144, 144]})).unwrap()["id"].as_u64().unwrap());
        let placed = s.execute("file.place", &json!({"path": path.to_string_lossy(), "x": 180, "y": 72})).unwrap();
        let graphic = ItemId(placed["id"].as_u64().unwrap());
        let aid = s.doc().unwrap().doc.item(graphic).and_then(Item::graphic).unwrap().asset;

        for command in ["links.goTo", "links.relink"] {
            let mut p = json!({"asset": aid.0, "item": graphic.0});
            if command == "links.relink" {
                p["path"] = json!(path.to_string_lossy());
            }
            let e = s.execute(command, &p).unwrap_err().to_string();
            assert!(e.contains("mutually exclusive"), "{command}: {e}");
        }

        let e = s.execute("links.goTo", &json!({"item": 999_999_u64})).unwrap_err().to_string();
        assert!(e.contains("no such item"), "{e}");
        let e = s.execute("links.goTo", &json!({"item": frame.0})).unwrap_err().to_string();
        assert!(e.contains("not a placed graphic"), "{e}");
        let e = s.execute("links.relink", &json!({"item": frame.0, "path": path.to_string_lossy()})).unwrap_err().to_string();
        assert!(e.contains("not a placed graphic"), "{e}");

        let mut broken = s.doc().unwrap().doc.item(graphic).unwrap().graphic().unwrap().clone();
        broken.asset = AssetId(999_999);
        Arc::make_mut(&mut s.doc_mut().unwrap().doc).item_mut(graphic).unwrap().content = Content::Graphic(broken);
        let e = s.execute("links.relink", &json!({"item": graphic.0, "path": path.to_string_lossy()})).unwrap_err().to_string();
        assert!(e.contains("missing asset"), "{e}");
        let _ = std::fs::remove_dir_all(dir);
    }

    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        pagenor_render::Rendered { width: w, height: h, pixels: vec![200u8; (w * h * 4) as usize] }.to_png()
    }

    #[test]
    fn link_color_information_uses_stored_bytes_and_survives_save_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.png");
        std::fs::write(&path, png(1, 1)).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let asset = s.execute("file.place", &json!({"path":path.to_string_lossy()})).unwrap()["asset"].clone();
        let before = s.doc().unwrap().doc.clone();
        let revision = s.doc().unwrap().revision;
        let expected = json!({"colorMode":"RGB","iccProfile":"Not embedded","metadataSource":"storedAsset"});
        assert_eq!(s.execute("links.info", &json!({"asset":asset})).unwrap(), expected);
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["colorMode"], "RGB");
        assert_eq!(s.doc().unwrap().revision, revision);
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        // The metadata describes the placed copy even after its external source changes.
        std::fs::write(&path, b"unreadable replacement").unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "modified");
        assert_eq!(s.execute("links.info", &json!({"asset":asset})).unwrap(), expected);
        let reopened = pagenor_format::load(&pagenor_format::save(&before).unwrap()).unwrap();
        let mut s = Session::new();
        s.add_document(crate::DocState::new(reopened, None));
        assert_eq!(s.execute("links.info", &json!({"asset":asset})).unwrap(), expected);
        s.execute("links.embed", &json!({"asset":asset})).unwrap();
        assert_eq!(s.execute("links.info", &json!({"asset":asset})).unwrap(), expected);
        assert!(s.execute("links.info", &json!({"asset":u64::MAX})).is_err());
    }

    fn pdf(sizes: &[(u32, u32)]) -> Vec<u8> {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": sizes.len(), "facingPages": false})).unwrap();
        for (i, (width, height)) in sizes.iter().enumerate() {
            s.execute("layout.pageSize", &json!({"pages": [i + 1], "width": width, "height": height})).unwrap();
        }
        let result = s.execute("file.exportPdf", &json!({})).unwrap();
        super::super::file::base64_decode(result["base64"].as_str().unwrap())
    }

    #[test]
    fn eps_web_exports_convert_tiff_and_skip_bad_used_assets() {
        use std::io::Read;
        let bytes = super::super::file::eps_place_tests::tiff_eps();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let placed = s.execute("file.place", &json!({"base64":super::super::file::base64_encode(&bytes),"name":"logo.eps"})).unwrap();
        let aid = AssetId(placed["asset"].as_u64().unwrap());
        let before = s.doc().unwrap().doc.clone();
        let html = s.execute("file.exportHtml", &json!({})).unwrap();
        let encoded = html["text"].as_str().unwrap().split("data:image/png;base64,").nth(1).unwrap().split('"').next().unwrap();
        let png = super::super::file::base64_decode(encoded);
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(pagenor_render::image_size(&png), Some((2, 2)));
        assert_eq!(pagenor_render::decode_pixmap(&png).unwrap().data()[0], pagenor_render::decode_pixmap(&bytes).unwrap().data()[0]);
        let result = s.execute("file.exportEpub", &json!({})).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(super::super::file::base64_decode(result["base64"].as_str().unwrap()))).unwrap();
        let mut image = Vec::new();
        z.by_name(&format!("OEBPS/images/{}.png", aid.0)).unwrap().read_to_end(&mut image).unwrap();
        assert_eq!(image, png);
        let mut opf = String::new();
        z.by_name("OEBPS/content.opf").unwrap().read_to_string(&mut opf).unwrap();
        assert!(opf.contains("media-type=\"image/png\""));
        assert!(!opf.contains("image/tiff"));
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        s.edit(|d, _| {
            Arc::make_mut(d.assets.get_mut(&aid).unwrap()).data = Arc::new(b"%!PS-Adobe-3.0 EPSF-3.0\n%%EOF\n".to_vec());
            Ok(())
        })
        .unwrap();
        let before = s.doc().unwrap().doc.clone();
        for command in ["file.exportHtml", "file.exportEpub"] {
            let result = s.execute(command, &json!({})).unwrap();
            assert_eq!(result["warnings"].as_array().unwrap().len(), 1, "{command}");
            if command == "file.exportHtml" {
                assert!(!result["text"].as_str().unwrap().contains("<img "));
            }
        }
        assert!(Arc::ptr_eq(&before, &s.doc().unwrap().doc));
        s.execute("edit.clear", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.assets.contains_key(&aid));
        for command in ["file.exportHtml", "file.exportEpub"] {
            let result = s.execute(command, &json!({})).unwrap();
            assert!(result["warnings"].as_array().unwrap().is_empty(), "unused EPS: {command}");
        }
    }

    #[test]
    fn eps_status_tracks_source_bytes_across_save_update_relink_and_embed() {
        let dir = std::env::temp_dir().join(format!("dc-eps-status-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logo.eps");
        let first = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 20 10\n0 0 0 setrgbcolor\n%%EOF\n";
        let changed = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 20 10\n1 0 0 setrgbcolor\n%%EOF\n";
        assert_eq!(first.len(), changed.len());
        assert_eq!(pagenor_images::eps_proxy(first), pagenor_images::eps_proxy(changed), "same preview, different source");
        std::fs::write(&path, first).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let aid = AssetId(s.execute("file.place", &json!({"path": path.to_string_lossy()})).unwrap()["asset"].as_u64().unwrap());
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "ok");
        let before = s.doc().unwrap().doc.clone();
        assert_eq!(s.execute("links.update", &json!({})).unwrap()["updated"], 0);
        assert!(Arc::ptr_eq(&s.doc().unwrap().doc, &before), "unchanged EPS must not create an edit");
        let saved = pagenor_format::save(&before).unwrap();
        let reopened = pagenor_format::load(&saved).unwrap();
        assert_eq!(reopened.assets[&aid].data.as_slice(), first);
        let mut s = Session::new();
        s.add_document(crate::DocState::new(reopened, None));
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "ok");
        std::fs::write(&path, changed).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "modified");
        assert_eq!(s.execute("links.update", &json!({})).unwrap()["updated"], 1);
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "ok");
        assert_eq!(s.doc().unwrap().doc.assets[&aid].data.as_slice(), changed);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "missing");
        let replacement = dir.join("replacement.eps");
        std::fs::write(&replacement, changed).unwrap();
        s.execute("links.relink", &json!({"asset": aid.0, "path": replacement.to_string_lossy()})).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "ok");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "missing");
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "ok");
        s.execute("links.embed", &json!({"asset": aid.0})).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "embedded");
        std::fs::remove_file(&replacement).unwrap();
        let embedded = pagenor_format::load(&pagenor_format::save(&s.doc().unwrap().doc).unwrap()).unwrap();
        assert_eq!(status(&embedded.assets[&aid]), "embedded");
        assert_eq!(embedded.assets[&aid].data.as_slice(), changed);
        assert!(pagenor_render::decode_pixmap(&embedded.assets[&aid].data).is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn eps_legacy_preview_document_is_upgraded_by_update() {
        let dir = std::env::temp_dir().join(format!("dc-eps-legacy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logo.eps");
        let source = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 20 10\n%%EOF\n";
        std::fs::write(&path, source).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let aid = AssetId(s.execute("file.place", &json!({"path": path.to_string_lossy()})).unwrap()["asset"].as_u64().unwrap());
        let proxy = pagenor_images::eps_proxy(source).unwrap().0;
        s.edit(|d, _| {
            let a = Arc::make_mut(d.assets.get_mut(&aid).unwrap());
            a.data = Arc::new(proxy);
            a.mime = "image/png".into();
            Ok(())
        })
        .unwrap();
        let old = pagenor_format::load(&pagenor_format::save(&s.doc().unwrap().doc).unwrap()).unwrap();
        let mut s = Session::new();
        s.add_document(crate::DocState::new(old, None));
        assert_eq!(s.execute("links.update", &json!({})).unwrap()["updated"], 1);
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "ok");
        assert_eq!(s.doc().unwrap().doc.assets[&aid].data.as_slice(), source);
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(pagenor_render::decode_pixmap(&s.doc().unwrap().doc.assets[&aid].data).is_some(), "old preview remains renderable");
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "ok");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn eps_source_exports_preview_to_pdf_html_and_epub_without_editing_document() {
        use hayro_syntax::object::Name;
        use std::io::Read;

        let source = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 20 10\n%%EOF\n";
        let proxy = pagenor_images::eps_proxy(source).unwrap().0;
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let aid = AssetId(
            s.execute("file.place", &json!({"base64": super::super::file::base64_encode(source), "name": "logo.eps"})).unwrap()["asset"]
                .as_u64()
                .unwrap(),
        );
        // A document retaining the original EPS rather than the legacy preview-only asset.
        s.edit(|d, _| {
            let a = Arc::make_mut(d.assets.get_mut(&aid).unwrap());
            a.data = Arc::new(source.to_vec());
            a.mime = "application/postscript".into();
            Ok(())
        })
        .unwrap();
        let before = s.doc().unwrap().doc.clone();
        let result = s.execute("file.exportPdf", &json!({})).unwrap();
        assert!(result["warnings"].as_array().unwrap().is_empty(), "{:?}", result["warnings"]);
        let pdf = hayro_syntax::Pdf::new(super::super::file::base64_decode(result["base64"].as_str().unwrap())).unwrap();
        assert_eq!(
            pdf.objects()
                .into_iter()
                .filter_map(|o| o.into_stream())
                .filter(|st| st.dict().get::<Name>("Subtype").is_some_and(|n| n.as_str() == "Image"))
                .count(),
            1
        );
        let result = s.execute("file.exportHtml", &json!({})).unwrap();
        let encoded = result["text"].as_str().unwrap().split("data:image/png;base64,").nth(1).unwrap().split('"').next().unwrap();
        assert_eq!(super::super::file::base64_decode(encoded), proxy);
        let result = s.execute("file.exportEpub", &json!({})).unwrap();
        let bytes = super::super::file::base64_decode(result["base64"].as_str().unwrap());
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut image = Vec::new();
        archive.by_name(&format!("OEBPS/images/{}.png", aid.0)).unwrap().read_to_end(&mut image).unwrap();
        assert_eq!(image, proxy);
        let mut opf = String::new();
        archive.by_name("OEBPS/content.opf").unwrap().read_to_string(&mut opf).unwrap();
        assert!(opf.contains("media-type=\"image/png\""));
        assert!(!opf.contains("application/postscript"));
        assert!(Arc::ptr_eq(&s.doc().unwrap().doc, &before), "exports must leave the source document intact");
        assert_eq!(before.assets[&aid].data.as_slice(), source);
    }

    #[test]
    fn eps_relink_update_and_folder_relink_retain_source() {
        let dir = std::env::temp_dir().join(format!("dc-links-eps-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("new")).unwrap();
        let eps = |w: u32| format!("%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 {w} 10\n%%EOF\n");
        let original = dir.join("original.eps");
        let replacement = dir.join("replacement.eps");
        std::fs::write(&original, eps(10)).unwrap();
        std::fs::write(&replacement, eps(30)).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("file.place", &json!({"path": original.to_string_lossy()})).unwrap();
        let aid = s.doc().unwrap().doc.assets.keys().next().copied().unwrap();
        std::fs::write(&original, eps(20)).unwrap();
        assert_eq!(s.execute("links.update", &json!({})).unwrap()["updated"], 1);
        assert_eq!(s.doc().unwrap().doc.assets[&aid].pixels, Some((40, 20)));
        s.execute("links.relink", &json!({"asset": aid.0, "path": replacement.to_string_lossy()})).unwrap();
        let a = &s.doc().unwrap().doc.assets[&aid];
        assert_eq!(a.pixels, Some((60, 20)));
        assert_eq!(a.mime, "application/postscript");
        assert_eq!(a.data.as_slice(), eps(30).as_bytes());
        let moved = dir.join("new").join("replacement.eps");
        std::fs::rename(&replacement, &moved).unwrap();
        assert_eq!(s.execute("links.relinkFolder", &json!({"dir": dir.join("new").to_string_lossy()})).unwrap()["relinked"], 1);
        assert_eq!(s.doc().unwrap().doc.assets[&aid].link.as_deref(), moved.to_str());
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "ok");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pdf_relink_and_update_preserve_selected_page_size() {
        let dir = std::env::temp_dir().join(format!("dc-links-pdf-size-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let original = dir.join("original.pdf");
        let replacement = dir.join("replacement.pdf");
        std::fs::write(&original, pdf(&[(10, 10), (20, 30)])).unwrap();
        std::fs::write(&replacement, pdf(&[(40, 40), (50, 60)])).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("file.place", &json!({"path": original.to_string_lossy(), "pdfPage": 2})).unwrap();
        let aid = s.doc().unwrap().doc.assets.keys().next().copied().unwrap();
        s.execute("links.relink", &json!({"asset": aid.0, "path": replacement.to_string_lossy()})).unwrap();
        let a = &s.doc().unwrap().doc.assets[&aid];
        assert_eq!(a.page, 1);
        assert_eq!(a.pixels, Some((50, 60)));
        assert!(pagenor_render::render_pdf_page(&a.data, a.page as usize, 64).is_some());
        std::fs::write(&replacement, pdf(&[(70, 70), (80, 90)])).unwrap();
        assert_eq!(s.execute("links.update", &json!({})).unwrap()["updated"], 1);
        assert_eq!(s.doc().unwrap().doc.assets[&aid].pixels, Some((80, 90)));
        let raster = dir.join("replacement.png");
        std::fs::write(&raster, png(4, 5)).unwrap();
        s.execute("links.relink", &json!({"asset": aid.0, "path": raster.to_string_lossy()})).unwrap();
        assert_eq!(s.doc().unwrap().doc.assets[&aid].page, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pdf_reload_rejects_missing_page_without_edit() {
        let full = pdf(&[(10, 10), (20, 30)]);
        let short = pdf(&[(10, 10)]);
        let dir = std::env::temp_dir().join(format!("dc-links-pdf-page-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("new")).unwrap();
        let original = dir.join("book.pdf");
        let replacement = dir.join("new/book.pdf");
        std::fs::write(&replacement, short.clone()).unwrap();
        for command in ["links.relink", "links.relinkFolder", "links.update"] {
            std::fs::write(&original, &full).unwrap();
            let mut s = Session::new();
            s.execute("file.new", &json!({})).unwrap();
            s.execute("file.place", &json!({"path": original.to_string_lossy(), "pdfPage": 2})).unwrap();
            let aid = s.doc().unwrap().doc.assets.keys().next().copied().unwrap();
            if command == "links.update" {
                std::fs::write(&original, &short).unwrap();
            }
            let st = s.doc().unwrap();
            let before = st.doc.clone();
            let revision = st.revision;
            let undo = st.history.undo.len();
            let journal = s.journal.len();
            let params =
                json!({"asset": aid.0, "path": replacement.to_string_lossy(), "dir": dir.join("new").to_string_lossy(), "missingOnly": false});
            let err = s.execute(command, &params).unwrap_err();
            assert!(err.to_string().contains("PDF page 2"), "{command}: {err}");
            let st = s.doc().unwrap();
            assert!(Arc::ptr_eq(&st.doc, &before), "{command}");
            assert_eq!(st.revision, revision);
            assert_eq!(st.history.undo.len(), undo);
            assert_eq!(s.journal.len(), journal);
            assert!(pagenor_render::render_pdf_page(&st.doc.assets[&aid].data, 1, 64).is_some());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn link_status_relink_update_embed() {
        let dir = std::env::temp_dir().join(format!("dc-links-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        std::fs::write(&a, png(10, 10)).unwrap();
        std::fs::write(&b, png(20, 10)).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("file.place", &json!({"path": a.to_string_lossy(), "x": 72, "y": 72, "width": 72})).unwrap();
        let l = s.execute("links.list", &json!({})).unwrap();
        assert_eq!(l[0]["status"], "ok");
        assert_eq!(l[0]["uses"][0]["ppi"], 10.0, "10 px over 1 inch");
        let aid = l[0]["asset"].as_u64().unwrap();
        // The file changes on disk.
        std::fs::write(&a, png(30, 10)).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "modified");
        s.execute("links.update", &json!({})).unwrap();
        let l = s.execute("links.list", &json!({})).unwrap();
        assert_eq!(l[0]["status"], "ok");
        assert_eq!(l[0]["pixels"], json!([30, 10]));
        // Missing, then relinked.
        std::fs::remove_file(&a).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "missing");
        s.execute("links.relink", &json!({"asset": aid, "path": b.to_string_lossy()})).unwrap();
        let l = s.execute("links.list", &json!({})).unwrap();
        assert_eq!((l[0]["status"].as_str(), l[0]["name"].as_str()), (Some("ok"), Some("b.png")));
        // Go to selects the frame; embed forgets the file.
        let r = s.execute("links.goTo", &json!({"asset": aid})).unwrap();
        assert_eq!(r["ids"].as_array().unwrap().len(), 1);
        s.execute("links.embed", &json!({"asset": aid})).unwrap();
        assert_eq!(s.execute("links.list", &json!({})).unwrap()[0]["status"], "embedded");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod relink_folder_tests {
    use std::sync::Arc;

    use serde_json::json;

    use crate::Session;

    fn two_missing_links(case: &str) -> (Session, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("dc-relink-{case}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("new")).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        for name in ["a.svg", "b.svg"] {
            let path = dir.join(name);
            std::fs::write(&path, r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#).unwrap();
            s.doc_mut().unwrap().selection = Default::default();
            s.execute("file.place", &json!({"path": path.to_string_lossy()})).unwrap();
            std::fs::rename(&path, dir.join("new").join(name)).unwrap();
        }
        (s, dir)
    }

    #[test]
    fn folder_relink_failure_keeps_document_and_history() {
        let (mut s, dir) = two_missing_links("atomic");
        std::fs::write(dir.join("new/b.svg"), b"not an image").unwrap();
        let st = s.doc().unwrap();
        let before = st.doc.clone();
        let revision = st.revision;
        let undo = st.history.undo.len();
        let journal = s.journal.len();
        let err = s.execute("links.relinkFolder", &json!({"dir": dir.join("new").to_string_lossy()})).unwrap_err();
        assert!(err.to_string().contains("unsupported or corrupt image"), "{err}");
        let st = s.doc().unwrap();
        assert!(Arc::ptr_eq(&st.doc, &before), "a failed batch must not leave its first link changed");
        assert_eq!(st.revision, revision);
        assert_eq!(st.history.undo.len(), undo);
        assert_eq!(s.journal.len(), journal);
        s.execute("frame.create", &json!({"rect": [0, 0, 20, 20]})).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn folder_relink_is_one_undo_step() {
        let (mut s, dir) = two_missing_links("undo");
        let st = s.doc().unwrap();
        let before = st.doc.clone();
        let revision = st.revision;
        let undo = st.history.undo.len();
        let r = s.execute("links.relinkFolder", &json!({"dir": dir.join("new").to_string_lossy()})).unwrap();
        assert_eq!(r["relinked"], 2);
        let st = s.doc().unwrap();
        assert_eq!(st.revision, revision + 1, "the batch commits once");
        assert_eq!(st.history.undo.len(), undo + 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(Arc::ptr_eq(&s.doc().unwrap().doc, &before));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn relink_extension_rejects_path_separators_without_panicking() {
        let (mut s, dir) = two_missing_links("extension");
        for extension in ["png/other", "png\\other", "png\0other"] {
            // Call directly so the command guard cannot hide a panic in Path::with_extension.
            let err = super::relink_folder(&mut s, &json!({"extension": extension})).unwrap_err();
            assert!(matches!(err, crate::EngineError::BadParams { .. }), "{err}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn relink_missing_links_to_a_folder_and_by_extension() {
        let dir = std::env::temp_dir().join(format!("dc-relink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("new")).unwrap();
        let svg =
            |c: &str| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="{c}"/></svg>"##);
        let orig = dir.join("logo.svg");
        std::fs::write(&orig, svg("red")).unwrap();
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("file.place", &json!({"path": orig.to_string_lossy()})).unwrap();
        // The file moves away: relink from the new folder.
        std::fs::rename(&orig, dir.join("new").join("logo.svg")).unwrap();
        let r = s.execute("links.relinkFolder", &json!({"dir": dir.join("new").to_string_lossy()})).unwrap();
        assert_eq!(r["relinked"], 1);
        let link = s.doc().unwrap().doc.assets.values().next().unwrap().link.clone().unwrap();
        assert!(link.contains("new"), "{link}");
        // Relink File Extension: the same name as .png doesn't exist → reported.
        let r = s.execute("links.relinkFolder", &json!({"extension": "png"})).unwrap();
        assert_eq!(r["relinked"], 0);
        assert_eq!(r["notFound"], json!(["logo.png"]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod shared_asset_tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        pagenor_render::Rendered { width: w, height: h, pixels: vec![200u8; (w * h * 4) as usize] }.to_png()
    }

    #[test]
    fn placements_of_one_file_share_an_asset_and_saves_drop_replaced_ones() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let a = super::super::file::base64_encode(&png(10, 10));
        s.execute("file.place", &json!({"base64": a, "name": "a.png", "x": 72, "y": 72})).unwrap();
        s.execute("edit.deselectAll", &json!({})).unwrap();
        s.execute("file.place", &json!({"base64": a, "name": "a.png", "x": 200, "y": 72})).unwrap();
        let l = s.execute("links.list", &json!({})).unwrap();
        assert_eq!(l.as_array().unwrap().len(), 1);
        assert_eq!(l[0]["uses"].as_array().unwrap().len(), 2);
        assert_eq!(s.doc().unwrap().doc.assets.len(), 1);

        // A new image into a frame: the old asset stays in memory (undo) but not in the file.
        let f = s.execute("frame.create", &json!({"rect": [100, 300, 200, 400]})).unwrap()["id"].as_u64().unwrap();
        let b = super::super::file::base64_encode(&png(20, 10));
        let c = super::super::file::base64_encode(&png(30, 10));
        s.execute("file.place", &json!({"base64": b, "name": "b.png", "frame": f})).unwrap();
        s.execute("file.place", &json!({"base64": c, "name": "c.png", "frame": f})).unwrap();
        let d = &s.doc().unwrap().doc;
        assert_eq!(d.assets.len(), 3);
        assert_eq!(s.execute("links.list", &json!({})).unwrap().as_array().unwrap().len(), 2);
        let back = pagenor_format::load(&pagenor_format::save(&s.doc().unwrap().doc).unwrap()).unwrap();
        let mut names: Vec<&str> = back.assets.values().map(|a| a.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["a.png", "c.png"]);
    }

    #[test]
    fn pasted_graphics_reuse_the_identical_asset_of_the_target() {
        use pagenor_doc::build::NewDocument;
        use pagenor_doc::{Asset, Graphic, Item, ItemId, Shape, SpreadRef};
        let asset = |id: u64, data: Vec<u8>| Asset {
            id: AssetId(id),
            name: "p.png".into(),
            mime: "image/png".into(),
            link: None,
            data: Arc::new(data),
            pixels: None,
            page: 0,
            ..Default::default()
        };
        let mut src = Document::new(&NewDocument::default());
        let mut dst = Document::new(&NewDocument::default());
        let (pa, pb) = (png(4, 4), png(8, 4));
        // The source's asset id is taken in the target by a different file.
        let sid = AssetId(src.alloc());
        src.assets.insert(sid, Arc::new(asset(sid.0, pa.clone())));
        dst.assets.insert(sid, Arc::new(asset(sid.0, pb)));
        dst.alloc();
        let same = AssetId(dst.alloc());
        assert_ne!(same, sid);
        dst.assets.insert(same, Arc::new(asset(same.0, pa)));
        let iid = ItemId(src.alloc());
        let mut it =
            Item::new(iid, src.default_layer(), Shape::Rectangle, pagenor_geom::shapes::rectangle(pagenor_geom::Rect::new(0.0, 0.0, 9.0, 9.0)));
        it.content = Content::Graphic(Graphic {
            asset: sid,
            size: (4.0, 4.0),
            xf: pagenor_geom::Affine::IDENTITY,
            clip: None,
            auto_fit: Default::default(),
            fit_align: 4,
            crop: [1.0; 4],
            wrap: Default::default(),
        });
        src.insert_item(SpreadRef::Doc(0), it, None).unwrap();
        let ids = super::super::object::duplicate_from(&mut dst, &src, &[iid], SpreadRef::Doc(0), pagenor_geom::Vec2::ZERO).unwrap();
        let g = dst.item(ids[0]).and_then(|i| i.graphic()).unwrap();
        assert_eq!((g.asset, g.crop), (same, [1.0; 4]));
        assert_eq!(dst.assets.len(), 2);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod recorded_crop_tests;
