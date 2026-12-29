//! Paragraph / character styles and swatches.

#[cfg(test)]
mod application_inheritance_tests {
    use super::*;

    fn setup(text: &str) -> (Session, Value) {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let f = s.execute("frame.create", &json!({"rect": [36,36,300,300], "content": "text", "text": text})).unwrap();
        (s, f["story"].clone())
    }
    fn select(s: &mut Session, story: &Value, start: usize, end: usize) {
        s.execute("text.select", &json!({"story": story, "anchor": start, "focus": end})).unwrap();
    }
    fn attrs(s: &mut Session) -> Value {
        s.execute("type.selectionAttrs", &json!({})).unwrap()
    }

    #[test]
    fn paragraph_capture_source_follows_later_style_edits_and_undo() {
        let (mut s, story) = setup("First\nSecond");
        select(&mut s, &story, 0, 5);
        s.execute("type.char", &json!({"size": 18, "fill": "[Paper]"})).unwrap();
        s.execute("type.para", &json!({"spaceAfter": 6})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Header", "fromSelection": true})).unwrap();
        let before = s.doc().unwrap().doc.clone();
        let undo = s.doc().unwrap().history.undo.len();
        s.execute("style.paragraph.apply", &json!({"name": "Header"})).unwrap();
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc, before);
        s.execute("edit.redo", &json!({})).unwrap();
        select(&mut s, &story, 6, 6);
        s.execute("style.paragraph.apply", &json!({"name": "Header"})).unwrap();
        s.execute("style.paragraph.edit", &json!({"name": "Header", "chars": {"size": 20, "fill": "[Black]"}, "para": {"spaceAfter": 12}})).unwrap();
        for pos in [0, 6] {
            select(&mut s, &story, pos, pos + 1);
            let a = attrs(&mut s);
            assert_eq!(a["chars"]["size"], 20.0);
            assert_eq!(a["chars"]["fill"], "[Black]");
            assert_eq!(a["para"]["spaceAfter"], 12.0);
        }
    }

    #[test]
    fn applying_styles_keeps_different_overrides_and_named_character_styles() {
        let (mut s, story) = setup("First\nSecond");
        select(&mut s, &story, 0, 5);
        s.execute("type.char", &json!({"size": 14})).unwrap();
        s.execute("type.para", &json!({"spaceAfter": 9})).unwrap();
        s.execute("style.character.create", &json!({"name": "Emphasis", "chars": {"underline": true}})).unwrap();
        s.execute("style.character.apply", &json!({"name": "Emphasis"})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Body", "chars": {"size": 10}, "para": {"spaceAfter": 6}})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "Body"})).unwrap();
        let a = attrs(&mut s);
        assert_eq!(a["chars"]["size"], 14.0);
        assert_eq!(a["para"]["spaceAfter"], 9.0);
        assert_eq!(a["characterStyle"], "Emphasis");
        assert_eq!(a["chars"]["underline"], true);
    }

    #[test]
    fn character_capture_source_remains_sparse_and_follows_style_edits() {
        let (mut s, story) = setup("First\nSecond");
        select(&mut s, &story, 0, 5);
        s.execute("type.char", &json!({"underline": true})).unwrap();
        s.execute("style.character.create", &json!({"name": "Emphasis", "fromSelection": true})).unwrap();
        s.execute("style.character.apply", &json!({"name": "Emphasis"})).unwrap();
        s.execute("style.character.edit", &json!({"name": "Emphasis", "chars": {"underline": false}})).unwrap();
        assert_eq!(attrs(&mut s)["chars"]["underline"], false);
        assert!(s.doc().unwrap().doc.styles.char_style("Emphasis").unwrap().chars.size.is_none());
        s.execute("style.paragraph.edit", &json!({"name": pagenor_doc::BASIC_PARAGRAPH, "chars": {"size": 20}})).unwrap();
        assert_eq!(attrs(&mut s)["chars"]["size"], 20.0);
    }

    #[test]
    fn paragraph_selection_excludes_the_next_paragraph_at_its_start() {
        let (mut s, story) = setup("é\nNext");
        select(&mut s, &story, 0, 3);
        s.execute("style.paragraph.create", &json!({"name": "Header"})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "Header", "clearOverrides": true})).unwrap();
        select(&mut s, &story, 3, 4);
        assert_eq!(attrs(&mut s)["paragraphStyle"], pagenor_doc::BASIC_PARAGRAPH);
        select(&mut s, &story, 0, 2);
        assert_eq!(attrs(&mut s)["paragraphStyle"], "Header");
    }

    #[test]
    fn clearing_a_partial_selection_preserves_character_overrides_outside_it() {
        let (mut s, story) = setup("First Second");
        select(&mut s, &story, 0, 12);
        s.execute("type.char", &json!({"size": 18})).unwrap();
        select(&mut s, &story, 0, 5);
        s.execute("style.paragraph.apply", &json!({"name": pagenor_doc::BASIC_PARAGRAPH, "clearOverrides": true})).unwrap();
        assert_ne!(attrs(&mut s)["chars"]["size"], 18.0);
        select(&mut s, &story, 6, 12);
        assert_eq!(attrs(&mut s)["chars"]["size"], 18.0);
    }
}

#[cfg(test)]
mod redefine_tests {
    use super::*;

    fn sample() -> (Session, Value, Value) {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let a = s.execute("frame.create", &json!({"rect":[36,36,300,200],"content":"text","text":"First header"})).unwrap();
        let b = s.execute("frame.create", &json!({"rect":[36,240,300,400],"content":"text","text":"Second header"})).unwrap();
        s.execute("style.paragraph.create", &json!({"name":"Header","chars":{"size":18,"fill":"[Paper]"}})).unwrap();
        for story in [&a["story"], &b["story"]] {
            s.execute("text.select", &json!({"story":story,"anchor":0,"focus":5})).unwrap();
            s.execute("style.paragraph.apply", &json!({"name":"Header"})).unwrap();
        }
        s.execute("text.select", &json!({"story":a["story"],"anchor":0,"focus":5})).unwrap();
        (s, a["story"].clone(), b["story"].clone())
    }

    #[test]
    fn redefine_paragraph_updates_other_stories_and_clears_the_source_overrides() {
        let (mut s, a, b) = sample();
        s.execute("style.character.create", &json!({"name":"Emphasis","chars":{"underline":true}})).unwrap();
        s.execute("style.character.apply", &json!({"name":"Emphasis"})).unwrap();
        s.execute("type.char", &json!({"size":20,"fill":"[Black]"})).unwrap();
        s.execute("type.para", &json!({"spaceAfter":9})).unwrap();
        let before = s.doc().unwrap().doc.clone();
        let undo = s.doc().unwrap().history.undo.len();
        s.execute("style.paragraph.redefine", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().history.undo.len(), undo + 1);
        assert!(s.doc().unwrap().doc.styles.para("Header").unwrap().chars.underline.is_none());
        for story in [&a, &b] {
            s.execute("text.select", &json!({"story":story,"anchor":0,"focus":5})).unwrap();
            let attrs = s.execute("type.selectionAttrs", &json!({})).unwrap();
            assert_eq!(attrs["chars"]["size"], 20.0);
            assert_eq!(attrs["chars"]["fill"], "[Black]");
            assert_eq!(attrs["para"]["spaceAfter"], 9.0);
            assert_eq!(attrs["chars"]["underline"], story == &a);
        }
        s.execute("style.paragraph.edit", &json!({"name":"Header","chars":{"size":22}})).unwrap();
        s.execute("text.select", &json!({"story":a,"anchor":0,"focus":5})).unwrap();
        assert_eq!(s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["size"], 22.0);
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc, before);
    }

    #[test]
    fn redefine_character_does_not_capture_paragraph_font_size() {
        let (mut s, a, b) = sample();
        s.execute("style.character.create", &json!({"name":"Underline","chars":{"underline":true}})).unwrap();
        for story in [&a, &b] {
            s.execute("text.select", &json!({"story":story,"anchor":0,"focus":5})).unwrap();
            s.execute("style.character.apply", &json!({"name":"Underline"})).unwrap();
        }
        s.execute("type.char", &json!({"fill":"[Black]"})).unwrap();
        s.execute("style.character.redefine", &json!({"name":"Underline"})).unwrap();
        let style = s.doc().unwrap().doc.styles.char_style("Underline").unwrap();
        assert!(style.chars.size.is_none());
        assert_eq!(style.chars.underline, Some(true));
        for story in [&a, &b] {
            s.execute("text.select", &json!({"story":story,"anchor":0,"focus":5})).unwrap();
            assert_eq!(s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["fill"], "[Black]");
        }
    }

    #[test]
    fn redefine_rejects_the_wrong_style_and_the_none_entry_atomically() {
        let (mut s, _, _) = sample();
        let before = s.doc().unwrap().doc.clone();
        let undo = s.doc().unwrap().history.undo.len();
        assert!(s.execute("style.paragraph.redefine", &json!({"name":"Other"})).is_err());
        assert!(s.execute("style.character.redefine", &json!({})).is_err());
        assert_eq!(s.doc().unwrap().doc, before);
        assert_eq!(s.doc().unwrap().history.undo.len(), undo);
    }

    #[test]
    fn redefine_character_at_a_caret_cleans_the_source_run_but_keeps_other_overrides() {
        let (mut s, story, _) = sample();
        s.execute("style.character.create", &json!({"name":"Emphasis","chars":{"underline":true}})).unwrap();
        for (start, end, size) in [(0, 5, 24), (6, 12, 32)] {
            s.execute("text.select", &json!({"story":story,"anchor":start,"focus":end})).unwrap();
            s.execute("style.character.apply", &json!({"name":"Emphasis"})).unwrap();
            s.execute("type.char", &json!({"size":size})).unwrap();
        }
        let before = s.doc().unwrap().doc.clone();
        s.execute("text.select", &json!({"story":story,"anchor":2,"focus":2})).unwrap();
        s.execute("style.character.redefine", &json!({"name":"Emphasis"})).unwrap();
        s.execute("style.character.edit", &json!({"name":"Emphasis","chars":{"size":30}})).unwrap();
        for (start, end, size) in [(0, 5, 30.0), (6, 12, 32.0)] {
            s.execute("text.select", &json!({"story":story,"anchor":start,"focus":end})).unwrap();
            assert_eq!(s.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["size"], size);
        }
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc, before);
    }
}

use pagenor_color::{Swatch, SwatchValue};
use pagenor_doc::{CharAttrs, CharacterStyle, ParaAttrs, ParagraphStyle, Styles};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_doc, has_text_or_frames, ok, str_param};
use crate::{Result, Session};

/// `swatch.delete`: the swatch leaves the Swatches panel. What used it takes `replaceWith`, or keeps
/// its colour as an unnamed colour of the document.
fn delete_swatch(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "swatch.delete";
    let name = str_param(p, "name").unwrap_or("").to_string();
    let replace = str_param(p, "replaceWith").map(str::to_string);
    s.edit(|d, _| {
        let w = d.swatch(&name).ok_or_else(|| bad(ID, format!("no swatch named `{name}`")))?;
        if w.locked {
            return Err(bad(ID, "special swatches can't be deleted"));
        }
        let in_use = d.swatch_in_use(&name);
        if let Some(to) = &replace {
            let t = d.swatch(to).ok_or_else(|| bad(ID, format!("no swatch named `{to}`")))?;
            if *to == name || t.hidden {
                return Err(bad(ID, format!("`{to}` can't take the place of `{name}`: give another swatch of the panel")));
            }
            let is_color = matches!(t.value, pagenor_color::SwatchValue::Color { .. });
            if d.swatches.iter().any(|w| w.is_tint_of(&name)) && !is_color {
                return Err(bad(ID, format!("tints are made from `{name}`: only a colour swatch can take its place")));
            }
        }
        for g in &mut d.color_groups {
            g.swatches.retain(|w| *w != name);
        }
        let kept = in_use && replace.is_none();
        if kept {
            for w in d.swatches.iter_mut().filter(|w| w.name == name) {
                w.hidden = true;
            }
        } else {
            d.swatches.retain(|w| w.name != name);
        }
        if let Some(to) = &replace {
            // Its own ink settings go with it rather than passing to the swatch that takes its place.
            d.inks.to_process.retain(|i| *i != name);
            d.inks.aliases.retain(|(ink, plate)| *ink != name && *plate != name);
            d.rename_swatch_refs(&name, to);
        }
        Ok(json!({"deleted": name, "inUse": in_use, "kept": kept}))
    })
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "style.compositeFont.list", "List Composite Fonts", [], None, "{} → composite font definitions", has_doc, |s, _| {
            serde_json::to_value(&s.doc()?.doc.styles.composite_fonts).map_err(|e| bad("style.compositeFont.list", e.to_string()))
        }),
        cmd!(
            "style.compositeFont.set",
            "Set Composite Font",
            [],
            None,
            "{name, entries: [{name?, characters?, family, style?, relativeSize?, horizontalScale?, verticalScale?, baselineShift?, scaleOption?}]} — replaces a composite font definition; empty characters selects the base entry",
            has_doc,
            |s, p| {
                let f: pagenor_doc::cjk::CompositeFont =
                    serde_json::from_value(p.clone()).map_err(|e| bad("style.compositeFont.set", e.to_string()))?;
                if f.name.trim().is_empty()
                    || f.entries.is_empty()
                    || f.entries.len() > 1024
                    || !f.entries.iter().any(|e| e.characters.is_empty())
                    || f.entries.iter().any(|e| {
                        e.family.trim().is_empty()
                            || ![e.relative_size, e.horizontal_scale, e.vertical_scale].iter().all(|v| v.is_finite() && *v > 0.0 && *v <= 100.0)
                            || !e.baseline_shift.is_finite()
                            || e.baseline_shift.abs() > 100.0
                    })
                {
                    return Err(bad("style.compositeFont.set", "invalid name, base entry, font, scale or baseline shift"));
                }
                s.edit(|d, _| {
                    let fonts = &mut d.styles_mut().composite_fonts;
                    if let Some(old) = fonts.iter_mut().find(|old| old.name == f.name) {
                        *old = f.clone();
                    } else {
                        fonts.push(f.clone());
                    }
                    Ok(json!({"name": f.name}))
                })
            }
        ),
        cmd!(
            "style.exportTag",
            "Export Tagging",
            [],
            None,
            "{style, character?: bool, tag?: p|h1…h6|blockquote|pre|li|… (span|em|strong|code|sup|sub… for characters; \"\" = automatic), class?} → the tagging",
            has_doc,
            |s, p| {
                let name = str_param(p, "style").ok_or_else(|| bad("style.exportTag", "`style` required"))?.to_string();
                let character = p.get("character").and_then(Value::as_bool).unwrap_or(false);
                let exists = if character { s.doc()?.doc.styles.char_style(&name).is_some() } else { s.doc()?.doc.styles.para(&name).is_some() };
                if !exists {
                    return Err(bad("style.exportTag", format!("no style `{name}`")));
                }
                let key = format!("{}:{name}", if character { "c" } else { "p" });
                let (tag, class) = (str_param(p, "tag").map(str::to_string), str_param(p, "class").map(str::to_string));
                s.edit(|d, _| {
                    let st = d.styles_mut();
                    let e = st.export_tags.entry(key.clone()).or_default();
                    if let Some(t) = tag.clone() {
                        e.tag = t;
                    }
                    if let Some(c) = class.clone() {
                        e.class = c;
                    }
                    let out = serde_json::to_value(&*e).unwrap_or_default();
                    if e.tag.is_empty() && e.class.is_empty() {
                        st.export_tags.remove(&key);
                    }
                    Ok(out)
                })
            }
        ),
        cmd!("style.paragraph.apply", "Apply Paragraph Style", [], None, "{name, clearOverrides?: bool}", has_text_or_frames, apply_para),
        cmd!("style.character.apply", "Apply Character Style", [], None, "{name}", has_text_or_frames, apply_char),
        cmd!(
            "style.paragraph.redefine",
            "Redefine Paragraph Style",
            [],
            None,
            "{name?} — incorporate the first selected paragraph/character's local formatting into its paragraph style; retain character styles; one undo step",
            has_text_or_frames,
            |s, p| redefine(s, p, true)
        ),
        cmd!(
            "style.character.redefine",
            "Redefine Character Style",
            [],
            None,
            "{name?} — incorporate the first selected character's local formatting into its character style without capturing paragraph attributes; one undo step",
            has_text_or_frames,
            |s, p| redefine(s, p, false)
        ),
        cmd!(
            "style.paragraph.create",
            "New Paragraph Style…",
            [],
            None,
            "{name, basedOn?, nextStyle?, para?: {… startAt?: null = continue numbering}, chars?: {…}, fromSelection?: bool}",
            has_doc,
            create_para
        ),
        cmd!(
            "style.paragraph.edit",
            "Paragraph Style Options…",
            [],
            None,
            "{name, rename?, basedOn?, nextStyle?, para?: {… ruleAbove?/ruleBelow?: only the named rule fields change; startAt?: null = continue numbering}, chars?: {…}}",
            has_doc,
            edit_para
        ),
        cmd!("style.paragraph.delete", "Delete Paragraph Style", [], None, "{name, replaceWith?}", has_doc, delete_para),
        cmd!(
            "style.character.create",
            "New Character Style…",
            [],
            None,
            "{name, basedOn?: style | \"[None]\", chars?: {…}, fromSelection?: bool (default false)} — if true, capture the first selected character's style/local overrides (caret: typing format), then overlay chars (null unsets); only explicit fill names are validated; paragraph formatting stays inherited; no text target: chars only → {name} (made unique)",
            has_doc,
            create_char
        ),
        cmd!(
            "style.character.edit",
            "Character Style Options…",
            [],
            None,
            "{name, rename?, basedOn?: style | \"[None]\" | null, chars?: {attr: value | null (no longer set)}} — renaming updates every use",
            has_doc,
            edit_char
        ),
        cmd!("style.character.delete", "Delete Character Style", [], None, "{name, replaceWith?}", has_doc, delete_char),
        cmd!(query "style.list", "List Styles", [], None, "{} → paragraph and character style names", has_doc, |s, _| {
            let st = s.doc()?;
            Ok(json!({
                "paragraph": st.doc.styles.paragraph.iter().map(|p| &p.name).collect::<Vec<_>>(),
                "character": st.doc.styles.character.iter().map(|p| &p.name).collect::<Vec<_>>(),
                "object": st.doc.styles.object.iter().map(|p| &p.name).collect::<Vec<_>>(),
                "cell": st.doc.styles.cell.iter().map(|p| &p.name).collect::<Vec<_>>(),
                "table": st.doc.styles.table.iter().map(|p| &p.name).collect::<Vec<_>>(),
            }))
        }),
        cmd!("style.object.apply", "Apply Object Style", [], None, "{name, ids?}", super::has_selection, apply_object),
        cmd!("style.object.create", "New Object Style…", [], None, "{name, fromSelection?: true, fill?, paragraphStyle?}", has_doc, create_object),
        cmd!(
            "swatch.create",
            "New Color Swatch…",
            [],
            None,
            "{name?, color: \"#rrggbb\"|{c,m,y,k}(0..100)|[r,g,b], spot?: bool}",
            has_doc,
            create_swatch
        ),
        cmd!(
            "object.gradient",
            "Gradient",
            [],
            None,
            "{kind?: linear|radial, stops?: [{location: 0–100, color: \"#rrggbb\"|{c,m,y,k}|[r,g,b], opacity?: 0–100, midpoint?: 13–87}], reverse?: bool, angle?: degrees, from?: [x,y], to?: [x,y] (spread coords: the Gradient Swatch tool's drag), ids?} → {swatch, kind, stops} — edits the fill's gradient (an unnamed gradient unless it equals a gradient swatch)",
            super::has_selection,
            apply_gradient
        ),
        cmd!(
            "style.group",
            "Move to Group",
            [],
            None,
            "{kind: paragraph|character, names: [style names], group: \"Heads\" | \"Heads/Display\" | \"\" (out of any group)} — styles are named Group/Name; every use is renamed → {renamed: {old: new}}",
            has_doc,
            group_styles
        ),
        cmd!(
            "swatch.load",
            "Load Swatches…",
            [],
            None,
            "{path?|base64?, replace?: bool} — colour swatches from a swatch exchange (.ase) file; names already in the document are kept unless `replace` → {added, replaced}",
            has_doc,
            load_swatches
        ),
        cmd!(
            noundo "swatch.save",
            "Save Swatches for Exchange…",
            [],
            None,
            "{path?, names?: [swatch names] (default: all colour swatches)} → {base64} or writes `path` (.ase)",
            has_doc,
            save_swatches
        ),
        cmd!(
            "object.color",
            "Apply Color",
            [],
            None,
            "{color: \"#rrggbb\"|{c,m,y,k}(0..100)|[r,g,b](0..255), target?: fill|stroke, text?: bool, ids?} — an unnamed colour (not in the Swatches panel until Add to Swatches) on the selection; without ids, selected text or table-cell text takes the colour; `text`: on the selected text, or the text of the selected frames (Formatting Affects Text)",
            has_doc,
            apply_color
        ),
        cmd!(
            "swatch.addToSwatches",
            "Add to Swatches",
            [],
            None,
            "{swatch?: name (default: the selection's fill), target?: fill|stroke, name?: new name} — makes an unnamed colour a swatch",
            has_doc,
            add_to_swatches
        ),
        cmd!(
            "swatch.options",
            "Swatch Options…",
            [],
            None,
            "{name, to?: new name, nameWithValue?: bool, color?: \"#rrggbb\"|{c,m,y,k}(0..100)|[r,g,b]|{gray}(0..100), spot?: bool, tint?: 0–1 (tint swatches), base?: colour swatch (tint swatches)} → {name} — every use follows a rename; [None], [Registration], [Black] and [Paper] keep their names",
            has_doc,
            swatch_options
        ),
        cmd!("swatch.addUnnamed", "Add Unnamed Colors", [], None, "{} — every unnamed colour used becomes a swatch", has_doc, |s, _| {
            s.edit(|d, _| {
                let mut n = 0;
                for w in &mut d.swatches {
                    if w.hidden {
                        w.hidden = false;
                        n += 1;
                    }
                }
                Ok(json!({"added": n}))
            })
        }),
        cmd!(
            "swatch.delete",
            "Delete Swatch",
            [],
            None,
            "{name, replaceWith?: swatch (what used it takes this swatch instead)} → {deleted, inUse, kept: bool} — without replaceWith, a swatch in use leaves the Swatches panel but stays in the document as an unnamed colour (kept), so nothing changes colour; swatch.addUnnamed lists it again",
            has_doc,
            delete_swatch
        ),
        cmd!(query "ink.list", "Ink Manager", [], None, "{} → {allToProcess, inks: [{name, process: bool (printed as process), alias?}]} — the spot inks", has_doc, |s, _| {
            let d = &s.doc()?.doc;
            let inks: Vec<Value> = d
                .swatches
                .iter()
                .filter(|w| matches!(w.value, pagenor_color::swatch::SwatchValue::Color { color_type: pagenor_color::swatch::ColorType::Spot, .. }))
                .map(|w| {
                    let alias = d.inks.aliases.iter().find(|(a, _)| *a == w.name).map(|(_, t)| t.clone());
                    json!({"name": w.name, "process": d.inks.resolve(&w.name).1, "alias": alias})
                })
                .collect();
            Ok(json!({"allToProcess": d.inks.all_to_process, "inks": inks}))
        }),
        cmd!(
            "ink.options",
            "Ink Manager",
            [],
            None,
            "{allToProcess?: bool, ink?: spot swatch, toProcess?: bool, alias?: spot swatch | null} — output: spots to process, ink aliases",
            has_doc,
            |s, p| {
                let all = p.get("allToProcess").and_then(Value::as_bool);
                let ink = str_param(p, "ink").map(str::to_string);
                let to_process = p.get("toProcess").and_then(Value::as_bool);
                let alias = p.get("alias").cloned();
                s.edit(|d, _| {
                    if let Some(v) = all {
                        d.inks.all_to_process = v;
                    }
                    if let Some(name) = &ink {
                        let is_spot = |n: &str| {
                            d.swatch(n).is_some_and(|w| {
                                matches!(
                                    w.value,
                                    pagenor_color::swatch::SwatchValue::Color { color_type: pagenor_color::swatch::ColorType::Spot, .. }
                                )
                            })
                        };
                        if !is_spot(name) {
                            return Err(bad("ink.options", format!("`{name}` isn't a spot ink")));
                        }
                        if let Some(Value::String(to)) = &alias
                            && (!is_spot(to) || to == name)
                        {
                            return Err(bad("ink.options", format!("can't alias to `{to}`")));
                        }
                        if let Some(v) = to_process {
                            d.inks.to_process.retain(|x| x != name);
                            if v {
                                d.inks.to_process.push(name.clone());
                            }
                        }
                        match alias {
                            Some(Value::String(to)) => {
                                d.inks.aliases.retain(|(a, _)| a != name);
                                d.inks.aliases.push((name.clone(), to));
                            }
                            Some(Value::Null) => d.inks.aliases.retain(|(a, _)| a != name),
                            _ => {}
                        }
                    }
                    ok()
                })
            }
        ),
        cmd!(
            "swatch.newColorGroup",
            "New Color Group",
            [],
            None,
            "{name?, swatches?: [names]} — a Swatches panel folder (the swatches move into it) → {name}",
            has_doc,
            |s, p| {
                let names: Vec<String> = p
                    .get("swatches")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                let want = str_param(p, "name").map(str::to_string);
                s.edit(|d, _| {
                    for n in &names {
                        if d.swatch(n).is_none_or(|w| w.locked) {
                            return Err(bad("swatch.newColorGroup", format!("`{n}` can't go in a group")));
                        }
                    }
                    let taken = |n: &str| d.color_groups.iter().any(|g| g.name == n);
                    let name = match want {
                        Some(n) if taken(&n) => return Err(bad("swatch.newColorGroup", format!("a group named `{n}` exists"))),
                        Some(n) => n,
                        None => (1..=d.color_groups.len() + 1)
                            .map(|i| format!("Color Group {i}"))
                            .find(|n| !taken(n))
                            .ok_or_else(|| bad("swatch.newColorGroup", "no free group name"))?,
                    };
                    for g in &mut d.color_groups {
                        g.swatches.retain(|w| !names.contains(w));
                    }
                    d.color_groups.push(pagenor_doc::ColorGroup { name: name.clone(), swatches: names });
                    Ok(json!({"name": name}))
                })
            }
        ),
        cmd!("swatch.moveToGroup", "Move to Color Group", [], None, "{swatches: [names], group: name | null (top level)}", has_doc, |s, p| {
            let names: Vec<String> = p
                .get("swatches")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let group = str_param(p, "group").map(str::to_string);
            s.edit(|d, _| {
                if let Some(g) = &group
                    && !d.color_groups.iter().any(|x| x.name == *g)
                {
                    return Err(bad("swatch.moveToGroup", format!("no color group `{g}`")));
                }
                for g in &mut d.color_groups {
                    g.swatches.retain(|w| !names.contains(w));
                }
                if let Some(g) = group.and_then(|g| d.color_groups.iter_mut().find(|x| x.name == g)) {
                    g.swatches.extend(names.iter().filter(|n| d.swatches.iter().any(|w| w.name == **n && !w.locked)).cloned());
                }
                ok()
            })
        }),
        cmd!(
            "swatch.move",
            "Move Swatches",
            [],
            None,
            "{swatches: [names], group: name | null (top level), before: name | null (at the end)} — reorders the Swatches panel",
            has_doc,
            |s, p| {
                // Each swatch once, in the order given.
                let requested = p.get("swatches").and_then(Value::as_array).ok_or_else(|| bad("swatch.move", "expected swatch names"))?;
                if requested.is_empty() || requested.len() > 4096 || requested.iter().any(|n| n.as_str().is_none_or(|n| n.len() > 4096)) {
                    return Err(bad("swatch.move", "expected 1..4096 swatch names of at most 4096 bytes"));
                }
                let total = requested.iter().try_fold(0usize, |sum, n| sum.checked_add(n.as_str().map_or(0, str::len)));
                if total.is_none_or(|n| n > 1024 * 1024) {
                    return Err(bad("swatch.move", "swatch names exceed 1 MiB"));
                }
                for key in ["group", "before"] {
                    if p.get(key).is_some_and(|v| !v.is_null() && !v.is_string())
                        || p.get(key).and_then(Value::as_str).is_some_and(|v| v.len() > 4096)
                    {
                        return Err(bad("swatch.move", format!("`{key}` must be a name or null")));
                    }
                }
                let mut names: Vec<String> = Vec::new();
                for name in p.get("swatches").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    if !names.iter().any(|n| n == name) {
                        names.push(name.to_string());
                    }
                }
                let group = str_param(p, "group").map(str::to_string);
                let before = str_param(p, "before").map(str::to_string);
                s.edit(|d, _| {
                    if names.is_empty() {
                        return Err(bad("swatch.move", "no swatches to move"));
                    }
                    // The special swatches ([None], [Paper], [Black], [Registration]) keep their places, as InDesign's do.
                    for n in &names {
                        if d.swatch(n).is_none_or(|w| w.locked || w.hidden) {
                            return Err(bad("swatch.move", format!("`{n}` can't move")));
                        }
                    }
                    if let Some(g) = &group
                        && !d.color_groups.iter().any(|x| x.name == *g)
                    {
                        return Err(bad("swatch.move", format!("no color group `{g}`")));
                    }
                    let before = before.filter(|b| !names.contains(b));
                    // A `before` that isn't where the swatches land is a mistake to report, not a move to the end.
                    if let Some(b) = &before {
                        let found = match &group {
                            Some(g) => d.color_groups.iter().any(|x| x.name == *g && x.swatches.contains(b)),
                            None => d.swatch(b).is_some() && !d.color_groups.iter().any(|g| g.swatches.contains(b)),
                        };
                        if !found {
                            return Err(bad("swatch.move", format!("no swatch `{b}` to move before")));
                        }
                    }
                    for g in &mut d.color_groups {
                        g.swatches.retain(|w| !names.contains(w));
                    }
                    match group.and_then(|g| d.color_groups.iter_mut().find(|x| x.name == g)) {
                        Some(g) => {
                            let at = before.and_then(|b| g.swatches.iter().position(|w| *w == b)).unwrap_or(g.swatches.len());
                            g.swatches.splice(at..at, names.iter().cloned());
                        }
                        // The top level shows the swatches outside groups in the document's order.
                        None => {
                            let (mut moved, mut rest): (Vec<_>, Vec<_>) =
                                std::mem::take(&mut d.swatches).into_iter().partition(|w| names.contains(&w.name));
                            moved.sort_by_key(|w| names.iter().position(|n| *n == w.name));
                            // Never above the special swatches that lead the list.
                            let special = rest.iter().take_while(|w| w.locked).count();
                            let at = before.and_then(|b| rest.iter().position(|w| w.name == b)).unwrap_or(rest.len()).max(special);
                            rest.splice(at..at, moved);
                            d.swatches = rest;
                        }
                    }
                    ok()
                })
            }
        ),
        cmd!("swatch.ungroupColorGroup", "Ungroup Color Group", [], None, "{name} — its swatches go back to the top level", has_doc, |s, p| {
            let name = str_param(p, "name").unwrap_or("").to_string();
            s.edit(|d, _| {
                let n = d.color_groups.len();
                d.color_groups.retain(|g| g.name != name);
                if d.color_groups.len() == n {
                    return Err(bad("swatch.ungroupColorGroup", format!("no color group `{name}`")));
                }
                ok()
            })
        }),
        cmd!("swatch.renameColorGroup", "Color Group Options", [], None, "{name, to}", has_doc, |s, p| {
            let (name, to) = (str_param(p, "name").unwrap_or("").to_string(), str_param(p, "to").unwrap_or("").trim().to_string());
            s.edit(|d, _| {
                if to.is_empty() || d.color_groups.iter().any(|g| g.name == to) {
                    return Err(bad("swatch.renameColorGroup", format!("can't rename to `{to}`")));
                }
                let g = d
                    .color_groups
                    .iter_mut()
                    .find(|g| g.name == name)
                    .ok_or_else(|| bad("swatch.renameColorGroup", format!("no color group `{name}`")))?;
                g.name = to;
                ok()
            })
        }),
    ]
}

fn attrs<T: Default>(v: Option<&Value>, set: impl Fn(&mut T, &str, &Value) -> std::result::Result<(), String>) -> Result<T> {
    let mut a = T::default();
    if let Some(o) = v.and_then(Value::as_object) {
        for (k, v) in o {
            set(&mut a, k, v).map_err(|e| bad("style", e))?;
        }
    }
    Ok(a)
}

fn redefine(s: &mut Session, p: &Value, paragraph: bool) -> Result<Value> {
    let command = if paragraph { "style.paragraph.redefine" } else { "style.character.redefine" };
    let targets = super::text::format_targets_pub(s);
    let target = targets.first().ok_or_else(|| bad(command, "select text using the style to redefine"))?;
    let state = s.doc()?;
    let story = state.doc.text_story(target.story, target.cell).ok_or(pagenor_doc::DocError::NoStory(target.story))?;
    let pf = story.paras.get(story.para_at(target.range.start)).ok_or_else(|| bad(command, "no paragraph at the selection"))?;
    let cf = super::text::effective_char_format(s, target)?;
    let selected = if paragraph { &pf.style } else { &cf.style };
    let name = str_param(p, "name").unwrap_or(selected).to_string();
    if name != *selected || name == if paragraph { pagenor_doc::NO_PARA_STYLE } else { pagenor_doc::NO_CHAR_STYLE } {
        return Err(bad(command, "select text using the named style; the no-style entry cannot be redefined"));
    }
    let (base_para, base_chars) = state.doc.styles.resolve_para_style(&pf.style);
    let (resolved_para, paragraph_chars) = state.doc.styles.resolve_para(pf);
    let para_changes = base_para.delta(&resolved_para);
    let mut current = if paragraph {
        paragraph_chars.clone()
    } else {
        state.doc.styles.resolve_char(&paragraph_chars, &pagenor_doc::CharFormat { style: name.clone(), over: CharAttrs::default() })
    };
    let inherited = if paragraph { base_chars } else { current.clone() };
    // A named character style is an intentional layer, not a paragraph override to absorb.
    current.apply(&cf.over);
    let char_changes = inherited.delta(&current);
    let result = s.edit(|d, _| {
        if paragraph {
            let style = d.styles_mut().para_mut(&name).ok_or_else(|| bad(command, "paragraph style no longer exists"))?;
            style.para.merge(&para_changes);
            style.chars.merge(&char_changes);
        } else {
            let style =
                d.styles_mut().character.iter_mut().find(|st| st.name == name).ok_or_else(|| bad(command, "character style no longer exists"))?;
            style.chars.merge(&char_changes);
        }
        let styles = d.styles.clone();
        for target in &targets {
            let Some(story) = d.text_story_mut(target.story, target.cell) else { continue };
            // At a character-style caret, the sampled format belongs to the containing run
            // (the preceding run at a boundary). Normalize that source run too, otherwise its
            // old local values would mask the next edit of the redefined style.
            let mut selected_range = target.range.clone();
            if !paragraph && selected_range.is_empty() {
                let caret = selected_range.start;
                let mut start = 0usize;
                for run in &story.chars {
                    let end = start.saturating_add(run.len).min(story.len());
                    if caret < end || (caret == end && caret > start) {
                        selected_range = start..end;
                        break;
                    }
                    start = end;
                }
            }
            let end = if selected_range.is_empty() { selected_range.start } else { selected_range.end.saturating_sub(1) };
            let (first, last) = (story.para_at(selected_range.start), story.para_at(end));
            for (index, range) in story.para_ranges().into_iter().enumerate().take(last.saturating_add(1)).skip(first) {
                let Some(pf) = story.paras.get_mut(index) else { continue };
                if paragraph && pf.style != name {
                    continue;
                }
                if paragraph {
                    let (pp, cp) = styles.resolve_para(pf);
                    let (base_p, base_c) = styles.resolve_para_style(&name);
                    pf.para = base_p.delta(&pp);
                    pf.chars = base_c.delta(&cp);
                }
                let (_, base) = styles.resolve_para(pf);
                let end = range.end.saturating_add(1).min(story.len());
                let range = if paragraph { range.start..end } else { range.start.max(selected_range.start)..end.min(selected_range.end) };
                story.format_chars(range, |format| {
                    if !paragraph && format.style != name {
                        return;
                    }
                    let mut inherited = base.clone();
                    inherited.apply(&styles.char_style_attrs(&format.style));
                    let resolved = styles.resolve_char(&base, format);
                    format.over = inherited.delta(&resolved);
                });
            }
        }
        Ok(json!({"name":name}))
    });
    if result.is_ok() {
        s.typing_format = None;
    }
    result
}

fn apply_para(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("style.paragraph.apply", "missing name"))?.to_string();
    let clear = p.get("clearOverrides").and_then(Value::as_bool).unwrap_or(false);
    if s.doc()?.doc.styles.para(&name).is_none() {
        return Err(bad("style.paragraph.apply", format!("no paragraph style `{name}`")));
    }
    let targets = super::text::format_targets_pub(s);
    s.edit(|d, _| {
        let styles = d.styles.clone();
        for t in &targets {
            let r = &t.range;
            if let Some(st) = d.text_story_mut(t.story, t.cell) {
                apply_para_style(st, &styles, &name, r, clear, t.cell.is_none());
            }
        }
        ok()
    })
}

fn apply_char(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("style.character.apply", "missing name"))?.to_string();
    if s.doc()?.doc.styles.char_style(&name).is_none() {
        return Err(bad("style.character.apply", format!("no character style `{name}`")));
    }
    let targets = super::text::format_targets_pub(s);
    s.edit(|d, _| {
        let styles = d.styles.clone();
        for t in &targets {
            if let Some(st) = d.text_story_mut(t.story, t.cell) {
                if t.range.is_empty() {
                    st.format_chars(t.range.clone(), |f| f.style = name.clone());
                    continue;
                }
                apply_char_style(st, &styles, &name, &t.range);
            }
        }
        ok()
    })
}

/// In a style, `startAt: null` is Continue from Previous Number: it is stored as an explicit
/// "continue" so it also overrides a Start At the style would inherit.
fn continue_numbering(p: Option<&Value>, para: &mut ParaAttrs) {
    let explicit =
        p.and_then(Value::as_object).is_some_and(|o| o.iter().any(|(k, v)| v.is_null() && k.replace('_', "").eq_ignore_ascii_case("startAt")));
    if explicit {
        para.start_at = Some(None);
    }
}

fn create_para(s: &mut Session, p: &Value) -> Result<Value> {
    let base = str_param(p, "name").unwrap_or("Paragraph Style 1").to_string();
    let mut para: ParaAttrs = attrs(p.get("para"), |a: &mut ParaAttrs, k, v| a.set_json_over(k, v, &pagenor_doc::ParaProps::default()))?;
    continue_numbering(p.get("para"), &mut para);
    let mut chars: CharAttrs = attrs(p.get("chars"), |a: &mut CharAttrs, k, v| a.set_json(k, v))?;
    if p.get("fromSelection").and_then(Value::as_bool).unwrap_or(false)
        && let Ok(cur) = s.execute("type.selectionAttrs", &json!({}))
        && !cur.is_null()
    {
        if let Ok(pp) = serde_json::from_value::<pagenor_doc::ParaProps>(cur["para"].clone()) {
            let mut full = ParaProps_to_attrs(&pp);
            full.merge(&para);
            para = full;
        }
        if let Ok(cp) = serde_json::from_value::<pagenor_doc::CharProps>(cur["chars"].clone()) {
            let mut full = CharProps_to_attrs(&cp);
            full.merge(&chars);
            chars = full;
        }
    }
    super::text::validate_char_fill(&s.doc()?.doc, &chars, "style.paragraph.create")?;
    let based_on = str_param(p, "basedOn").map(str::to_string);
    let next = str_param(p, "nextStyle").map(str::to_string);
    s.edit(|d, _| {
        let name = Styles::unique_name(|n| d.styles.para(n).is_some(), &base);
        if let Some(b) = &based_on
            && d.styles.para(b).is_none()
        {
            return Err(bad("style.paragraph.create", format!("no style `{b}`")));
        }
        d.styles_mut().paragraph.push(ParagraphStyle { name: name.clone(), based_on, next_style: next, para, chars, shortcut: String::new() });
        Ok(json!({"name": name}))
    })
}

#[allow(non_snake_case)]
fn ParaProps_to_attrs(p: &pagenor_doc::ParaProps) -> ParaAttrs {
    pagenor_doc::ParaProps::common([p])
}
#[allow(non_snake_case)]
fn CharProps_to_attrs(p: &pagenor_doc::CharProps) -> CharAttrs {
    pagenor_doc::CharProps::common([p])
}

fn edit_para(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("style.paragraph.edit", "missing name"))?.to_string();
    let chars: CharAttrs = attrs(p.get("chars"), |a: &mut CharAttrs, k, v| a.set_json(k, v))?;
    super::text::validate_char_fill(&s.doc()?.doc, &chars, "style.paragraph.edit")?;
    let rename = str_param(p, "rename").map(str::trim).filter(|n| *n != name).map(str::to_string);
    let based = p.get("basedOn").cloned();
    if based.as_ref().is_some_and(|v| !v.is_null() && !v.is_string()) {
        return Err(bad("style.paragraph.edit", "`basedOn` is a style name or null"));
    }
    s.edit(|d, _| {
        if let Some(n) = &rename
            && (n.is_empty() || n.starts_with('[') || d.styles.para(n).is_some())
        {
            return Err(bad("style.paragraph.edit", format!("can't rename to `{n}`")));
        }
        if let Some(Value::String(b)) = &based
            && d.styles.para(b).is_none()
        {
            return Err(bad("style.paragraph.edit", format!("no paragraph style `{b}`")));
        }
        if let Some(Value::String(b)) = &based
            && d.styles.para_based_on_cycles(&name, b)
        {
            return Err(bad("style.paragraph.edit", "based-on would create a cycle"));
        }
        let (current, _) = d.styles.resolve_para_style(&name);
        let mut para: ParaAttrs = attrs(p.get("para"), |a: &mut ParaAttrs, k, v| a.set_json_over(k, v, &current))?;
        continue_numbering(p.get("para"), &mut para);
        let st = d.styles_mut().para_mut(&name).ok_or_else(|| bad("style.paragraph.edit", format!("no style `{name}`")))?;
        st.para.merge(&para);
        st.chars.merge(&chars);
        match based {
            Some(Value::String(b)) => st.based_on = Some(b),
            Some(Value::Null) => st.based_on = None,
            _ => {}
        }
        if let Some(n) = rename.clone() {
            // Every use: other styles, stories, table cells, footnotes, object styles.
            rename_style(d, true, &name, &n);
        }
        ok()
    })
}

/// Rename a paragraph or character style everywhere it's used.
fn rename_style(d: &mut pagenor_doc::Document, para: bool, from: &str, to: &str) {
    let st = d.styles_mut();
    let prefix = if para { "p" } else { "c" };
    if let Some(tag) = st.export_tags.remove(&format!("{prefix}:{from}")) {
        st.export_tags.insert(format!("{prefix}:{to}"), tag);
    }
    if para {
        if st.default_paragraph == from {
            st.default_paragraph = to.to_string();
        }
        for s in &mut st.paragraph {
            if s.name == from {
                s.name = to.to_string();
            }
            for r in [&mut s.based_on, &mut s.next_style] {
                if r.as_deref() == Some(from) {
                    *r = Some(to.to_string());
                }
            }
        }
        for o in &mut st.object {
            if o.paragraph_style.as_deref() == Some(from) {
                o.paragraph_style = Some(to.to_string());
            }
        }
    } else {
        if st.default_character == from {
            st.default_character = to.to_string();
        }
        for s in &mut st.character {
            if s.name == from {
                s.name = to.to_string();
            }
            if s.based_on.as_deref() == Some(from) {
                s.based_on = Some(to.to_string());
            }
        }
        for s in &mut st.paragraph {
            rename_char_refs(&mut s.para, from, to);
        }
        if d.footnote_options.ref_char_style == from {
            d.footnote_options.ref_char_style = to.to_string();
        }
    }
    if para && d.footnote_options.para_style == from {
        d.footnote_options.para_style = to.to_string();
    }
    if para {
        for name in [&mut d.endnote_options.para_style, &mut d.endnote_options.heading_style] {
            if name == from {
                *name = to.to_string();
            }
        }
        if let Some(toc) = &mut d.toc {
            for entry in &mut toc.entries {
                if entry.style == from {
                    entry.style = to.to_string();
                }
            }
        }
        for (name, _) in &mut d.xml.style_map {
            if name == from {
                *name = to.to_string();
            }
        }
    }
    for var in &mut d.text_variables {
        if let pagenor_doc::vars::VarKind::RunningHeader { style, character, .. } = &mut var.kind
            && *character != para
            && style == from
        {
            *style = to.to_string();
        }
    }
    for sid in d.stories.keys().copied().collect::<Vec<_>>() {
        let Some(story) = d.story_mut(sid) else { continue };
        story.for_each_text_mut(&mut |st| {
            if para {
                for f in st.paras.iter_mut().filter(|f| f.style == from) {
                    f.style = to.to_string();
                }
            } else {
                for r in st.chars.iter_mut().filter(|r| r.format.style == from) {
                    r.format.style = to.to_string();
                }
                for f in &mut st.paras {
                    rename_char_refs(&mut f.para, from, to);
                }
            }
            st.rev = st.rev.wrapping_add(1);
        });
    }
}

/// Point the nested, nested line and GREP styles of paragraph attributes at a renamed character style.
fn rename_char_refs(p: &mut ParaAttrs, from: &str, to: &str) {
    let names = p.nested_styles.iter_mut().flatten().map(|n| &mut n.style);
    let names = names.chain(p.nested_line_styles.iter_mut().flatten().map(|n| &mut n.style));
    for n in names.chain(p.grep_styles.iter_mut().flatten().map(|g| &mut g.style)) {
        if n == from {
            *n = to.to_string();
        }
    }
}

fn group_styles(s: &mut Session, p: &Value) -> Result<Value> {
    let para = match str_param(p, "kind").unwrap_or("paragraph") {
        "paragraph" => true,
        "character" => false,
        k => return Err(bad("style.group", format!("unknown kind `{k}`"))),
    };
    let names: Vec<String> =
        p.get("names").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let group = str_param(p, "group").unwrap_or("").trim_matches('/').to_string();
    s.edit(|d, _| {
        let mut renamed = serde_json::Map::new();
        for n in &names {
            if n.starts_with('[') {
                return Err(bad("style.group", format!("`{n}` is built in")));
            }
            let exists = if para { d.styles.para(n).is_some() } else { d.styles.character.iter().any(|c| c.name == *n) };
            if !exists {
                return Err(bad("style.group", format!("no style `{n}`")));
            }
            let base = n.rsplit('/').next().unwrap_or(n);
            let mut to = if group.is_empty() { base.to_string() } else { format!("{group}/{base}") };
            let taken = |d: &pagenor_doc::Document, x: &str| {
                if para { d.styles.para(x).is_some() } else { d.styles.character.iter().any(|c| c.name == x) }
            };
            if to != *n {
                to = Styles::unique_name(|x| taken(d, x), &to);
                rename_style(d, para, n, &to);
                renamed.insert(n.clone(), json!(to));
            }
        }
        Ok(json!({"renamed": renamed}))
    })
}

fn delete_para(s: &mut Session, p: &Value) -> Result<Value> {
    delete_style(s, p, true)
}

fn create_char(s: &mut Session, p: &Value) -> Result<Value> {
    let base = str_param(p, "name").unwrap_or("Character Style 1").to_string();
    let mut chars: CharAttrs = attrs(p.get("chars"), |a: &mut CharAttrs, k, v| a.set_json(k, v))?;
    // Validate caller-supplied fills; captured formatting may retain a deleted swatch name.
    super::text::validate_char_fill(&s.doc()?.doc, &chars, "style.character.create")?;
    if p.get("fromSelection").and_then(Value::as_bool).unwrap_or(false)
        && let Some(target) = super::text::format_targets_pub(s).first()
    {
        let st = s.doc()?;
        let story = st.doc.text_story(target.story, target.cell).ok_or(pagenor_doc::DocError::NoStory(target.story))?;
        // Match paragraph fromSelection's first-character/caret policy, but keep paragraph
        // attributes inherited instead of freezing the fully resolved character properties.
        let format = if target.range.is_empty() {
            super::text::story_typing_format(story, target.range.start, target.cell.is_none()).into_owned()
        } else {
            story.format_after(target.range.start).clone()
        };
        let mut captured = st.doc.styles.char_style_attrs(&format.style);
        captured.merge(&format.over);
        // Replay the explicit fields so null clears a captured value rather than looking absent.
        if let Some(overrides) = p.get("chars").and_then(Value::as_object) {
            for (key, value) in overrides {
                captured.set_json(key, value).map_err(|e| bad("style", e))?;
            }
        }
        chars = captured;
    }
    // Based on [None] is based on nothing.
    let based_on = str_param(p, "basedOn").filter(|b| *b != pagenor_doc::NO_CHAR_STYLE).map(str::to_string);
    s.edit(|d, _| {
        if let Some(b) = &based_on
            && d.styles.char_style(b).is_none()
        {
            return Err(bad("style.character.create", format!("no character style `{b}`")));
        }
        let name = Styles::unique_name(|n| d.styles.char_style(n).is_some(), &base);
        d.styles_mut().character.push(CharacterStyle { name: name.clone(), based_on, chars, shortcut: String::new() });
        Ok(json!({"name": name}))
    })
}

fn edit_char(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("style.character.edit", "missing name"))?.to_string();
    if name == pagenor_doc::NO_CHAR_STYLE {
        return Err(bad("style.character.edit", "[None] can't be edited"));
    }
    let chars: CharAttrs = attrs(p.get("chars"), |a: &mut CharAttrs, k, v| a.set_json(k, v))?;
    super::text::validate_char_fill(&s.doc()?.doc, &chars, "style.character.edit")?;
    // `null` unsets an attribute (the style no longer sets it).
    let unset: Vec<String> = p
        .get("chars")
        .and_then(Value::as_object)
        .map(|o| o.iter().filter(|(_, v)| v.is_null()).map(|(k, _)| k.clone()).collect())
        .unwrap_or_default();
    let rename = str_param(p, "rename").filter(|n| *n != name).map(|n| n.trim().to_string());
    let based: Option<Option<String>> = match p.get("basedOn") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(b)) if b == pagenor_doc::NO_CHAR_STYLE => Some(None),
        Some(Value::String(b)) => Some(Some(b.clone())),
        Some(_) => return Err(bad("style.character.edit", "`basedOn` is a style name or null")),
    };
    s.edit(|d, _| {
        if let Some(Some(b)) = &based {
            if d.styles.char_style(b).is_none() {
                return Err(bad("style.character.edit", format!("no character style `{b}`")));
            }
            if d.styles.char_based_on_cycles(&name, b) {
                return Err(bad("style.character.edit", "based-on would create a cycle"));
            }
        }
        if let Some(n) = &rename
            && (n.is_empty() || n.starts_with('[') || d.styles.char_style(n).is_some())
        {
            return Err(bad("style.character.edit", format!("can't rename to `{n}`")));
        }
        let st = d.styles_mut().char_style_mut(&name).ok_or_else(|| bad("style.character.edit", format!("no character style `{name}`")))?;
        st.chars.merge(&chars);
        for k in &unset {
            st.chars.set_json(k, &Value::Null).map_err(|e| bad("style.character.edit", e))?;
        }
        if let Some(b) = based.clone() {
            st.based_on = b;
        }
        if let Some(n) = &rename {
            // Every use: other styles, stories, table cells, nested and GREP styles, footnotes.
            rename_style(d, false, &name, n);
        }
        ok()
    })
}

fn delete_char(s: &mut Session, p: &Value) -> Result<Value> {
    delete_style(s, p, false)
}

fn delete_style(s: &mut Session, p: &Value, para: bool) -> Result<Value> {
    let command = if para { "style.paragraph.delete" } else { "style.character.delete" };
    let name = str_param(p, "name").ok_or_else(|| bad(command, "missing name"))?.to_string();
    let default = if para { pagenor_doc::BASIC_PARAGRAPH } else { pagenor_doc::NO_CHAR_STYLE };
    let replacement = str_param(p, "replaceWith").unwrap_or(default).to_string();
    if name.starts_with('[') {
        return Err(bad(command, "built-in styles can't be deleted"));
    }
    let styles = &s.doc()?.doc.styles;
    let exists = |n: &str| if para { styles.para(n).is_some() } else { styles.char_style(n).is_some() };
    if !exists(&name) || !exists(&replacement) || name == replacement {
        return Err(bad(command, "the style and a different replacement style must exist"));
    }
    let cycle = if para { styles.para_based_on_cycles(&name, &replacement) } else { styles.char_based_on_cycles(&name, &replacement) };
    if cycle {
        return Err(bad(command, "replacement cannot inherit from the deleted style"));
    }
    s.edit(|d, _| {
        let styles = d.styles_mut();
        if para {
            styles.paragraph.retain(|x| x.name != name);
        } else {
            styles.character.retain(|x| x.name != name);
        }
        styles.export_tags.remove(&format!("{}:{name}", if para { "p" } else { "c" }));
        // The definition is gone before rewriting uses, so the replacement is never duplicated.
        rename_style(d, para, &name, &replacement);
        ok()
    })
}

fn create_swatch(s: &mut Session, p: &Value) -> Result<Value> {
    let c = p.get("color").ok_or_else(|| bad("swatch.create", "missing color"))?;
    let color = parse_color(c).ok_or_else(|| bad("swatch.create", "bad color"))?;
    let spot = p.get("spot").and_then(Value::as_bool).unwrap_or(false);
    let name = str_param(p, "name").map(str::to_string).unwrap_or_else(|| value_name(color));
    s.edit(|d, _| {
        let name = Styles::unique_name(|n| d.swatch(n).is_some(), &name);
        d.swatches.push(Swatch {
            name: name.clone(),
            value: SwatchValue::Color { color, color_type: if spot { pagenor_color::ColorType::Spot } else { pagenor_color::ColorType::Process } },
            locked: false,
            named: true,
            hidden: false,
        });
        Ok(json!({"name": name}))
    })
}

pub fn parse_color(v: &Value) -> Option<pagenor_color::Color> {
    use pagenor_color::Color;
    match v {
        Value::String(s) => Color::from_hex(s),
        // Choose one scale for the complete colour. A small channel remains a small
        // percentage/byte component when another channel establishes those units.
        Value::Array(a) if a.len() >= 3 => {
            let v = [a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?];
            let scale = if v.iter().any(|&x| x > 1.0) { 255.0 } else { 1.0 };
            if !v.iter().all(|x| x.is_finite() && (0.0..=scale).contains(x)) {
                return None;
            }
            Some(Color::rgb((v[0] / scale) as f32, (v[1] / scale) as f32, (v[2] / scale) as f32))
        }
        Value::Object(o) => {
            let g = |k: &str| o.get(k).and_then(Value::as_f64);
            if o.contains_key("gray") {
                let gray = g("gray")?;
                let scale = if gray > 1.0 { 100.0 } else { 1.0 };
                return (gray.is_finite() && (0.0..=scale).contains(&gray)).then(|| Color::gray((gray / scale) as f32));
            }
            let v = [g("c")?, g("m")?, g("y")?, g("k")?];
            let scale = if v.iter().any(|&x| x > 1.0) { 100.0 } else { 1.0 };
            if !v.iter().all(|x| x.is_finite() && (0.0..=scale).contains(x)) {
                return None;
            }
            Some(Color::cmyk((v[0] / scale) as f32, (v[1] / scale) as f32, (v[2] / scale) as f32, (v[3] / scale) as f32))
        }
        _ => None,
    }
}

fn apply_object(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("style.object.apply", "missing name"))?.to_string();
    let os = s.doc()?.doc.styles.object_style(&name).cloned().ok_or_else(|| bad("style.object.apply", format!("no object style `{name}`")))?;
    let ids = super::targets(s, p)?;
    s.edit(|d, _| {
        let mut stories = Vec::new();
        for id in &ids {
            let Some(it) = d.item_mut(*id) else { continue };
            it.object_style = name.clone();
            if let Some(f) = &os.fill {
                it.fill = f.clone();
            }
            if let Some(st) = &os.stroke {
                it.stroke = st.clone();
            }
            if let Some(tf) = it.text_frame_mut() {
                if let Some(o) = &os.text_frame {
                    tf.options = o.clone();
                }
                stories.push(tf.story);
            }
        }
        if let Some(ps) = &os.paragraph_style {
            for sid in stories {
                if let Some(st) = d.story_mut(sid) {
                    let len = st.len();
                    st.format_paras(0..len, |f| f.style = ps.clone());
                }
            }
        }
        Ok(Value::Null)
    })
}

fn create_object(s: &mut Session, p: &Value) -> Result<Value> {
    let base = str_param(p, "name").unwrap_or("Object Style 1").to_string();
    let from_sel = p.get("fromSelection").and_then(Value::as_bool).unwrap_or(true);
    let src = if from_sel { s.doc()?.selection.items.first().and_then(|i| s.doc().ok()?.doc.item(*i).cloned()) } else { None };
    let mut os = pagenor_doc::ObjectStyle::default();
    if let Some(it) = &src {
        os.fill = Some(it.fill.clone());
        os.stroke = Some(it.stroke.clone());
        os.text_frame = it.text_frame().map(|t| t.options.clone());
    }
    if let Some(sw) = str_param(p, "fill") {
        os.fill = Some(pagenor_doc::Fill::swatch(sw));
    }
    if let Some(ps) = str_param(p, "paragraphStyle") {
        os.paragraph_style = Some(ps.to_string());
    }
    s.edit(|d, _| {
        let name = Styles::unique_name(|n| d.styles.object_style(n).is_some(), &base);
        os.name = name.clone();
        d.styles_mut().object.push(os.clone());
        Ok(json!({"name": name}))
    })
}

/// The swatch name of a colour value ("C=… M=… Y=… K=…" / "R=… G=… B=…").
fn value_name(color: pagenor_color::Color) -> String {
    pagenor_color::swatch::value_name(color)
}

fn load_swatches(s: &mut Session, p: &Value) -> Result<Value> {
    let bytes = match (str_param(p, "path"), str_param(p, "base64")) {
        (_, Some(b)) => super::file::base64_decode(b),
        (Some(path), None) => std::fs::read(path).map_err(|e| bad("swatch.load", format!("{path}: {e}")))?,
        _ => return Err(bad("swatch.load", "give `path` or `base64`")),
    };
    let incoming = pagenor_color::ase::read(&bytes).map_err(|e| bad("swatch.load", e.to_string()))?;
    let replace = p.get("replace").and_then(Value::as_bool).unwrap_or(false);
    s.edit(|d, _| {
        // The position of the first swatch with each name, kept up to date as the file's colors are added.
        let mut at: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for (i, x) in d.swatches.iter().enumerate() {
            at.entry(x.name.clone()).or_insert(i);
        }
        let (mut added, mut replaced) = (0, 0);
        for w in incoming {
            match at.get(&w.name).and_then(|&i| d.swatches.get_mut(i)) {
                Some(x) if x.locked => {}
                Some(x) => {
                    if replace {
                        x.value = w.value;
                        x.hidden = false;
                        replaced += 1;
                    }
                }
                None => {
                    at.insert(w.name.clone(), d.swatches.len());
                    d.swatches.push(w);
                    added += 1;
                }
            }
        }
        Ok(json!({"added": added, "replaced": replaced}))
    })
}

fn save_swatches(s: &mut Session, p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let names: Option<Vec<String>> =
        p.get("names").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());
    let chosen: Vec<Swatch> = d.swatches.iter().filter(|w| names.as_ref().is_none_or(|n| n.contains(&w.name))).cloned().collect();
    let bytes = pagenor_color::ase::write(&chosen);
    match str_param(p, "path") {
        Some(path) => {
            #[cfg(not(target_arch = "wasm32"))]
            {
                crate::write_atomic(std::path::Path::new(path), &bytes).map_err(|e| bad("swatch.save", format!("{path}: {e}")))?;
                Ok(json!({"path": path, "bytes": bytes.len()}))
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _ = path;
                Err(bad("swatch.save", "no file system on the web; omit path to retrieve the bytes"))
            }
        }
        None => Ok(json!({"base64": super::file::base64_encode(&bytes)})),
    }
}

fn gradient_json(name: &str, g: &pagenor_color::Gradient) -> Value {
    let stops: Vec<Value> = g
        .stops
        .iter()
        .map(|s| json!({"location": (s.offset as f64 * 1000.0).round() / 10.0, "color": s.color.to_hex(), "opacity": (s.opacity * 100.0).round(), "midpoint": (s.midpoint * 100.0).round()}))
        .collect();
    json!({"swatch": name, "kind": if g.kind == pagenor_color::GradientKind::Radial { "radial" } else { "linear" }, "stops": stops})
}

fn apply_gradient(s: &mut Session, p: &Value) -> Result<Value> {
    use pagenor_color::{GradientKind, GradientStop};
    let kind = match str_param(p, "kind") {
        Some("radial") => Some(GradientKind::Radial),
        Some("linear") => Some(GradientKind::Linear),
        Some(k) => return Err(bad("object.gradient", format!("unknown kind {k}"))),
        None => None,
    };
    let stops = match p.get("stops").and_then(Value::as_array) {
        Some(a) => {
            let mut v = Vec::new();
            for st in a {
                let color = st.get("color").and_then(parse_color).ok_or_else(|| bad("object.gradient", "a stop needs a color"))?;
                let pct = |k: &str, d: f64| st.get(k).and_then(Value::as_f64).unwrap_or(d).clamp(0.0, 100.0) as f32 / 100.0;
                v.push(GradientStop {
                    offset: pct("location", 0.0),
                    color,
                    opacity: pct("opacity", 100.0),
                    midpoint: pct("midpoint", 50.0).clamp(0.13, 0.87),
                });
            }
            if v.len() < 2 {
                return Err(bad("object.gradient", "a gradient needs at least two stops"));
            }
            Some(v)
        }
        None => None,
    };
    let reverse = p.get("reverse").and_then(Value::as_bool).unwrap_or(false);
    let angle = p.get("angle").and_then(Value::as_f64);
    let (from, to) = (super::point_param(p, "from"), super::point_param(p, "to"));
    let ids = super::targets(s, p)?;
    s.edit(|d, _| {
        let mut out = Value::Null;
        for id in &ids {
            let Some(it) = d.item(*id) else { continue };
            let cur_name = it.fill.swatch.clone();
            let cur = pagenor_color::swatch::resolve_gradient(&d.swatches, &cur_name).cloned();
            let mut g = cur.clone().unwrap_or_default();
            if let Some(k) = kind {
                g.kind = k;
            }
            if let Some(st) = &stops {
                g.stops = st.clone();
                g.sort();
            }
            if reverse {
                g.reverse();
            }
            // Keep the swatch while the gradient is unchanged, else reuse an equal gradient swatch
            // or add an unnamed one.
            let name = if cur.as_ref() == Some(&g) {
                cur_name
            } else if let Some(w) = d.swatches.iter().find(|w| matches!(&w.value, SwatchValue::Gradient { gradient } if *gradient == g)) {
                w.name.clone()
            } else {
                let name = Styles::unique_name(|n| d.swatch(n).is_some(), "Gradient");
                d.swatches.push(Swatch {
                    name: name.clone(),
                    value: SwatchValue::Gradient { gradient: g.clone() },
                    locked: false,
                    named: false,
                    hidden: true,
                });
                name
            };
            let inv = d.find(*id).map(|l| d.parent_xf(&l)).zip(d.item(*id).map(|i| i.xf)).map(|(pxf, xf)| (pxf * xf).inverse());
            let Some(it) = d.item_mut(*id) else { continue };
            it.fill.swatch = name.clone();
            it.fill.tint = 1.0;
            if let Some(a) = angle {
                it.fill.gradient_angle = Some(a);
                it.fill.gradient_vector = None;
            }
            if let (Some(a), Some(b), Some(inv)) = (from, to, inv) {
                let (a, b) = (inv * a, inv * b);
                if (b - a).hypot() > 1e-6 {
                    it.fill.gradient_vector = Some([a.x, a.y, b.x, b.y]);
                }
            }
            if out.is_null() {
                out = gradient_json(&name, &g);
            }
        }
        Ok(out)
    })
}

fn has_color_target(s: &Session) -> std::result::Result<(), String> {
    super::has_selection(s).or_else(|e| match s.active() {
        Some(d) if d.selection.text.is_some() || d.selection.cells.is_some() => Ok(()),
        _ => Err(e),
    })
}

fn apply_color(s: &mut Session, p: &Value) -> Result<Value> {
    let color = p.get("color").and_then(parse_color).ok_or_else(|| bad("object.color", "missing or bad color"))?;
    let stroke = str_param(p, "target") == Some("stroke");
    let selection = &s.doc()?.selection;
    let explicit = p.get("ids").is_some() || p.get("id").is_some();
    let text = p.get("text").and_then(Value::as_bool).unwrap_or(false) || (!explicit && (selection.text.is_some() || selection.cells.is_some()));
    let (ids, texts) = if text { (vec![], super::text::format_targets_pub(s)) } else { (super::targets(s, p)?, vec![]) };
    // A caret: the colour is for the next typing (once the swatch exists).
    let new_object = !text && super::object::nothing_targeted(s, p)?;
    if !new_object {
        has_color_target(s).map_err(|e| bad("object.color", e))?;
    }
    if text && texts.is_empty() {
        return Err(bad("object.color", "select the text to colour"));
    }
    if !text && !new_object && (ids.is_empty() || ids.iter().any(|id| s.active().is_none_or(|st| st.doc.item(*id).is_none()))) {
        return Err(bad("object.color", "select existing objects to colour"));
    }
    let caret = matches!(texts.as_slice(), [t] if t.range.is_empty());
    let r = s.edit(|d, _| {
        // Reuse a swatch holding exactly this colour, else add an unnamed one.
        let existing = d
            .swatches
            .iter()
            .find(|w| matches!(&w.value, SwatchValue::Color { color: c, color_type: pagenor_color::ColorType::Process } if *c == color))
            .map(|w| w.name.clone());
        let name = match existing {
            Some(n) => n,
            None => {
                let name = Styles::unique_name(|n| d.swatch(n).is_some(), &value_name(color));
                d.swatches.push(Swatch {
                    name: name.clone(),
                    value: SwatchValue::Color { color, color_type: pagenor_color::ColorType::Process },
                    locked: false,
                    named: false,
                    hidden: true,
                });
                name
            }
        };
        if new_object {
            let c = &mut d.settings.new_object;
            if stroke {
                c.stroke = name.clone();
                c.stroke_tint = 1.0;
            } else {
                c.fill = name.clone();
                c.fill_tint = 1.0;
            }
        }
        for id in &ids {
            if let Some(it) = d.item_mut(*id) {
                if stroke {
                    it.stroke.swatch = name.clone();
                    it.stroke.tint = 1.0;
                } else {
                    it.fill.swatch = name.clone();
                    it.fill.tint = 1.0;
                }
            }
        }
        if !caret {
            let a = if stroke {
                CharAttrs { stroke: Some(name.clone()), stroke_tint: Some(1.0), ..Default::default() }
            } else {
                CharAttrs { fill: Some(name.clone()), fill_tint: Some(1.0), ..Default::default() }
            };
            super::text::apply_char_attrs(d, &texts, &a, &[]);
        }
        Ok(json!({"swatch": name}))
    })?;
    if caret && let Some(name) = r.get("swatch").cloned() {
        let attrs = if stroke { json!({"stroke": name, "strokeTint": 1.0}) } else { json!({"fill": name, "fillTint": 1.0}) };
        super::text::format_chars(s, &attrs)?;
    }
    Ok(r)
}

fn add_to_swatches(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let name = match str_param(p, "swatch") {
        Some(n) => n.to_string(),
        None => {
            let id = st.selection.items.first().copied().ok_or_else(|| bad("swatch.addToSwatches", "select an object or give `swatch`"))?;
            let it = st.doc.item(id).ok_or_else(|| bad("swatch.addToSwatches", "no such item"))?;
            if str_param(p, "target") == Some("stroke") { it.stroke.swatch.clone() } else { it.fill.swatch.clone() }
        }
    };
    let rename = str_param(p, "name").map(str::to_string);
    s.edit(|d, _| {
        let w = d.swatches.iter_mut().find(|w| w.name == name).ok_or_else(|| bad("swatch.addToSwatches", format!("no swatch `{name}`")))?;
        if w.locked {
            return Err(bad("swatch.addToSwatches", "special swatches are already listed"));
        }
        w.hidden = false;
        let Some(new) = rename.filter(|n| *n != name) else { return Ok(json!({"name": name})) };
        if d.swatches.iter().any(|w| w.name == new) {
            return Err(bad("swatch.addToSwatches", format!("a swatch named `{new}` exists")));
        }
        let w = d.swatches.iter_mut().find(|w| w.name == name).ok_or_else(|| bad("swatch.addToSwatches", format!("no swatch `{name}`")))?;
        w.name = new.clone();
        w.named = true;
        d.rename_swatch_refs(&name, &new);
        Ok(json!({"name": new}))
    })
}

/// Swatch Options: rename, Name with Color Value, colour type and value, a tint swatch's tint
/// and base — one undo step. Every use of the swatch follows a rename.
fn swatch_options(s: &mut Session, p: &Value) -> Result<Value> {
    const ID: &str = "swatch.options";
    let name = str_param(p, "name").ok_or_else(|| bad(ID, "missing name"))?.to_string();
    let to = str_param(p, "to").map(|n| n.trim().to_string());
    let with_value = p.get("nameWithValue").and_then(Value::as_bool);
    let color = match p.get("color") {
        Some(c) => Some(parse_color(c).ok_or_else(|| bad(ID, "bad color"))?),
        None => None,
    };
    let spot = p.get("spot").and_then(Value::as_bool);
    let tint = match p.get("tint") {
        Some(v) => Some(v.as_f64().filter(|t| t.is_finite() && (0.0..=1.0).contains(t)).ok_or_else(|| bad(ID, "tint is 0–1"))? as f32),
        None => None,
    };
    let base = str_param(p, "base").map(str::to_string);
    s.edit(|d, _| {
        let w = d.swatch(&name).cloned().ok_or_else(|| bad(ID, format!("no swatch `{name}`")))?;
        let mut w2 = w.clone();
        if w.locked {
            if to.as_ref().is_some_and(|t| *t != name) || with_value == Some(true) {
                return Err(bad(ID, format!("`{name}` can't be renamed")));
            }
            match (&mut w2.value, color) {
                (_, None) => {}
                (SwatchValue::Paper { color: c }, Some(new)) => *c = new,
                _ => return Err(bad(ID, format!("`{name}` can't be edited"))),
            }
            if spot.is_some() || tint.is_some() || base.is_some() {
                return Err(bad(ID, format!("`{name}` can't be edited")));
            }
        } else {
            match &mut w2.value {
                SwatchValue::Color { color: c, color_type } => {
                    if let Some(new) = color {
                        *c = new;
                    }
                    if let Some(sp) = spot {
                        *color_type = if sp { pagenor_color::ColorType::Spot } else { pagenor_color::ColorType::Process };
                    }
                    if tint.is_some() || base.is_some() {
                        return Err(bad(ID, "only tint swatches have a tint"));
                    }
                }
                SwatchValue::Tint { base: b, tint: t } => {
                    if color.is_some() || spot.is_some() {
                        return Err(bad(ID, "a tint swatch takes its colour from its base"));
                    }
                    if let Some(v) = tint {
                        *t = v;
                    }
                    if let Some(nb) = &base {
                        if !d.swatch(nb).is_some_and(|x| matches!(x.value, SwatchValue::Color { .. })) || *nb == name {
                            return Err(bad(ID, format!("`{nb}` isn't a colour swatch")));
                        }
                        *b = nb.clone();
                    }
                }
                _ => {
                    if color.is_some() || spot.is_some() || tint.is_some() || base.is_some() {
                        return Err(bad(ID, format!("`{name}` only takes a name here")));
                    }
                }
            }
            // Name with Color Value: the name is the colour's values and tracks later edits.
            let auto = with_value.unwrap_or(!w.named && to.as_ref().is_none_or(|t| *t == name));
            let derived = match (&w2.value, auto) {
                (SwatchValue::Color { color, .. }, true) => Some(value_name(*color)),
                _ => None,
            };
            match derived {
                Some(n) => {
                    w2.name = n;
                    w2.named = false;
                }
                None => {
                    if let Some(t) = &to {
                        if t.is_empty() {
                            return Err(bad(ID, "a swatch needs a name"));
                        }
                        w2.name = t.clone();
                    }
                    if with_value == Some(false) || w2.name != name {
                        w2.named = true;
                    }
                }
            }
            if w2.name != name && d.swatch(&w2.name).is_some() {
                return Err(bad(ID, format!("a swatch named `{}` exists", w2.name)));
            }
        }
        let new = w2.name.clone();
        let slot = d.swatches.iter_mut().find(|x| x.name == name).ok_or_else(|| bad(ID, format!("no swatch `{name}`")))?;
        *slot = w2;
        d.rename_swatch_refs(&name, &new);
        Ok(json!({"name": new}))
    })
}

#[cfg(test)]
mod color_tests {
    #[test]
    fn percent_components_at_most_one_stay_percent() {
        use pagenor_color::Color;
        // {"c": 0.7, ..., "y": 12.2} is a pale cream (C 0.7 %, Y 12.2 %), not C 70 %.
        let Some(Color::Cmyk { c, m, y, k }) = parse_color(&json!({"c": 0.7, "m": 0, "y": 12.2, "k": 0})) else { panic!("not CMYK") };
        assert!((c - 0.007).abs() < 1e-6 && m == 0.0 && (y - 0.122).abs() < 1e-6 && k == 0.0, "got {c} {m} {y} {k}");
        // Fractions (every component within 0..1) keep working.
        let Some(Color::Cmyk { c, k, .. }) = parse_color(&json!({"c": 0.5, "m": 0, "y": 0, "k": 1})) else { panic!("not CMYK") };
        assert!((c - 0.5).abs() < 1e-6 && (k - 1.0).abs() < 1e-6);
        // RGB arrays follow the same rule: [1, 128, 255] is 0..255.
        let Some(Color::Rgb { r, g, b }) = parse_color(&json!([1, 128, 255])) else { panic!("not RGB") };
        assert!((r - 1.0 / 255.0).abs() < 1e-6 && (g - 128.0 / 255.0).abs() < 1e-6 && (b - 1.0).abs() < 1e-6);
    }

    use super::*;

    fn fill_session() -> Session {
        let mut session = Session::new();
        session.execute("file.new", &json!({})).unwrap();
        let frame = session.execute("frame.create", &json!({"rect": [0, 0, 200, 100], "content": "text", "text": "Hi"})).unwrap();
        session.execute("text.select", &json!({"story": frame["story"], "anchor": 0, "focus": 2})).unwrap();
        session.execute("style.paragraph.create", &json!({"name": "Existing"})).unwrap();
        session.execute("style.character.create", &json!({"name": "Existing"})).unwrap();
        session.execute("type.char", &json!({"size": 18})).unwrap();
        session.execute("edit.undo", &json!({})).unwrap();
        session
    }

    fn assert_fill_rejected(session: &mut Session, command: &str, params: Value) {
        let before = session.doc().unwrap().clone();
        let journal = session.journal.clone();
        let fill = params
            .pointer("/chars/fill")
            .or_else(|| params.pointer("/attrs/fill"))
            .or_else(|| params.get("fill"))
            .and_then(Value::as_str)
            .unwrap_or("Missing Ink");

        let result = session.execute(command, &params);

        match result {
            Err(crate::EngineError::BadParams { cmd, msg }) => {
                assert_eq!(cmd, command);
                assert!(msg.contains(fill), "{msg}");
                assert!(msg.contains("swatch.create") && msg.contains("returned name"), "{msg}");
            }
            other => panic!("expected BadParams for {command}, got {other:?}"),
        }
        let after = session.doc().unwrap();
        assert!(std::sync::Arc::ptr_eq(&before.doc, &after.doc));
        assert_eq!(before.selection, after.selection);
        assert_eq!(before.revision, after.revision);
        assert_eq!(format!("{:?}", before.history), format!("{:?}", after.history));
        assert_eq!(journal, session.journal);
    }

    #[test]
    fn char_fill_rejects_unknown_flat_and_nested_names_when_formatting() {
        for fill in ["Missing Ink", "#ff0000", "[black]", " [Black]"] {
            for params in [json!({"fill": fill, "size": 24}), json!({"attrs": {"fill": fill, "size": 24}})] {
                let mut session = fill_session();
                assert_fill_rejected(&mut session, "type.char", params);
            }
        }
    }

    #[test]
    fn char_fill_rejects_unknown_names_when_creating_or_editing_styles() {
        for command in ["style.paragraph.create", "style.paragraph.edit", "style.character.create", "style.character.edit"] {
            for fill in ["Missing Ink", "#ff0000"] {
                let mut session = fill_session();
                session.execute("style.paragraph.apply", &json!({"name": "Existing"})).unwrap();
                session.execute("style.character.apply", &json!({"name": "Existing"})).unwrap();
                assert_fill_rejected(&mut session, command, json!({"name": "Existing", "rename": "Renamed", "chars": {"fill": fill, "size": 24}}));
            }
        }
    }

    #[test]
    fn char_fill_rejects_inherited_unknown_name_when_creating_from_selection() {
        let mut session = fill_session();
        session
            .edit(|document, selection| {
                let selected = selection.text.unwrap();
                document.story_mut(selected.story).unwrap().format_chars(selected.range(), |format| format.over.fill = Some("Missing Ink".into()));
                Ok(())
            })
            .unwrap();

        assert_fill_rejected(&mut session, "style.paragraph.create", json!({"name": "Inherited", "fromSelection": true}));
    }

    #[test]
    fn char_fill_accepts_valid_override_when_selection_has_unknown_name() {
        let mut session = fill_session();
        session
            .edit(|document, selection| {
                let selected = selection.text.unwrap();
                document.story_mut(selected.story).unwrap().format_chars(selected.range(), |format| format.over.fill = Some("Missing Ink".into()));
                Ok(())
            })
            .unwrap();

        session.execute("style.paragraph.create", &json!({"name": "Override", "fromSelection": true, "chars": {"fill": "[Paper]"}})).unwrap();

        assert_eq!(session.doc().unwrap().doc.styles.para("Override").unwrap().chars.fill.as_deref(), Some("[Paper]"));
    }

    #[test]
    fn char_fill_rejects_unknown_name_when_changing_text_even_without_output() {
        for (find, change) in [("Hi", "Bye"), ("Hi", ""), ("Absent", "Bye")] {
            for fill in ["Missing Ink", "#ff0000"] {
                let mut session = fill_session();
                assert_fill_rejected(&mut session, "find.change", json!({"find": find, "change": change, "attrs": {"fill": fill}}));
            }
        }
    }

    #[test]
    fn char_fill_preserves_exact_registered_names_when_used_at_all_boundaries() {
        for fill in ["Brand Ink", "#ff0000", "[None]", "[Black]"] {
            let mut session = fill_session();
            if !fill.starts_with('[') {
                let created = session.execute("swatch.create", &json!({"name": fill, "color": "#108080"})).unwrap();
                assert_eq!(created["name"], fill);
            }
            for params in [json!({"fill": fill}), json!({"attrs": {"fill": fill}})] {
                session.execute("type.char", &params).unwrap();
                assert_eq!(session.execute("type.selectionAttrs", &json!({})).unwrap()["chars"]["fill"], fill);
            }
            for kind in ["paragraph", "character"] {
                session.execute(&format!("style.{kind}.create"), &json!({"name": "Colored", "chars": {"fill": fill}})).unwrap();
                session.execute(&format!("style.{kind}.edit"), &json!({"name": "Existing", "chars": {"fill": fill}})).unwrap();
                let document = &session.doc().unwrap().doc;
                for name in ["Colored", "Existing"] {
                    let attrs = if kind == "paragraph" {
                        &document.styles.para(name).unwrap().chars
                    } else {
                        &document.styles.char_style(name).unwrap().chars
                    };
                    assert_eq!(attrs.fill.as_deref(), Some(fill));
                }
            }
            assert_eq!(session.execute("find.change", &json!({"find": "Hi", "change": "Bye", "attrs": {"fill": fill}})).unwrap()["count"], 1);
            let selected = session.doc().unwrap().selection.text.unwrap();
            let story = session.doc().unwrap().doc.story(selected.story).unwrap();
            assert_eq!(story.text, "Bye");
            assert_eq!(story.format_after(0).over.fill.as_deref(), Some(fill));
        }
    }

    #[test]
    fn char_fill_accepts_omitted_and_null_attributes_when_used_at_all_boundaries() {
        for chars in [json!({"size": 18}), json!({"fill": null})] {
            let mut session = fill_session();
            session.execute("type.char", &json!({"attrs": chars})).unwrap();
            for kind in ["paragraph", "character"] {
                session.execute(&format!("style.{kind}.create"), &json!({"name": "Nullable", "chars": chars})).unwrap();
                session.execute(&format!("style.{kind}.edit"), &json!({"name": "Existing", "chars": chars})).unwrap();
            }
            assert_eq!(session.execute("find.change", &json!({"find": "Hi", "change": "Bye", "attrs": chars})).unwrap()["count"], 1);
        }
    }

    #[test]
    fn style_groups_rename_every_use() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Head"})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Sub", "basedOn": "Head"})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "Hi"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 2})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "Head"})).unwrap();
        let r = s.execute("style.group", &json!({"kind": "paragraph", "names": ["Head", "Sub"], "group": "Titles"})).unwrap();
        assert_eq!(r["renamed"]["Head"], "Titles/Head");
        let d = s.doc().unwrap().doc.clone();
        assert_eq!(d.story(pagenor_doc::StoryId(sid)).unwrap().paras[0].style, "Titles/Head");
        assert_eq!(d.styles.para("Titles/Sub").unwrap().based_on.as_deref(), Some("Titles/Head"));
        // Out of the group again.
        s.execute("style.group", &json!({"kind": "paragraph", "names": ["Titles/Head"], "group": ""})).unwrap();
        assert!(s.doc().unwrap().doc.styles.para("Head").is_some());
        assert!(s.execute("style.group", &json!({"names": ["[Basic Paragraph]"], "group": "X"})).is_err());
    }

    #[test]
    fn character_style_edit_sets_unsets_rebases_and_renames_every_use() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.character.create", &json!({"name": "Base", "chars": {"fontStyle": "Bold"}})).unwrap();
        s.execute("style.character.create", &json!({"name": "Emphasis", "chars": {"fontStyle": "Italic", "tracking": 20}})).unwrap();
        s.execute(
            "style.paragraph.create",
            &json!({"name": "Lead", "para": {
                "nestedStyles": [{"style": "Emphasis", "through": true, "count": 1, "until": {"kind": "words"}}],
                "grepStyles": [{"style": "Emphasis", "pattern": "\\d+"}],
                "nestedLineStyles": [{"style": "Emphasis", "lines": 1}]}}),
        )
        .unwrap();
        s.execute("footnote.options", &json!({"refCharStyle": "Emphasis"})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "Hi there"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 2})).unwrap();
        s.execute("style.character.apply", &json!({"name": "Emphasis"})).unwrap();

        s.execute(
            "style.character.edit",
            &json!({"name": "Emphasis", "rename": "Strong", "basedOn": "Base", "chars": {"size": 14, "fill": "[Paper]", "fontStyle": null}}),
        )
        .unwrap();
        let d = s.doc().unwrap().doc.clone();
        assert!(d.styles.char_style("Emphasis").is_none());
        let st = d.styles.char_style("Strong").unwrap();
        assert_eq!(st.based_on.as_deref(), Some("Base"));
        // Exactly the attributes set: `null` unset the font style, the rest stayed unset.
        assert_eq!(st.chars, CharAttrs { size: Some(14.0), fill: Some("[Paper]".into()), tracking: Some(20.0), ..Default::default() });
        let story = d.story(pagenor_doc::StoryId(sid)).unwrap();
        assert!(story.chars.iter().any(|r| r.format.style == "Strong"));
        assert!(story.chars.iter().all(|r| r.format.style != "Emphasis"));
        let lead = d.styles.para("Lead").unwrap();
        assert_eq!(lead.para.nested_styles.as_ref().unwrap()[0].style, "Strong");
        assert_eq!(lead.para.grep_styles.as_ref().unwrap()[0].style, "Strong");
        assert_eq!(lead.para.nested_line_styles.as_ref().unwrap()[0].style, "Strong");
        assert_eq!(d.footnote_options.ref_char_style, "Strong");

        // Based On [None] (null or the name) clears it.
        s.execute("style.character.edit", &json!({"name": "Strong", "basedOn": null})).unwrap();
        assert_eq!(s.doc().unwrap().doc.styles.char_style("Strong").unwrap().based_on, None);
        s.execute("style.character.edit", &json!({"name": "Strong", "basedOn": "Base"})).unwrap();
        s.execute("style.character.edit", &json!({"name": "Strong", "basedOn": "[None]"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.styles.char_style("Strong").unwrap().based_on, None);

        // Refused: a based-on cycle, an unknown parent, a taken or empty name, editing [None].
        s.execute("style.character.edit", &json!({"name": "Strong", "basedOn": "Base"})).unwrap();
        assert!(s.execute("style.character.edit", &json!({"name": "Base", "basedOn": "Strong"})).is_err());
        assert!(s.execute("style.character.edit", &json!({"name": "Strong", "basedOn": "Nope"})).is_err());
        assert!(s.execute("style.character.edit", &json!({"name": "Strong", "rename": "Base"})).is_err());
        assert!(s.execute("style.character.edit", &json!({"name": "Strong", "rename": "  "})).is_err());
        assert!(s.execute("style.character.edit", &json!({"name": "[None]", "chars": {"size": 9}})).is_err());
        assert!(s.doc().unwrap().doc.styles.char_style("[None]").unwrap().chars.is_empty());
    }

    #[test]
    fn continue_numbering_in_a_style_overrides_an_inherited_start_at() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Steps", "para": {"listType": "numbers", "startAt": 5}})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "More Steps", "basedOn": "Steps"})).unwrap();
        let start = |s: &Session, name: &str| s.doc().unwrap().doc.styles.resolve_para_style(name).0.start_at;
        assert_eq!(start(&s, "More Steps"), Some(5), "inherited");
        s.execute("style.paragraph.edit", &json!({"name": "More Steps", "para": {"startAt": null}})).unwrap();
        assert_eq!(s.doc().unwrap().doc.styles.para("More Steps").unwrap().para.start_at, Some(None));
        assert_eq!(start(&s, "More Steps"), None, "continues");
        assert_eq!(start(&s, "Steps"), Some(5), "the parent keeps its Start At");
        s.execute("style.paragraph.edit", &json!({"name": "Steps", "para": {"startAt": null}})).unwrap();
        assert_eq!(start(&s, "Steps"), None);
        s.execute("style.paragraph.create", &json!({"name": "Fresh", "basedOn": "More Steps", "para": {"start_at": null}})).unwrap();
        assert_eq!(s.doc().unwrap().doc.styles.para("Fresh").unwrap().para.start_at, Some(None));
    }

    #[test]
    fn new_character_style_checks_its_based_on() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        assert!(s.execute("style.character.create", &json!({"name": "Orphan", "basedOn": "Nope"})).is_err());
        s.execute("style.character.create", &json!({"name": "Plain", "basedOn": "[None]", "chars": {"size": 9}})).unwrap();
        let st = s.doc().unwrap().doc.styles.char_style("Plain").cloned().unwrap();
        assert_eq!((st.based_on, st.chars), (None, CharAttrs { size: Some(9.0), ..Default::default() }));
    }

    #[test]
    fn swatches_save_and_load_ase() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("swatch.create", &json!({"name": "Brand Teal", "color": "#108080"})).unwrap();
        let b64 = s.execute("swatch.save", &json!({"names": ["Brand Teal"]})).unwrap()["base64"].as_str().unwrap().to_string();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("swatch.load", &json!({"base64": b64})).unwrap();
        assert_eq!(r["added"], 1);
        assert!(s.doc().unwrap().doc.swatch("Brand Teal").is_some());
        let r = s.execute("swatch.load", &json!({"base64": b64})).unwrap();
        assert_eq!((r["added"].as_u64(), r["replaced"].as_u64()), (Some(0), Some(0)));
        assert!(s.execute("swatch.load", &json!({"base64": "AAAA"})).is_err());
    }

    #[test]
    fn loading_swatches_matches_the_first_swatch_of_each_name() {
        use pagenor_color::{Color, ColorType};
        let ink = |k: f32| SwatchValue::Color { color: Color::cmyk(0.0, 0.0, 0.0, k), color_type: ColorType::Process };
        let sw = |name: &str, k: f32| Swatch { name: name.into(), value: ink(k), locked: false, named: true, hidden: false };
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        // Two swatches share a name, and an unnamed color is hidden.
        s.edit(|d, _| {
            d.swatches.extend([sw("Twin", 0.1), sw("Twin", 0.2), Swatch { named: false, hidden: true, ..sw("Unnamed", 0.3) }]);
            Ok(())
        })
        .unwrap();
        let file = pagenor_color::ase::write(&[sw("New", 0.4), sw("New", 0.5), sw("Twin", 0.6), sw("Unnamed", 0.7), sw("[Black]", 0.8)]);
        let b64 = crate::cmd::base64_encode(&file);
        let named = |s: &Session, name: &str| -> Vec<(SwatchValue, bool)> {
            s.doc().unwrap().doc.swatches.iter().filter(|w| w.name == name).map(|w| (w.value.clone(), w.hidden)).collect()
        };
        // With `replace`, the file's second "New" replaces its first, only the first "Twin" changes, the hidden
        // swatch becomes visible, and the locked [Black] stays.
        let r = s.execute("swatch.load", &json!({"base64": b64, "replace": true})).unwrap();
        assert_eq!((r["added"].as_u64(), r["replaced"].as_u64()), (Some(1), Some(3)));
        assert_eq!(named(&s, "New"), [(ink(0.5), false)]);
        assert_eq!(named(&s, "Twin"), [(ink(0.6), false), (ink(0.2), false)]);
        assert_eq!(named(&s, "Unnamed"), [(ink(0.7), false)]);
        assert_eq!(named(&s, "[Black]"), [(ink(1.0), false)]);
        // Without it, every name is already there and nothing changes.
        let before = s.doc().unwrap().doc.swatches.clone();
        let r = s.execute("swatch.load", &json!({"base64": b64})).unwrap();
        assert_eq!((r["added"].as_u64(), r["replaced"].as_u64()), (Some(0), Some(0)));
        assert_eq!(s.doc().unwrap().doc.swatches, before);
    }

    #[test]
    fn unnamed_colors_then_add_to_swatches() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let id = s.execute("frame.create", &json!({"rect": [0, 0, 50, 50]})).unwrap()["id"].as_u64().unwrap();
        s.execute("selection.set", &json!({"ids": [id]})).unwrap();
        let listed = |s: &Session| s.doc().unwrap().doc.swatches.iter().filter(|w| !w.hidden).count();
        let before = listed(&s);
        let r = s.execute("object.color", &json!({"color": {"c": 10, "m": 20, "y": 30, "k": 0}})).unwrap();
        assert_eq!(r["swatch"], "C=10 M=20 Y=30 K=0");
        assert_eq!(listed(&s), before, "unnamed: not in the Swatches panel");
        // The same colour again reuses it; the stroke target works too.
        let n = s.doc().unwrap().doc.swatches.len();
        s.execute("object.color", &json!({"color": {"c": 10, "m": 20, "y": 30, "k": 0}, "target": "stroke"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.swatches.len(), n);
        let d = &s.doc().unwrap().doc;
        let it = d.item(pagenor_doc::ItemId(id)).unwrap();
        assert_eq!(it.fill.swatch, it.stroke.swatch);
        // Add to Swatches with a name: listed, and the object follows the rename.
        s.execute("swatch.addToSwatches", &json!({"name": "Sand"})).unwrap();
        assert_eq!(listed(&s), before + 1);
        let d = &s.doc().unwrap().doc;
        assert_eq!(d.item(pagenor_doc::ItemId(id)).unwrap().fill.swatch, "Sand");
        // A colour equal to an existing swatch applies that swatch.
        s.execute("object.color", &json!({"color": {"c": 10, "m": 20, "y": 30, "k": 0}})).unwrap();
        assert_eq!(s.doc().unwrap().doc.item(pagenor_doc::ItemId(id)).unwrap().fill.swatch, "Sand");
    }
}

#[cfg(test)]
mod group_sample_tests {
    use serde_json::json;

    use crate::Session;

    /// Grouping the sample's table styles keeps its table cells styled (no missing styles).
    #[test]
    fn grouping_reaches_table_cells() {
        let mut s = Session::new();
        s.execute("file.newSample", &json!({})).unwrap();
        let before = s.execute("preflight.run", &json!({})).unwrap()["errors"].as_u64().unwrap();
        s.execute("style.group", &json!({"kind": "paragraph", "names": ["Table Head", "Table Body"], "group": "Tables"})).unwrap();
        let after = s.execute("preflight.run", &json!({})).unwrap();
        assert_eq!(after["errors"].as_u64().unwrap(), before, "{after}");
    }
}

#[cfg(test)]
mod color_group_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn color_groups_hold_swatches_and_round_trip() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let a = s.execute("swatch.create", &json!({"name": "Brand Red", "color": {"c": 0, "m": 100, "y": 100, "k": 0}})).unwrap()["name"]
            .as_str()
            .unwrap()
            .to_string();
        let b = s.execute("swatch.create", &json!({"name": "Brand Blue", "color": {"c": 100, "m": 60, "y": 0, "k": 0}})).unwrap()["name"]
            .as_str()
            .unwrap()
            .to_string();
        let g = s.execute("swatch.newColorGroup", &json!({"name": "Brand", "swatches": [a]})).unwrap();
        assert_eq!(g["name"], "Brand");
        assert!(s.execute("swatch.newColorGroup", &json!({"swatches": ["[Black]"]})).is_err(), "special swatches stay at the top");
        s.execute("swatch.moveToGroup", &json!({"swatches": [b], "group": "Brand"})).unwrap();
        let groups = |s: &Session| s.doc().unwrap().doc.color_groups.clone();
        assert_eq!(groups(&s)[0].swatches, [a.clone(), b.clone()]);
        let bytes = pagenor_idml::export_idml(&s.doc().unwrap().doc);
        let back = pagenor_idml::import_idml(&bytes).unwrap();
        assert_eq!(back.color_groups, groups(&s), "IDML ColorGroup");
        s.execute("swatch.delete", &json!({"name": b})).unwrap();
        assert_eq!(groups(&s)[0].swatches, [a.as_str()]);
        s.execute("swatch.renameColorGroup", &json!({"name": "Brand", "to": "Identity"})).unwrap();
        s.execute("swatch.ungroupColorGroup", &json!({"name": "Identity"})).unwrap();
        assert!(groups(&s).is_empty());
        assert!(s.doc().unwrap().doc.swatch(&a).is_some(), "ungrouping keeps the swatches");
    }
}

#[cfg(test)]
mod ink_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn ink_manager_converts_and_aliases_spots_in_pdf() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        for (n, c) in [("Pantone A", [0, 50, 100, 0]), ("Pantone B", [100, 0, 0, 0])] {
            s.execute("swatch.create", &json!({"name": n, "spot": true, "color": {"c": c[0], "m": c[1], "y": c[2], "k": c[3]}})).unwrap();
        }
        let id = s.execute("frame.create", &json!({"rect": [72, 72, 200, 200]})).unwrap()["id"].clone();
        s.execute("object.fill", &json!({"swatch": "Pantone A", "ids": [id]})).unwrap();
        let pdf = |s: &mut Session| {
            let b = s.execute("file.exportPdf", &json!({})).unwrap()["base64"].as_str().unwrap().to_string();
            String::from_utf8_lossy(&super::super::file::base64_decode(&b)).into_owned()
        };
        assert!(pdf(&mut s).contains("Pantone"), "a separation");
        s.execute("ink.options", &json!({"ink": "Pantone A", "alias": "Pantone B"})).unwrap();
        let p = pdf(&mut s);
        assert!(p.contains("Pantone#20B") || p.contains("Pantone B"), "aliased onto B");
        assert!(!p.contains("Pantone#20A") && !p.contains("/Pantone A"));
        s.execute("ink.options", &json!({"allToProcess": true})).unwrap();
        assert!(!pdf(&mut s).contains("Pantone"), "all spots to process");
        let l = s.execute("ink.list", &json!({})).unwrap();
        assert_eq!(l["inks"][0]["alias"], "Pantone B");
        let back = pagenor_idml::import_idml(&pagenor_idml::export_idml(&s.doc().unwrap().doc)).unwrap();
        assert!(back.inks.resolve("Pantone A").1, "IDML ConvertToProcess");
        assert!(back.inks.aliases.iter().any(|(a, b)| a == "Pantone A" && b == "Pantone B"), "IDML AliasInkName");
        assert!(s.execute("ink.options", &json!({"ink": "[Black]", "toProcess": true})).is_err());
    }
}

#[cfg(test)]
mod export_tag_tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn export_tagging_shapes_epub_markup() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Chapter Title", "chars": {"size": 24}})).unwrap();
        s.execute("style.character.create", &json!({"name": "Key Term", "chars": {"fontStyle": "Bold"}})).unwrap();
        s.execute("style.exportTag", &json!({"style": "Chapter Title", "tag": "h1", "class": "chapter"})).unwrap();
        s.execute("style.exportTag", &json!({"style": "Key Term", "character": true, "tag": "strong"})).unwrap();
        assert!(s.execute("style.exportTag", &json!({"style": "Nope"})).is_err());
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Origins\nA word"})).unwrap();
        let sid = r["story"].as_u64().unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 0})).unwrap();
        s.execute("style.paragraph.apply", &json!({"name": "Chapter Title"})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 10, "focus": 14})).unwrap();
        s.execute("style.character.apply", &json!({"name": "Key Term"})).unwrap();
        let html = s.execute("file.exportHtml", &json!({})).unwrap()["text"].as_str().unwrap().to_string();
        assert!(html.contains("<h1 class=\"chapter\">Origins</h1>"), "{html}");
        assert!(html.contains("<strong class=\"key-term\">word</strong>"), "{html}");
        // Tagged PDF: a heading element and a paragraph element.
        let r = s.execute("file.exportPdf", &json!({"tagged": true, "compress": false})).unwrap();
        let pdf = super::super::file::base64_decode(r["base64"].as_str().unwrap());
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/S/H1") && text.contains("/S/P"), "structure elements");
        assert!(pagenor_render::pdf_page_count(&pdf) == Some(1));
    }
}

#[cfg(test)]
mod cjk_tests {
    use super::*;
    #[test]
    fn cjk_composite_font_command_invalidates_layout_and_undo_restores_it() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [0, 0, 300, 150], "content": "text", "text": "AB"})).unwrap();
        let sid = pagenor_doc::StoryId(r["story"].as_u64().unwrap());
        let definition = |scale| json!({"name": "Mixed", "entries": [{"family": "Source Serif 4", "relativeSize": scale}]});
        s.execute("style.compositeFont.set", &definition(1.0)).unwrap();
        s.execute("text.select", &json!({"story": sid.0, "anchor": 0, "focus": 2})).unwrap();
        s.execute("type.char", &json!({"fontFamily": "Mixed", "leadingAki": 0.25, "jidori": 4})).unwrap();
        let old = s.cache.get(&s.doc().unwrap().doc, sid, None);
        s.execute("style.compositeFont.set", &definition(2.0)).unwrap();
        let new = s.cache.get(&s.doc().unwrap().doc, sid, None);
        assert!(!std::sync::Arc::ptr_eq(&old, &new));
        assert!(new.frames[0].lines[0].end_x > old.frames[0].lines[0].end_x);
        s.execute("edit.undo", &json!({})).unwrap();
        let restored = s.cache.get(&s.doc().unwrap().doc, sid, None);
        assert_eq!(old.frames[0].lines[0].end_x, restored.frames[0].lines[0].end_x);
        assert!(s.execute("style.compositeFont.set", &definition(-1.0)).is_err());
    }
}

#[cfg(test)]
mod swatch_options_tests {
    use pagenor_color::SwatchValue;
    use pagenor_doc::{ItemId, StoryId};
    use serde_json::json;

    use crate::Session;

    /// A document whose frame, text, styles, tint swatch and colour group all use "Brand".
    fn brand_doc() -> (Session, u64, u64) {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("swatch.create", &json!({"name": "Brand", "color": {"c": 0, "m": 80, "y": 100, "k": 0}})).unwrap();
        s.execute("swatch.create", &json!({"name": "Other", "color": "#108080"})).unwrap();
        let r = s.execute("frame.create", &json!({"rect": [72, 72, 300, 200], "content": "text", "text": "Hello"})).unwrap();
        let (id, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
        s.execute("object.fill", &json!({"swatch": "Brand", "ids": [id]})).unwrap();
        s.execute("object.stroke", &json!({"swatch": "Brand", "ids": [id]})).unwrap();
        s.execute("text.select", &json!({"story": sid, "anchor": 0, "focus": 3})).unwrap();
        s.execute("type.char", &json!({"attrs": {"fill": "Brand"}})).unwrap();
        s.execute("swatch.newColorGroup", &json!({"name": "Brand Colors", "swatches": ["Brand"]})).unwrap();
        s.execute("style.character.create", &json!({"name": "Accent"})).unwrap();
        s.edit(|d, _| {
            d.swatches.push(pagenor_color::Swatch {
                name: "Brand 50%".into(),
                value: SwatchValue::Tint { base: "Brand".into(), tint: 0.5 },
                locked: false,
                named: true,
                hidden: false,
            });
            let st = d.styles_mut();
            if let Some(p) = st.para_mut(pagenor_doc::BASIC_PARAGRAPH) {
                p.chars.underline_color = Some("Brand".into());
                p.para.shading_color = Some("Brand".into());
            }
            if let Some(c) = st.char_style_mut("Accent") {
                c.chars.fill = Some("Brand".into());
            }
            Ok(())
        })
        .unwrap();
        (s, id, sid)
    }

    fn uses(s: &Session, id: u64, sid: u64, name: &str) -> Vec<bool> {
        let d = &s.doc().unwrap().doc;
        let it = d.item(ItemId(id)).unwrap();
        let story = d.story(StoryId(sid)).unwrap();
        let basic = d.styles.para(pagenor_doc::BASIC_PARAGRAPH).unwrap();
        vec![
            it.fill.swatch == name,
            it.stroke.swatch == name,
            story.chars.iter().any(|r| r.format.over.fill.as_deref() == Some(name)),
            basic.chars.underline_color.as_deref() == Some(name),
            basic.para.shading_color.as_deref() == Some(name),
            d.styles.char_style("Accent").unwrap().chars.fill.as_deref() == Some(name),
            matches!(&d.swatch("Brand 50%").unwrap().value, SwatchValue::Tint { base, .. } if base == name),
            d.color_groups[0].swatches == [name],
        ]
    }

    #[test]
    fn renaming_a_swatch_renames_every_use_in_one_undo_step() {
        let (mut s, id, sid) = brand_doc();
        assert!(uses(&s, id, sid, "Brand").iter().all(|u| *u));
        let r = s.execute("swatch.options", &json!({"name": "Brand", "to": "Signal Orange", "spot": true})).unwrap();
        assert_eq!(r["name"], "Signal Orange");
        let d = &s.doc().unwrap().doc;
        assert!(d.swatch("Brand").is_none());
        assert!(matches!(d.swatch("Signal Orange").unwrap().value, SwatchValue::Color { color_type: pagenor_color::ColorType::Spot, .. }));
        assert_eq!(uses(&s, id, sid, "Signal Orange"), vec![true; 8]);
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.swatch("Brand").is_some());
        assert_eq!(uses(&s, id, sid, "Brand"), vec![true; 8]);
    }

    #[test]
    fn bad_swatch_renames_change_nothing() {
        let (mut s, id, sid) = brand_doc();
        let before = s.doc().unwrap().doc.clone();
        for p in [
            json!({"name": "Brand", "to": "Other"}),
            json!({"name": "Brand", "to": "  "}),
            json!({"name": "Brand", "to": "[Paper]"}),
            json!({"name": "[Black]", "to": "Ink"}),
            json!({"name": "[Registration]", "to": "Reg"}),
            json!({"name": "[None]", "to": "Nothing"}),
            json!({"name": "[Black]", "color": "#ff0000"}),
            json!({"name": "Brand 50%", "color": "#ff0000"}),
            json!({"name": "Missing", "to": "X"}),
        ] {
            assert!(s.execute("swatch.options", &p).is_err(), "{p}");
        }
        assert_eq!(s.doc().unwrap().doc.swatches, before.swatches);
        assert_eq!(uses(&s, id, sid, "Brand"), vec![true; 8]);
        // [Paper]'s colour can change; its name can't.
        s.execute("swatch.options", &json!({"name": "[Paper]", "to": "[Paper]", "color": "#fff8e0"})).unwrap();
    }

    #[test]
    fn name_with_color_value_tracks_the_colour() {
        let (mut s, id, sid) = brand_doc();
        let r = s.execute("swatch.options", &json!({"name": "Brand", "nameWithValue": true, "color": {"c": 10, "m": 20, "y": 30, "k": 40}})).unwrap();
        assert_eq!(r["name"], "C=10 M=20 Y=30 K=40");
        assert_eq!(uses(&s, id, sid, "C=10 M=20 Y=30 K=40"), vec![true; 8]);
        // Later colour edits keep the name in step until the swatch is named by hand.
        let r = s.execute("swatch.options", &json!({"name": "C=10 M=20 Y=30 K=40", "color": {"c": 0, "m": 0, "y": 0, "k": 50}})).unwrap();
        assert_eq!(r["name"], "C=0 M=0 Y=0 K=50");
        let r = s.execute("swatch.options", &json!({"name": "C=0 M=0 Y=0 K=50", "to": "Warm Gray"})).unwrap();
        assert_eq!(r["name"], "Warm Gray");
        assert!(s.doc().unwrap().doc.swatch("Warm Gray").unwrap().named);
    }
}

#[cfg(test)]
mod color_target_tests {
    use crate::Session;
    use serde_json::{Value, json};
    fn table() -> (Session, Value, Value, Value) {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        let f = s.execute("frame.create", &json!({"rect":[72,72,400,400],"content":"text","text":""})).unwrap();
        s.execute("text.select", &json!({"story":f["story"],"anchor":0})).unwrap();
        let t = s.execute("table.insert", &json!({"rows":2,"cols":2})).unwrap();
        s.execute("table.setCell", &json!({"row":0,"col":0,"text":"Selected"})).unwrap();
        s.execute("table.setCell", &json!({"row":0,"col":1,"text":"Untouched"})).unwrap();
        s.execute("table.select", &json!({"rows":[0,1],"cols":[0,0]})).unwrap();
        (s, f["id"].clone(), f["story"].clone(), t["table"].clone())
    }
    #[test]
    fn unnamed_colour_reaches_selected_table_text_and_empty_cells_with_one_undo() {
        let (mut s, frame, story, table) = table();
        assert!((crate::find_command("object.color").unwrap().enabled)(&s).is_ok());
        let before = s.doc().unwrap().doc.clone();
        let name = s.execute("object.color", &json!({"color":"#456daf"})).unwrap()["swatch"].as_str().unwrap().to_owned();
        let d = &s.doc().unwrap().doc;
        let t = &d.story(pagenor_doc::StoryId(story.as_u64().unwrap())).unwrap().tables[&table.as_u64().unwrap()];
        for row in [0, 1] {
            assert_eq!(t.cell(row, 0).unwrap().text.format_after(0).over.fill.as_deref(), Some(name.as_str()));
        }
        assert_ne!(t.cell(0, 1).unwrap().text.format_after(0).over.fill.as_deref(), Some(name.as_str()));
        assert_eq!(d.item(pagenor_doc::ItemId(frame.as_u64().unwrap())).unwrap().fill.swatch, "[None]");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc, before);
        s.execute("edit.redo", &json!({})).unwrap();
        s.execute("object.color", &json!({"color":"#123456","target":"stroke"})).unwrap();
        let d = &s.doc().unwrap().doc;
        let t = &d.story(pagenor_doc::StoryId(story.as_u64().unwrap())).unwrap().tables[&table.as_u64().unwrap()];
        assert!(t.cell(1, 0).unwrap().text.format_after(0).over.stroke.is_some());
    }
    #[test]
    fn explicit_objects_override_an_active_cell_or_text_selection() {
        let (mut s, frame, story, table) = table();
        let before = s.doc().unwrap().doc.story(pagenor_doc::StoryId(story.as_u64().unwrap())).unwrap().tables[&table.as_u64().unwrap()].clone();
        let name = s.execute("object.color", &json!({"id":frame,"color":"#abcdef"})).unwrap()["swatch"].clone();
        assert_eq!(s.doc().unwrap().doc.item(pagenor_doc::ItemId(frame.as_u64().unwrap())).unwrap().fill.swatch, name.as_str().unwrap());
        assert_eq!(s.doc().unwrap().doc.story(pagenor_doc::StoryId(story.as_u64().unwrap())).unwrap().tables[&table.as_u64().unwrap()], before);
        s.execute("text.select", &json!({"story":story,"anchor":0,"focus":0})).unwrap();
        let name = s.execute("object.color", &json!({"ids":[frame],"color":"#654321"})).unwrap()["swatch"].clone();
        assert_eq!(s.doc().unwrap().doc.item(pagenor_doc::ItemId(frame.as_u64().unwrap())).unwrap().fill.swatch, name.as_str().unwrap());
    }
}

/// Shared paragraph-style application, preserving Pagenor EOF and paragraph defaults.
pub(crate) fn apply_para_style(
    st: &mut pagenor_doc::Story,
    styles: &pagenor_doc::Styles,
    name: &str,
    r: &std::ops::Range<usize>,
    clear: bool,
    outer: bool,
) {
    let (style_para, _) = styles.resolve_para_style(name);
    let blank_eof = st.text.ends_with('\n');
    let end = if r.is_empty() || (r.end == st.len() && blank_eof) { r.end } else { r.end.saturating_sub(1) };
    let (first, last) = (st.para_at(r.start), st.para_at(end));
    let eof_index = st.paras.len().saturating_sub(1);
    let mut pi = first;
    st.format_paras(r.start..end, |f| {
        let final_blank = blank_eof && pi == eof_index;
        pi += 1;
        f.style = name.to_string();
        if clear {
            f.para = ParaAttrs::default();
            f.chars = CharAttrs::default();
            f.eof_inherited_chars = None;
        } else if !final_blank {
            f.para.retain_differences(&style_para);
            // Genuine paragraph character defaults remain explicit, even when equal to the new style.
        }
    });
    for (pi, range) in st.para_ranges().into_iter().enumerate().take(last.saturating_add(1)).skip(first) {
        let Some(pf) = st.paras.get(pi) else { continue };
        let (_, base) = styles.resolve_para(pf);
        let end = range.end.saturating_add(1).min(if blank_eof && !clear { st.len().saturating_sub(1) } else { st.len() });
        let range = if clear && !r.is_empty() { range.start.max(r.start)..end.min(r.end) } else { range.start..end };
        if !clear && range.is_empty() {
            continue;
        }
        st.format_chars(range, |f| {
            if clear {
                f.over = CharAttrs::default();
            } else {
                let mut inherited = base.clone();
                inherited.apply(&styles.char_style_attrs(&f.style));
                f.over.retain_differences(&inherited);
            }
        });
    }
    if clear
        && outer
        && r.end == st.len()
        && st.text.ends_with('\n')
        && let Some(pf) = st.paras.last_mut()
    {
        // Clearing an outer EOF still chooses an explicit empty typing format.
        pf.eof_inherited_chars = Some(CharAttrs::default());
    }
}

pub(crate) fn apply_char_style(st: &mut pagenor_doc::Story, styles: &pagenor_doc::Styles, name: &str, r: &std::ops::Range<usize>) {
    for (pi, range) in st.para_ranges().into_iter().enumerate() {
        let range = range.start.max(r.start)..range.end.saturating_add(1).min(st.len()).min(r.end);
        if range.is_empty() {
            continue;
        }
        let Some(pf) = st.paras.get(pi) else { continue };
        let (_, mut inherited) = styles.resolve_para(pf);
        inherited.apply(&styles.char_style_attrs(name));
        st.format_chars(range, |f| {
            f.style = name.to_string();
            f.over.retain_differences(&inherited);
        });
    }
}

#[cfg(test)]
mod swatch_reorder_tests {
    use super::*;

    /// Swatches move among the loose ones, into a colour group at a place, and back out, each in one undo step; the
    /// special swatches stay where they are.
    #[test]
    fn swatches_move_in_the_list_and_into_and_out_of_groups() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        for name in ["A", "B", "C"] {
            s.execute("swatch.create", &json!({"name": name, "color": "#108080"})).unwrap();
        }
        let loose = |s: &Session| {
            let d = &s.doc().unwrap().doc;
            d.swatches
                .iter()
                .filter(|w| !w.hidden && !d.color_groups.iter().any(|g| g.swatches.contains(&w.name)))
                .map(|w| w.name.clone())
                .filter(|n| ["A", "B", "C"].contains(&n.as_str()))
                .collect::<Vec<_>>()
        };
        assert_eq!(loose(&s), ["A", "B", "C"]);
        let undo = |s: &Session| s.doc().unwrap().history.undo.len();
        let before = undo(&s);
        s.execute("swatch.move", &json!({"swatches": ["C"], "before": "A"})).unwrap();
        assert_eq!(loose(&s), ["C", "A", "B"]);
        assert_eq!(undo(&s), before + 1, "one undo step");
        s.execute("swatch.move", &json!({"swatches": ["C"]})).unwrap();
        assert_eq!(loose(&s), ["A", "B", "C"], "no `before`: the end");
        s.execute("swatch.newColorGroup", &json!({"name": "G", "swatches": ["A"]})).unwrap();
        s.execute("swatch.move", &json!({"swatches": ["B"], "group": "G", "before": "A"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.color_groups[0].swatches, ["B", "A"]);
        s.execute("swatch.move", &json!({"swatches": ["A"], "group": null, "before": "C"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.color_groups[0].swatches, ["B"]);
        assert_eq!(loose(&s), ["A", "C"]);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.color_groups[0].swatches, ["B", "A"], "Undo puts it back in the group");
        assert!(s.execute("swatch.move", &json!({"swatches": ["[Black]"], "before": "A"})).is_err(), "special swatches stay");
        assert!(s.execute("swatch.move", &json!({"swatches": ["C"], "group": "Nope"})).is_err());
        assert!(s.execute("swatch.move", &json!({"swatches": ["C"], "before": "Nope"})).is_err(), "an unknown `before` is an error");
        // A name given twice moves once, and nothing lands above the special swatches.
        s.execute("swatch.move", &json!({"swatches": ["B", "B"], "group": "G"})).unwrap();
        assert_eq!(s.doc().unwrap().doc.color_groups[0].swatches, ["A", "B"]);
        let names = |s: &Session| s.doc().unwrap().doc.swatches.iter().map(|w| w.name.clone()).collect::<Vec<_>>();
        let special: Vec<String> = s.doc().unwrap().doc.swatches.iter().take_while(|w| w.locked).map(|w| w.name.clone()).collect();
        assert!(!special.is_empty(), "the document starts with its special swatches");
        s.execute("swatch.move", &json!({"swatches": ["C"], "before": "[None]"})).unwrap();
        let after = names(&s);
        assert_eq!(&after[..special.len()], &special[..], "the special swatches keep their places");
        assert_eq!(after[special.len()], "C", "C right after them");
    }

    #[test]
    fn invalid_reorder_inputs_are_atomic_and_top_level_before_cannot_target_a_group_member() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        for name in ["A", "B"] {
            s.execute("swatch.create", &json!({"name":name,"color":"#108080"})).unwrap();
        }
        s.execute("swatch.newColorGroup", &json!({"name":"G","swatches":["A"]})).unwrap();
        let before = serde_json::to_value(&*s.doc().unwrap().doc).unwrap();
        let undo = s.doc().unwrap().history.undo.len();
        for params in [
            json!({"swatches":["B"],"group":7}),
            json!({"swatches":["B"],"before":false}),
            json!({"swatches":[1]}),
            json!({"swatches":[]}),
            json!({"swatches":["B"],"before":"A"}),
            json!({"swatches":vec!["B";4097]}),
        ] {
            assert!(s.execute("swatch.move", &params).is_err(), "{params}");
            assert_eq!(serde_json::to_value(&*s.doc().unwrap().doc).unwrap(), before);
            assert_eq!(s.doc().unwrap().history.undo.len(), undo);
        }
    }
}
