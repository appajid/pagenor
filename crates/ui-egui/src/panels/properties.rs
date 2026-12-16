//! The Properties panel (context-sensitive, laid out as InDesign 2026's: selection-type band,
//! sections per selection state — `plan/indesign/11-observed-ui.md` §4.1) and small
//! single-purpose panels (Stroke, Character, Paragraph, Text Wrap, Align, Links, Info).

use egui::{Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use pagenor_doc::{Align, Arrowhead, Cap, Join, StrokeAlign, StrokeType};
use pagenor_geom::corners::CornerShape;
use pagenor_geom::{Unit, units};
use serde_json::{Value, json};

use super::{SelInfo, sel_info, text_attrs};
use crate::theme::Tokens;
use crate::widgets::{
    self, FIELD_H, NumField, button_pair, caption, divider, dropdown, full_width, icon_toggle, link_label, measure, more_options, number,
    outline_button, rule, section, section_row, selection_band,
};
use crate::{DesignApp, icons};

fn units(app: &DesignApp) -> Unit {
    app.session.active().map(|d| d.doc.settings.horizontal_units).unwrap_or(Unit::Picas)
}

/// Allocate a full-width block `h` tall.
fn block(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover()).0
}

/// A sub-rect of a block at (`x`, `y`) relative to its top-left.
fn sub(b: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(b.min + vec2(x, y), vec2(w, h))
}

/// Run `f` in a child ui occupying `r` (left-to-right, vertically centred). The parent's cursor
/// does not move: callers allocate the whole block first with [`block`].
pub(crate) fn place<R>(ui: &mut Ui, r: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
    f(&mut child)
}

fn temp_bool(ui: &Ui, key: &str, default: bool) -> bool {
    ui.data(|d| d.get_temp::<bool>(egui::Id::new(key))).unwrap_or(default)
}

fn set_temp_bool(ui: &Ui, key: &str, v: bool) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new(key), v));
}

/// Label of the current selection for the selection-type band.
fn selection_title(app: &DesignApp, info: &Option<SelInfo>) -> String {
    let Some(st) = app.session.active() else { return String::new() };
    if st.selection.has_only_guides() {
        return crate::i18n::tr(&app.ui.language, "Ruler Guides").into();
    }
    if st.selection.text.is_some() {
        return crate::i18n::tr(&app.ui.language, "Characters").into();
    }
    match info {
        None => crate::i18n::tr(&app.ui.language, "No Selection").into(),
        // Several objects, named as InDesign names them: "Text Frames", "Linked Files" or "Frames"
        // (empty graphic frames) when all are of that kind, "Mixed Objects" when the kinds differ.
        Some(i) if i.count > 1 => {
            let kind = |it: &pagenor_doc::Item| {
                if it.object_style == pagenor_doc::BASIC_GRAPHICS_FRAME && matches!(it.content, pagenor_doc::Content::Unassigned) {
                    "<graphic frame>"
                } else if it.graphic().and_then(|g| st.doc.assets.get(&g.asset)).is_some_and(|a| a.link.is_some()) {
                    "<linked image>"
                } else {
                    it.default_label()
                }
            };
            let mut kinds = st.selection.items.iter().map(|id| st.doc.item(*id).map(kind));
            let first = kinds.next().flatten();
            let title = match first {
                _ if !kinds.all(|k| k == first) => "Mixed Objects",
                Some("<text frame>") => "Text Frames",
                Some("<linked image>") => "Linked Files",
                Some("<image>") => "Images",
                Some("<graphic frame>") => "Frames",
                _ => "Multiple Objects",
            };
            crate::i18n::tr(&app.ui.language, title).into()
        }
        Some(i) => match i.kind {
            "<text frame>" => crate::i18n::tr(&app.ui.language, "Text Frame").into(),
            "<group>" => crate::i18n::tr(&app.ui.language, "Group").into(),
            // A picture placed from a file is a "Linked File"; an embedded one is an image.
            "<image>" => {
                let linked = st.selection.items.first().and_then(|id| st.doc.item(*id)).and_then(|it| it.graphic());
                let linked = linked.and_then(|g| st.doc.assets.get(&g.asset)).is_some_and(|a| a.link.is_some());
                crate::i18n::tr(&app.ui.language, if linked { "Linked File" } else { "Image" }).into()
            }
            "<rectangle>" => crate::i18n::tr(&app.ui.language, "Rectangle").into(),
            "<ellipse>" => crate::i18n::tr(&app.ui.language, "Ellipse").into(),
            "<polygon>" => crate::i18n::tr(&app.ui.language, "Polygon").into(),
            "<line>" => crate::i18n::tr(&app.ui.language, "Line").into(),
            _ => crate::i18n::tr(&app.ui.language, "Path").into(),
        },
    }
}

pub fn show(app: &mut DesignApp, ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    if app.session.active().is_none() {
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "No document open")).color(t.text_dim));
        return;
    }
    ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
    let info = sel_info(app);
    let has_text = app.session.active().is_some_and(|s| s.selection.text.is_some());
    if !(info.is_none() && !has_text && app.session.tool_id() == "page") {
        selection_band(ui, &selection_title(app, &info));
    }
    if let Some(distance) = super::guide_distance(app) {
        section(ui, crate::i18n::tr(&app.ui.language, "Guide distance"), true);
        for (name, index) in [("W", 2), ("H", 3)] {
            ui.horizontal(|ui| {
                caption(ui, name);
                widgets::measure_readout(ui, name, name, (distance.control_index() == index).then_some(distance.value), distance.unit, 72.0);
            });
        }
        return;
    }
    if has_text {
        text_style_section(app, ui);
        divider(ui);
        section(ui, crate::i18n::tr(&app.ui.language, "Appearance"), true);
        text_appearance_section(app, ui);
        divider(ui);
        section(ui, crate::i18n::tr(&app.ui.language, "Character"), true);
        character_section(app, ui);
        divider(ui);
        section(ui, crate::i18n::tr(&app.ui.language, "Paragraph"), true);
        paragraph_section(app, ui);
        divider(ui);
        section(ui, crate::i18n::tr(&app.ui.language, "Bullets and Numbering"), true);
        bullets_section(app, ui);
        divider(ui);
        section(ui, crate::i18n::tr(&app.ui.language, "Quick Actions"), true);
        quick_actions_text(app, ui);
        return;
    }
    // The Page tool with no objects selected: the page's own settings, as InDesign's.
    if info.is_none() && app.session.tool_id() == "page" {
        if app.session.active().is_some_and(|st| st.editing_parents) {
            master_page_sections(app, ui);
            return;
        }

        let page = app
            .ui
            .page_edit
            .filter(|(uid, _)| app.session.active().is_some_and(|st| st.uid == *uid))
            .map(|(_, page)| page)
            .or_else(|| crate::canvas::current_page(app));
        if let Some(page) = page {
            page_sections(app, ui, page);
            return;
        }
    }
    let Some(i) = info else {
        document_sections(app, ui);
        return;
    };
    section(ui, crate::i18n::tr(&app.ui.language, "Transform"), true);
    transform_section(app, ui, &i);
    divider(ui);
    if i.is_text && i.count == 1 {
        text_style_section(app, ui);
        divider(ui);
    }
    section(ui, crate::i18n::tr(&app.ui.language, "Appearance"), true);
    appearance_section(app, ui, &i);
    divider(ui);
    if i.is_text && i.count == 1 {
        section(ui, crate::i18n::tr(&app.ui.language, "Character"), true);
        character_section(app, ui);
        divider(ui);
        section(ui, crate::i18n::tr(&app.ui.language, "Paragraph"), true);
        paragraph_section(app, ui);
        divider(ui);
    }
    section(ui, crate::i18n::tr(&app.ui.language, "Align"), true);
    align_row(app, ui);
    if i.count > 1 {
        distribute_rows(app, ui, i.count);
    }
    divider(ui);
    if i.count > 1 {
        section(ui, crate::i18n::tr(&app.ui.language, "Pathfinder"), true);
        pathfinder_row(app, ui);
        divider(ui);
    }

    if i.is_text && i.count == 1 {
        section(ui, crate::i18n::tr(&app.ui.language, "Text Frame"), true);
        text_frame_section(app, ui);
        divider(ui);
    } else {
        if i.is_graphic {
            section(ui, crate::i18n::tr(&app.ui.language, "Frame Fitting"), true);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (icon, mode, tip) in [
                    ("fit-fill", "fillProportionally", "Fill Frame Proportionally"),
                    ("fit-prop", "fitProportionally", "Fit Content Proportionally"),
                    ("fit-content", "fitContentToFrame", "Fit Content to Frame"),
                    ("fit-frame", "fitFrameToContent", "Fit Frame to Content"),
                    ("fit-center", "centerContent", "Center Content"),
                ] {
                    if icon_toggle(ui, icon, false, crate::i18n::tr(&app.ui.language, tip)).clicked() {
                        let _ = app.run("object.fit", json!({"mode": mode}));
                    }
                }
                // Frame Fitting Options…, as InDesign's Options button beside the fitting buttons.
                if outline_button(ui, crate::i18n::tr(&app.ui.language, "Options"), 64.0).clicked() {
                    crate::menus::activate(app, "app.fittingOptions", &Value::Null);
                }
            });
            // Auto-Fit: the graphic is refitted whenever its frame is resized.
            let mut auto = app
                .session
                .active()
                .and_then(|st| st.selection.items.first().and_then(|id| st.doc.item(*id)))
                .and_then(|it| it.graphic())
                .is_some_and(|g| g.auto_fit != pagenor_doc::Fitting::None);
            if widgets::checkbox(ui, &mut auto, crate::i18n::tr(&app.ui.language, "Auto-Fit")).changed() {
                let _ = app.run("object.fittingOptions", json!({"autoFit": auto}));
            }
            divider(ui);
        }
        section(ui, crate::i18n::tr(&app.ui.language, "Text Wrap"), true);
        wrap_section(app, ui, &i);
        divider(ui);
    }
    section(ui, crate::i18n::tr(&app.ui.language, "Quick Actions"), true);
    quick_actions_object(app, ui, &i);
}

// ---------------------------------------------------------------- No Selection

/// Page-size presets for the Document dropdown (portrait, points).
pub(crate) const PAGE_PRESETS: &[(&str, f64, f64)] = &[
    ("Letter", 612.0, 792.0),
    ("Legal", 612.0, 1008.0),
    ("Tabloid", 792.0, 1224.0),
    ("Letter - Half", 396.0, 612.0),
    ("Legal - Half", 504.0, 612.0),
    ("A0", 841.0 * units::PT_PER_MM, 1189.0 * units::PT_PER_MM),
    ("A1", 594.0 * units::PT_PER_MM, 841.0 * units::PT_PER_MM),
    ("A2", 420.0 * units::PT_PER_MM, 594.0 * units::PT_PER_MM),
    ("A3", 841.89, 1190.55),
    ("A4", 595.276, 841.89),
    ("A5", 419.528, 595.276),
    ("A6", 297.638, 419.528),
    ("B5", 498.898, 708.661),
];

pub(crate) fn preset_name(w: f64, h: f64) -> &'static str {
    let (a, b) = (w.min(h), w.max(h));
    PAGE_PRESETS.iter().find(|p| (p.1 - a).abs() < 0.6 && (p.2 - b).abs() < 0.6).map(|p| p.0).unwrap_or("Custom")
}

/// Properties with the Page tool (Properties › Edit Page), as InDesign's: a "Page" band with Back,
/// Page Size for this page alone (which page, preset, orientation, W/H), Margins and Columns and
/// Quick Actions. Back returns to the Selection tool and the document's properties.
fn page_sections(app: &mut DesignApp, ui: &mut Ui, page: usize) {
    let u = units(app);
    let lang = app.ui.language.clone();
    let Some(st) = app.session.active() else { return };
    let d = st.doc.clone();
    let Some((si, pi)) = d.page_loc(page) else { return };
    let Some(pg) = d.spreads.get(si).and_then(|s| s.pages.get(pi)).cloned() else { return };
    let n = page + 1;
    let t = Tokens::get(ui.ctx());
    // The band: "Page", and Back at its end.
    let band = block(ui, 33.0);
    crate::rtl::paint(
        ui.painter(),
        pos2(band.min.x, band.center().y + 1.0),
        egui::Align2::LEFT_CENTER,
        crate::i18n::tr(&lang, "Page"),
        crate::theme::semibold(11.5),
        t.text_strong,
    );
    let back = place(ui, Rect::from_min_size(pos2(band.max.x - 58.0, band.center().y - 10.0), vec2(54.0, 20.0)), |ui| {
        outline_button(ui, crate::i18n::tr(&lang, "Back"), 54.0).clicked()
    });
    rule(ui);
    if back {
        app.ui.page_edit = None;
        app.select_tool("selection");
        return;
    }
    section(ui, crate::i18n::tr(&lang, "Page Size"), true);
    // Which page.
    let b = block(ui, FIELD_H);
    let names: Vec<String> = (0..d.page_count()).map(|i| app.session.page_label(i)).collect();
    let picked = place(ui, sub(b, 0.0, 0.0, 93.0, FIELD_H), |ui| {
        widgets::dropdown_list(ui, names.get(page).map_or("", String::as_str), 93.0, &names, Some(page))
    });
    if let Some(p) = picked {
        app.ui.page_edit = app.session.active().map(|st| (st.uid, p));
        crate::canvas::go_to_page(app, p);
        return;
    }
    ui.add_space(3.0);
    // Preset and orientation: this page alone.
    let (w, h) = (pg.width, pg.height);
    let landscape = w > h;
    let b = block(ui, FIELD_H);
    let mut size = None;
    place(ui, sub(b, 0.0, 0.0, 93.0, FIELD_H), |ui| {
        let resp = dropdown(ui, crate::i18n::tr(&lang, preset_name(w, h)), 93.0);
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(140.0);
            for p in PAGE_PRESETS {
                if ui.selectable_label(preset_name(w, h) == p.0, crate::i18n::tr(&lang, p.0)).clicked() {
                    size = Some(if landscape { (p.2, p.1) } else { (p.1, p.2) });
                    ui.close();
                }
            }
        });
    });
    place(ui, sub(b, 126.0, 0.0, 52.0, FIELD_H), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if icon_toggle(ui, "orient-portrait", !landscape, crate::i18n::tr(&lang, "Portrait")).clicked() && landscape {
            size = Some((h, w));
        }
        if icon_toggle(ui, "orient-landscape", landscape, crate::i18n::tr(&lang, "Landscape")).clicked() && !landscape {
            size = Some((h, w));
        }
    });
    ui.add_space(3.0);
    let b = block(ui, 2.0 * FIELD_H + 5.0);
    for (row, (label, v, key)) in [("W:", w, "width"), ("H:", h, "height")].into_iter().enumerate() {
        let y = row as f32 * 26.0;
        place(ui, sub(b, 0.0, y, 20.0, FIELD_H), |ui| widgets::caption_w(ui, label, 20.0));
        let nv = place(ui, sub(b, 21.0, y, 72.0, FIELD_H), |ui| {
            NumField::measure(&format!("page_{key}"), Some(v), u).width(72.0).spinner().range(1.0, 15552.0).show(ui)
        });
        if let Some(nv) = nv {
            size = Some(if key == "width" { (nv, h) } else { (w, nv) });
        }
    }
    if let Some((nw, nh)) = size {
        let _ = app.run("layout.pageSize", json!({"pages": [n], "width": nw, "height": nh, "anchor": app.ui.ref_point.min(8)}));
    }
    ui.add_space(6.0);
    let fw = full_width(ui);
    if outline_button(ui, crate::i18n::tr(&lang, "Margins and Columns"), fw).clicked() {
        crate::canvas::go_to_page(app, page);
        crate::menus::activate(app, "layout.marginsAndColumns", &Value::Null);
    }
    divider(ui);
    section(ui, crate::i18n::tr(&lang, "Quick Actions"), true);
    if outline_button(ui, crate::i18n::tr(&lang, "Import File"), fw).clicked() {
        let _ = app.run("app.placeDialog", json!({}));
    }
}

fn document_sections(app: &mut DesignApp, ui: &mut Ui) {
    let u = units(app);
    let Some(st) = app.session.active() else { return };
    let d = st.doc.clone();
    let (pw, ph) = (d.settings.page_width, d.settings.page_height);
    section(ui, crate::i18n::tr(&app.ui.language, "Document"), true);
    // Preset dropdown + orientation.
    let b = block(ui, FIELD_H);
    let mut preset = None;
    place(ui, sub(b, 0.0, 0.0, 93.0, FIELD_H), |ui| {
        let resp = dropdown(ui, preset_name(pw, ph), 93.0);
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(140.0);
            for p in PAGE_PRESETS {
                if ui.selectable_label(preset_name(pw, ph) == p.0, p.0).clicked() {
                    preset = Some((p.1, p.2));
                    ui.close();
                }
            }
        });
    });
    let landscape = pw > ph;
    let mut orient = None;
    place(ui, sub(b, 126.0, 0.0, 52.0, FIELD_H), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if icon_toggle(ui, "orient-portrait", !landscape, crate::i18n::tr(&app.ui.language, "Portrait")).clicked() && landscape {
            orient = Some(());
        }
        if icon_toggle(ui, "orient-landscape", landscape, crate::i18n::tr(&app.ui.language, "Landscape")).clicked() && !landscape {
            orient = Some(());
        }
    });
    if let Some((w, h)) = preset {
        let (w, h) = if landscape { (h, w) } else { (w, h) };
        let _ = app.run("layout.documentSetup", json!({"width": w, "height": h}));
    }
    if orient.is_some() {
        let _ = app.run("layout.documentSetup", json!({"width": ph, "height": pw}));
    }
    ui.add_space(3.0);
    // W / H, page count, facing pages.
    let b = block(ui, 2.0 * FIELD_H + 5.0);
    for (row, (label, v, key)) in [("W:", pw, "width"), ("H:", ph, "height")].into_iter().enumerate() {
        let y = row as f32 * 26.0;
        place(ui, sub(b, 0.0, y, 20.0, FIELD_H), |ui| widgets::caption_w(ui, label, 20.0));
        let nv =
            place(ui, sub(b, 21.0, y, 72.0, FIELD_H), |ui| NumField::measure(key, Some(v), u).width(72.0).spinner().range(1.0, 15552.0).show(ui));
        if let Some(nv) = nv {
            let _ = app.run("layout.documentSetup", json!({key: nv}));
        }
    }
    let n = d.page_count();
    let t = Tokens::get(ui.ctx());
    icons::paint(ui.painter(), sub(b, 127.0, 2.0, 17.0, 17.0), "page-count", t.icon);
    let nv = place(ui, sub(b, 150.0, 0.0, 68.0, FIELD_H), |ui| number(ui, "pagecount", Some(n as f64), "", 68.0, 0));
    if let Some(nv) = nv {
        let want = (nv.round() as usize).clamp(1, 9999);
        if want > n {
            let _ = app.run("layout.pages.insert", json!({"count": want - n, "after": n - 1}));
        } else if want < n {
            let _ = app.run("layout.pages.delete", json!({"pages": (want..n).collect::<Vec<_>>()}));
        }
    }
    let mut facing = d.settings.facing_pages;
    let changed = place(ui, sub(b, 126.0, 26.0, 100.0, FIELD_H), |ui| {
        widgets::checkbox(ui, &mut facing, crate::i18n::tr(&app.ui.language, "Facing Pages")).changed()
    });
    if changed {
        let _ = app.run("layout.documentSetup", json!({"facingPages": facing}));
    }
    // Margins.
    section(ui, crate::i18n::tr(&app.ui.language, "Margins"), true);
    let cur = crate::canvas::current_page(app).unwrap_or(0);
    if let Some(p) = d.page(cur).cloned() {
        let linked = temp_bool(ui, "margins_linked", true);
        let b = block(ui, 2.0 * FIELD_H + 5.0);
        let mut set: Option<pagenor_doc::Margins> = None;
        let fields = [
            ("margin-top", "Top", p.margins.top, 0.0, 0.0),
            ("margin-bottom", "Bottom", p.margins.bottom, 0.0, 26.0),
            ("margin-outside", if d.settings.facing_pages { "Outside" } else { "Right" }, p.margins.outside, 127.0, 0.0),
            ("margin-inside", if d.settings.facing_pages { "Inside" } else { "Left" }, p.margins.inside, 127.0, 26.0),
        ];
        for (k, (icon, tip, v, x, y)) in fields.into_iter().enumerate() {
            let ir = sub(b, x, y + 2.0, 17.0, 17.0);
            icons::paint(ui.painter(), ir, icon, t.icon);
            ui.interact(ir, ui.id().with(("micon", k)), Sense::hover()).on_hover_ui(|ui| {
                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, tip));
            });
            let nv = place(ui, sub(b, x + 20.0, y, 73.0, FIELD_H), |ui| {
                NumField::measure(tip, Some(v), u).width(73.0).spinner().range(0.0, 8000.0).show(ui)
            });
            if let Some(nv) = nv {
                let mut m = p.margins;
                if linked {
                    m = pagenor_doc::Margins { top: nv, bottom: nv, inside: nv, outside: nv };
                } else {
                    match k {
                        0 => m.top = nv,
                        1 => m.bottom = nv,
                        2 => m.outside = nv,
                        _ => m.inside = nv,
                    }
                }
                set = Some(m);
            }
        }
        let lr = sub(b, 99.0, 12.5, 22.0, FIELD_H);
        let clicked = place(ui, lr, |ui| {
            widgets::icon_toggle_sized(ui, if linked { "link" } else { "link-broken" }, linked, "Make all settings the same", vec2(22.0, 21.0))
                .clicked()
        });
        if clicked {
            set_temp_bool(ui, "margins_linked", !linked);
        }
        if let Some(m) = set {
            let _ = app.run("layout.marginsAndColumns", json!({"margins": m}));
        }
    }
    ui.add_space(6.0);
    let fw = full_width(ui);
    if outline_button(ui, crate::i18n::tr(&app.ui.language, "Adjust Layout"), fw).clicked() {
        crate::dialogs::open_document_setup(app);
    }
    divider(ui);
    // Page.
    section(ui, crate::i18n::tr(&app.ui.language, "Page"), true);
    let b = block(ui, FIELD_H);
    if let Some(pb) = crate::canvas::page_box(app) {
        let picked =
            place(ui, sub(b, 0.0, 0.0, 150.0, FIELD_H), |ui| widgets::dropdown_list(ui, pb.current_name(), 150.0, &pb.names, Some(pb.current)));
        if let Some(i) = picked
            && let Err(e) = crate::canvas::page_box_go(app, &pb, i)
        {
            app.status(e);
        }
    }
    let (add, del) = place(ui, sub(b, 172.0, 0.0, 50.0, FIELD_H), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let a = ui
            .add_enabled_ui(!app.session.active().is_some_and(|s| s.editing_parents), |ui| {
                widgets::icon_toggle_sized(ui, "style-new", false, "Insert Page", vec2(22.0, 21.0))
            })
            .inner
            .clicked();
        let d = ui
            .add_enabled_ui(!app.session.active().is_some_and(|s| s.editing_parents), |ui| {
                widgets::icon_toggle_sized(ui, "trash", false, "Delete Page", vec2(22.0, 21.0))
            })
            .inner
            .clicked();
        (a, d)
    });
    if add {
        let _ = app.run("layout.pages.insert", json!({"after": cur, "count": 1}));
    }
    if del {
        let _ = crate::dialogs::delete_pages(app, vec![cur]);
    }
    ui.add_space(3.0);
    if outline_button(ui, crate::i18n::tr(&app.ui.language, "Edit Page"), fw).clicked() {
        // As in InDesign: the Page tool on this page; Properties shows the page's own settings.
        app.select_tool("page");
        app.ui.page_edit = app.session.active().map(|st| (st.uid, cur));
    }
    divider(ui);
    // Rulers & Grids / Guides: icon toggle rows.
    let (mut rulers, mut bl, mut dg) = (app.ui.rulers, app.ui.baseline_grid, app.ui.document_grid);
    section_row(ui, crate::i18n::tr(&app.ui.language, "Rulers & Grids"), |ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        if icon_toggle(ui, "grid-document", dg, crate::i18n::tr(&app.ui.language, "Show Document Grid")).clicked() {
            dg = !dg;
        }
        if icon_toggle(ui, "grid-baseline", bl, crate::i18n::tr(&app.ui.language, "Show Baseline Grid")).clicked() {
            bl = !bl;
        }
        if icon_toggle(ui, "rulers", rulers, crate::i18n::tr(&app.ui.language, "Show Rulers")).clicked() {
            rulers = !rulers;
        }
    });
    if rulers != app.ui.rulers {
        let _ = app.run("view.rulers", json!({}));
    }
    if bl != app.ui.baseline_grid {
        let _ = app.run("view.baselineGrid", json!({}));
    }
    if dg != app.ui.document_grid {
        let _ = app.run("view.documentGrid", json!({}));
    }
    rule(ui);
    let (mut guides, mut locked, mut smart) = (app.ui.guides, app.ui.guides_locked, app.ui.smart_guides);
    section_row(ui, crate::i18n::tr(&app.ui.language, "Guides"), |ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        if icon_toggle(ui, "guides-smart", smart, crate::i18n::tr(&app.ui.language, "Smart Guides")).clicked() {
            smart = !smart;
        }
        if icon_toggle(ui, "guides-lock", locked, crate::i18n::tr(&app.ui.language, "Lock Guides")).clicked() {
            locked = !locked;
        }
        if icon_toggle(ui, "guides-show", guides, crate::i18n::tr(&app.ui.language, "Show Guides")).clicked() {
            guides = !guides;
        }
    });
    if guides != app.ui.guides {
        let _ = app.run("view.guides", json!({}));
    }
    if smart != app.ui.smart_guides {
        let _ = app.run("view.smartGuides", json!({}));
    }
    app.ui.guides_locked = locked;
    rule(ui);
    section(ui, crate::i18n::tr(&app.ui.language, "Quick Actions"), true);
    let (a, b) = button_pair(ui, crate::i18n::tr(&app.ui.language, "Import File"), crate::i18n::tr(&app.ui.language, "Insert Page"));
    if a {
        let _ = app.run("app.placeDialog", json!({}));
    }
    if b {
        let _ = app.run("layout.pages.insert", json!({"after": cur, "count": 1}));
    }
}

// ---------------------------------------------------------------- Objects

/// The 9-point reference-point proxy; returns a newly picked point (0..8, row-major).
pub(crate) fn ref_point_proxy(ui: &mut Ui, r: Rect, cur: u8) -> Option<u8> {
    let t = Tokens::get(ui.ctx());
    let mut out = None;
    let pitch = r.width() / 3.0;
    for i in 0..9u8 {
        let c = pos2(r.min.x + pitch * (i % 3) as f32 + pitch / 2.0, r.min.y + pitch * (i / 3) as f32 + pitch / 2.0);
        let sq = Rect::from_center_size(c, vec2(6.0, 6.0));
        let resp = ui.interact(sq.expand(1.5), ui.id().with(("refpt", i)), Sense::click());
        if i == cur {
            ui.painter().rect_filled(sq.expand(0.5), 0.0, egui::Color32::WHITE);
        } else {
            ui.painter().rect_stroke(sq, 0.0, Stroke::new(1.0, if resp.hovered() { t.text_strong } else { t.icon }), StrokeKind::Inside);
        }
        if resp.clicked() {
            out = Some(i);
        }
    }
    // Connecting lines between the squares.
    for k in 0..3 {
        let y = r.min.y + pitch * k as f32 + pitch / 2.0;
        let x = r.min.x + pitch * k as f32 + pitch / 2.0;
        for j in 0..2 {
            let a = r.min.x + pitch * j as f32 + pitch / 2.0 + 3.0;
            ui.painter().line_segment([pos2(a, y), pos2(a + pitch - 6.0, y)], Stroke::new(1.0, t.icon));
            let a = r.min.y + pitch * j as f32 + pitch / 2.0 + 3.0;
            ui.painter().line_segment([pos2(x, a), pos2(x, a + pitch - 6.0)], Stroke::new(1.0, t.icon));
        }
    }
    out
}

fn transform_section(app: &mut DesignApp, ui: &mut Ui, i: &SelInfo) {
    let u = units(app);
    let rp = app.ui.ref_point;
    let b = block(ui, 2.0 * FIELD_H + 4.0);
    // Reference-point position of the bounds.
    let r = i.page_rect;
    let (fx, fy) = ((rp % 3) as f64 / 2.0, (rp / 3) as f64 / 2.0);
    let (x, y) = (r.x0 + r.width() * fx, r.y0 + r.height() * fy);
    if let Some(p) = ref_point_proxy(ui, sub(b, 5.0, 10.0, 26.0, 26.0), rp) {
        app.ui.ref_point = p;
    }
    let constrain = temp_bool(ui, "constrain_wh", false);
    let mut set = serde_json::Map::new();
    for (row, (lx, vx, kx, lw, vw, kw)) in
        [("X:", x, "x", "W:", r.width(), "width"), ("Y:", y, "y", "H:", r.height(), "height")].into_iter().enumerate()
    {
        let yy = row as f32 * 25.0;
        place(ui, sub(b, 40.0, yy, 18.0, FIELD_H), |ui| widgets::caption_w(ui, lx, 18.0));
        if let Some(v) = place(ui, sub(b, 59.0, yy, 54.0, FIELD_H), |ui| measure(ui, kx, Some(vx), u, 54.0)) {
            set.insert(kx.into(), json!(v));
        }
        place(ui, sub(b, 120.0, yy, 19.0, FIELD_H), |ui| widgets::caption_w(ui, lw, 19.0));
        if let Some(v) = place(ui, sub(b, 140.0, yy, 54.0, FIELD_H), |ui| measure(ui, kw, Some(vw), u, 54.0)) {
            set.insert(kw.into(), json!(v));
            if constrain && vw > 0.0 {
                let k = v / vw;
                let (ok, ov) = if kw == "width" { ("height", r.height()) } else { ("width", r.width()) };
                set.insert(ok.into(), json!(ov * k));
            }
        }
    }
    let clicked = place(ui, sub(b, 200.0, 12.0, 22.0, FIELD_H), |ui| {
        widgets::icon_toggle_sized(
            ui,
            if constrain { "link" } else { "link-broken" },
            constrain,
            "Constrain proportions for width and height",
            vec2(22.0, 21.0),
        )
        .clicked()
    });
    if clicked {
        set_temp_bool(ui, "constrain_wh", !constrain);
    }
    if !set.is_empty() {
        set.insert("ref".into(), json!(rp));
        let _ = app.run("transform.set", Value::Object(set));
    }
    transform_angles(app, ui, rp);
    if more_options(ui, &app.ui.language).clicked() {
        app.ui.open_panel = Some("info".into());
    }
}

/// Properties › Transform, below X/Y/W/H as in InDesign: rotation and shear angles beside the
/// X and Y scales (totals, as Transformations are Totals), then rotate a quarter turn and flip.
fn transform_angles(app: &mut DesignApp, ui: &mut Ui, rp: u8) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language.clone();
    let tv = app.session.execute("transform.info", &json!({})).ok();
    let content = app.session.active().is_some_and(|st| st.selection.content);
    let tv_get = |k: &str| tv.as_ref().and_then(|v| if content { v["content"][k].as_f64() } else { v[k].as_f64() });
    ui.add_space(4.0);
    let b = block(ui, 2.0 * FIELD_H + 4.0);
    let mut set = serde_json::Map::new();
    let rows = [
        [("tool-rotate", "Rotation Angle", "rotation", "°", "p_rot"), ("tool-scale", "Scale X Percentage", "scaleX", "%", "p_sx")],
        [("tool-shear", "Shear X Angle", "shear", "°", "p_shear"), ("tool-scale", "Scale Y Percentage", "scaleY", "%", "p_sy")],
    ];
    for (row, cells) in rows.into_iter().enumerate() {
        let yy = row as f32 * 25.0;
        for (col, (icon, tip, key, suffix, id)) in cells.into_iter().enumerate() {
            let x = if col == 0 { 40.0 } else { 120.0 };
            let ir = sub(b, x, yy + 2.0, 17.0, 17.0);
            icons::paint(ui.painter(), ir, icon, t.icon);
            ui.interact(ir, ui.id().with(id), Sense::hover()).on_hover_text(crate::i18n::tr(&lang, tip));
            if let Some(v) = place(ui, sub(b, x + 19.0, yy, 54.0, FIELD_H), |ui| widgets::number(ui, id, tv_get(key), suffix, 54.0, 1)) {
                set.insert(key.into(), json!(v));
            }
        }
    }
    if !set.is_empty() {
        set.insert("ref".into(), json!(rp));
        let _ = app.run("transform.set", Value::Object(set));
    }
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(36.0);
        ui.spacing_mut().item_spacing.x = 10.0;
        for (icon, tip, cmd, params) in [
            ("rotate-cw", "Rotate 90° Clockwise", "transform.rotate", json!({"angle": -90})),
            ("rotate-ccw", "Rotate 90° Counterclockwise", "transform.rotate", json!({"angle": 90})),
            ("flip-h", "Flip Horizontal", "transform.flip", json!({"axis": "horizontal"})),
            ("flip-v", "Flip Vertical", "transform.flip", json!({"axis": "vertical"})),
        ] {
            let label = crate::i18n::tr(&lang, tip);
            let resp = icon_toggle(ui, icon, false, label);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label));
            if resp.clicked() {
                let _ = app.run(cmd, params);
            }
        }
    });
}

/// A stroke-type preview dropdown (light box with the line style).
pub(crate) fn stroke_type_dropdown(app: &mut DesignApp, ui: &mut Ui, cur: &str, w: f32) {
    const TYPES: &[(&str, &str)] = &[
        ("Solid", "solid"),
        ("Dashed", "dashed"),
        ("Dotted", "dotted"),
        ("Thick - Thin", "thickThin"),
        ("Thin - Thick", "thinThick"),
        ("Thin - Thin", "thinThin"),
        ("Thick - Thick", "thickThick"),
    ];
    let resp = preview_dropdown(ui, w, |p, r| paint_stroke_type(p, r, cur));
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(140.0);
        for (label, kind) in TYPES {
            if ui.selectable_label(*kind == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                let ty = if *kind == "dashed" { json!({"kind": "dashed", "pattern": [12.0, 4.0]}) } else { json!({"kind": kind}) };
                let _ = app.run("object.stroke", json!({"type": ty}));
                ui.close();
            }
        }
    });
}

fn paint_stroke_type(p: &egui::Painter, r: Rect, kind: &str) {
    let c = egui::Color32::BLACK;
    let (x0, x1, y) = (r.min.x + 5.0, r.max.x - 5.0, r.center().y);
    match kind {
        "dashed" => {
            let mut x = x0;
            while x < x1 {
                p.line_segment([pos2(x, y), pos2((x + 6.0).min(x1), y)], Stroke::new(4.0, c));
                x += 9.0;
            }
        }
        "dotted" => {
            let mut x = x0 + 2.0;
            while x < x1 {
                p.circle_filled(pos2(x, y), 2.0, c);
                x += 6.0;
            }
        }
        "thickThin" | "thinThick" | "thinThin" | "thickThick" => {
            let (a, b) = match kind {
                "thickThin" => (3.0, 1.0),
                "thinThick" => (1.0, 3.0),
                "thinThin" => (1.0, 1.0),
                _ => (2.5, 2.5),
            };
            p.line_segment([pos2(x0, y - 3.0), pos2(x1, y - 3.0)], Stroke::new(a, c));
            p.line_segment([pos2(x0, y + 3.0), pos2(x1, y + 3.0)], Stroke::new(b, c));
        }
        _ => {
            p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(5.0, c));
        }
    }
}

/// A dropdown whose face is a light preview box (stroke type, corner shape).
fn preview_dropdown(ui: &mut Ui, w: f32, paint: impl FnOnce(&egui::Painter, Rect)) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(w, FIELD_H), Sense::click());
    let face = Rect::from_min_max(r.min, pos2(r.max.x - widgets::SEG_W, r.max.y));
    ui.painter().rect_filled(face, 0.0, egui::Color32::from_gray(0xdf));
    paint(ui.painter(), face);
    let seg = Rect::from_min_max(pos2(face.max.x, r.min.y), r.max);
    ui.painter().rect_filled(seg, 0.0, if resp.hovered() { t.hover } else { t.input });
    widgets::chevron_down(ui.painter(), seg.center(), t.icon);
    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, t.field_border), StrokeKind::Inside);
    resp
}

fn paint_corner_shape(p: &egui::Painter, r: Rect, shape: CornerShape) {
    let c = egui::Color32::BLACK;
    let s = Stroke::new(1.5, c);
    let (x0, y0, x1, y1) = (r.min.x + 4.0, r.min.y + 4.0, r.max.x - 9.0, r.max.y - 3.0);
    let k = 8.0;
    let pts: Vec<egui::Pos2> = match shape {
        CornerShape::None => vec![pos2(x0, y0), pos2(x1, y0), pos2(x1, y1)],
        CornerShape::Bevel => vec![pos2(x0, y0), pos2(x1 - k, y0), pos2(x1, y0 + k), pos2(x1, y1)],
        CornerShape::Inset => vec![pos2(x0, y0), pos2(x1 - k, y0), pos2(x1 - k, y0 + k), pos2(x1, y0 + k), pos2(x1, y1)],
        CornerShape::Rounded | CornerShape::InverseRounded | CornerShape::Fancy => {
            let mut v = vec![pos2(x0, y0)];
            for i in 0..=8 {
                let a = i as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
                v.push(if shape == CornerShape::InverseRounded {
                    pos2(x1 - k * a.cos(), y0 + k * a.sin())
                } else {
                    pos2(x1 - k + k * a.sin(), y0 + k - k * a.cos())
                });
            }
            v.push(pos2(x1, y1));
            v
        }
    };
    p.add(egui::Shape::line(pts, s));
}

pub(crate) fn corner_type_dropdown(app: &mut DesignApp, ui: &mut Ui, shape: CornerShape, size: f64, width: f32) {
    let resp = preview_dropdown(ui, width, |p, r| paint_corner_shape(p, r, shape));
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(140.0);
        for s in CornerShape::ALL {
            if ui.selectable_label(s == shape, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, s.label()))).clicked() {
                let _ = app.run("object.cornerOptions", json!({"shape": s, "size": if size > 0.0 { size } else { 12.0 }}));
                ui.close();
            }
        }
    });
}

fn appearance_section(app: &mut DesignApp, ui: &mut Ui, i: &SelInfo) {
    let t = Tokens::get(ui.ctx());
    let Some(doc) = app.session.active().map(|d| d.doc.clone()) else { return };
    // Every selected object is a text frame: the popups offer Apply To Frame or Text, for one
    // frame or several, as InDesign's do.
    let text_frames =
        i.is_text && app.session.active().is_some_and(|st| st.selection.items.iter().all(|id| doc.item(*id).is_some_and(|it| it.is_text_frame())));
    // Fill.
    let b = block(ui, FIELD_H);
    let (fc, fg) = widgets::swatch_colors(&doc, &i.fill, 1.0);
    let chip = sub(b, 4.0, 2.0, 17.0, 17.0);
    widgets::paint_chip(ui.painter(), chip, fc, fg);
    ui.painter().rect_stroke(chip, 0.0, Stroke::new(1.0, t.field_border), StrokeKind::Inside);
    let resp = ui.interact(chip, ui.id().with("fillchip"), Sense::click()).on_hover_text(format!("Fill: {} (double-click: Color Picker)", i.fill));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Fill swatch"));
    if chip_double_clicked(ui, &resp) {
        egui::Popup::close_all(ui.ctx());
        appearance_picker(app, ui, &doc, &i.fill, false, i.is_text && i.count == 1);
    } else {
        swatch_menu(app, &resp, &doc, &i.fill, false, text_frames, false);
    }
    crate::rtl::paint(
        ui.painter(),
        b.min + vec2(34.0, FIELD_H / 2.0),
        egui::Align2::LEFT_CENTER,
        crate::i18n::tr(&app.ui.language, "Fill"),
        egui::FontId::proportional(11.5),
        t.text,
    );
    ui.add_space(4.0);
    // Stroke.
    let b = block(ui, FIELD_H);
    let (sc, _) = widgets::swatch_colors(&doc, &i.stroke, 1.0);
    let chip = sub(b, 4.0, 2.0, 17.0, 17.0);
    widgets::paint_stroke_chip(ui.painter(), chip, sc, egui::Color32::from_gray(20));
    ui.painter().rect_stroke(chip, 0.0, Stroke::new(1.0, t.field_border), StrokeKind::Inside);
    let resp =
        ui.interact(chip, ui.id().with("strokechip"), Sense::click()).on_hover_text(format!("Stroke: {} (double-click: Color Picker)", i.stroke));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Stroke swatch"));
    if chip_double_clicked(ui, &resp) {
        egui::Popup::close_all(ui.ctx());
        appearance_picker(app, ui, &doc, &i.stroke, true, i.is_text && i.count == 1);
    } else {
        swatch_menu(app, &resp, &doc, &i.stroke, true, text_frames, false);
    }
    if place(ui, sub(b, 34.0, 0.0, 56.0, FIELD_H), |ui| link_label(ui, crate::i18n::tr(&app.ui.language, "Stroke"), 56.0)).clicked() {
        app.ui.open_panel = Some("stroke".into());
    }
    const WEIGHTS: &[f64] = &[0.0, 0.25, 0.5, 0.75, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 20.0, 30.0, 40.0, 50.0, 100.0];
    if let Some(v) = place(ui, sub(b, 96.0, 0.0, 69.0, FIELD_H), |ui| {
        NumField::number("sw", Some(i.stroke_weight), " pt", 3).width(69.0).spinner().presets(WEIGHTS).range(0.0, 800.0).show(ui)
    }) {
        let _ = app.run("object.stroke", json!({"weight": v}));
    }
    let kind = i.stroke_kind.clone();
    place(ui, sub(b, 171.0, 0.0, 54.0, FIELD_H), |ui| stroke_type_dropdown(app, ui, &kind, 54.0));
    ui.add_space(4.0);
    // Corner.
    let b = block(ui, FIELD_H);
    icons::paint(ui.painter(), sub(b, 3.0, 1.0, 19.0, 19.0), "corner", t.accent);
    if place(ui, sub(b, 34.0, 0.0, 56.0, FIELD_H), |ui| link_label(ui, crate::i18n::tr(&app.ui.language, "Corner"), 56.0)).clicked() {
        app.ui.dialog = Some(crate::dialogs::Dialog::new("frameSize", json!({})));
    }
    let (shape, size) = i.corner;
    if let Some(v) = place(ui, sub(b, 96.0, 0.0, 69.0, FIELD_H), |ui| {
        NumField::measure("corner", Some(size), Unit::Points).width(69.0).spinner().range(0.0, 1000.0).show(ui)
    }) {
        let sh = if shape == CornerShape::None { CornerShape::Rounded } else { shape };
        let _ = app.run("object.cornerOptions", json!({"shape": sh, "size": v}));
    }
    place(ui, sub(b, 171.0, 0.0, 54.0, FIELD_H), |ui| {
        corner_type_dropdown(app, ui, shape, size, 54.0);
    });
    ui.add_space(4.0);
    // Opacity.
    let b = block(ui, FIELD_H);
    icons::paint(ui.painter(), sub(b, 3.0, 1.0, 19.0, 19.0), "opacity", t.icon);
    if place(ui, sub(b, 34.0, 0.0, 56.0, FIELD_H), |ui| link_label(ui, crate::i18n::tr(&app.ui.language, "Opacity"), 56.0)).clicked() {
        app.ui.open_panel = Some("effects".into());
    }
    if let Some(v) = place(ui, sub(b, 96.0, 0.0, 51.0, FIELD_H), |ui| {
        NumField::number("opacity", Some((i.opacity * 100.0).round()), "%", 0).width(51.0).range(0.0, 100.0).show(ui)
    }) {
        let _ = app.run("object.opacity", json!({"opacity": v / 100.0}));
    }
    let more = sub(b, 147.0, 0.0, 18.0, FIELD_H);
    let mresp = ui.interact(more, ui.id().with("opmore"), Sense::click());
    ui.painter().rect(more, 0.0, if mresp.hovered() { t.hover } else { t.input }, Stroke::new(1.0, t.field_border), StrokeKind::Inside);
    icons::paint(ui.painter(), more.shrink(4.0), "chevron-right", t.icon);
    if mresp.clicked() {
        app.ui.open_panel = Some("effects".into());
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if icon_toggle(ui, "frame-dashed", false, crate::i18n::tr(&app.ui.language, "Frame Fitting")).clicked() {
            app.ui.open_panel = Some("textWrap".into());
        }
        if icon_toggle(ui, "fx", i.shadow, crate::i18n::tr(&app.ui.language, "Effects: Drop Shadow")).clicked() {
            let _ = app.run("object.dropShadow", json!({"on": !i.shadow}));
        }
    });
}

/// The first click opens a popup, which captures subsequent background clicks.
/// Accept repeated clicks on its own anchor even while that popup owns input.
/// A recent click elsewhere can also make egui classify a double click as a triple.
fn chip_double_clicked(ui: &Ui, resp: &egui::Response) -> bool {
    resp.double_clicked()
        || resp.triple_clicked()
        || (ui.is_enabled()
            && egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(resp))
            && ui.input(|i| {
                (i.pointer.button_double_clicked(egui::PointerButton::Primary) || i.pointer.button_triple_clicked(egui::PointerButton::Primary))
                    && i.pointer.interact_pos().is_some_and(|pos| resp.rect.contains(pos))
            }))
}

/// Keep the picker on the explicit text target chosen in this popup.
fn appearance_picker(app: &mut DesignApp, ui: &Ui, doc: &pagenor_doc::Document, swatch: &str, stroke: bool, text_frame: bool) {
    let text = text_frame && ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new(("swatch_apply_to_text", stroke)))).unwrap_or(false);
    let key = if stroke { "stroke" } else { "fill" };
    let swatch = if text {
        text_attrs(app).and_then(|a| a["chars"][key].as_str().map(str::to_string)).unwrap_or_else(|| swatch.into())
    } else {
        swatch.into()
    };
    let hex = doc.resolve_color(&swatch, 1.0).map(|color| color.to_hex()).unwrap_or_else(|| "#000000".into());
    app.ui.dialog = Some(crate::dialogs::Dialog::new("colorPicker", json!({"target":key, "hex":hex, "text":text})));
}

/// The Fill (or Stroke) popup of Properties › Appearance, as InDesign's: Apply To (a text frame's
/// frame or its text), the tint, then the swatches. `cur` is the frame's swatch. With `text_only`
/// (text selected) it colours the selected text.
fn swatch_menu(app: &mut DesignApp, resp: &egui::Response, doc: &pagenor_doc::Document, cur: &str, stroke: bool, text_frame: bool, text_only: bool) {
    let lang = app.ui.language.clone();
    let tr = |s: &'static str| crate::i18n::tr(&lang, s);
    let to_text_id = egui::Id::new(("swatch_apply_to_text", stroke));
    let to_text = text_only || text_frame && resp.ctx.data(|d| d.get_temp::<bool>(to_text_id)).unwrap_or(false);
    // What the popup shows and changes: the frame's fill or stroke, or its text's.
    let (key, tint_key) = if stroke { ("stroke", "strokeTint") } else { ("fill", "fillTint") };
    let (cur, tint) = if to_text {
        let chars = super::text_attrs(app).map(|a| a["chars"].clone()).unwrap_or_default();
        (chars[key].as_str().unwrap_or("").to_string(), chars[tint_key].as_f64().unwrap_or(1.0))
    } else {
        (cur.to_string(), f64::from(super::sel_tint(app, stroke)))
    };
    let mut picked = None;
    let mut new_tint = None;
    let mut switch = None;
    egui::Popup::menu(resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(220.0);
        ui.set_max_width(280.0);
        if text_frame {
            ui.horizontal(|ui| {
                crate::rtl::label(ui, tr("Apply To:"));
                for (label, text) in [("Frame", false), ("Text", true)] {
                    if ui.selectable_label(to_text == text, crate::rtl::widget(ui, tr(label))).clicked() {
                        switch = Some(text);
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            crate::rtl::label(ui, tr("Tint:"));
            if let Some(v) = NumField::number(if stroke { "stroke_tint" } else { "fill_tint" }, Some((tint * 100.0).round()), "%", 0)
                .width(60.0)
                .range(0.0, 100.0)
                .show(ui)
            {
                new_tint = Some(v / 100.0);
            }
        });
        ui.separator();
        picked = super::swatch_list(ui, doc, &cur);
        if picked.is_some() {
            ui.close();
        }
    });
    if let Some(t) = switch {
        resp.ctx.data_mut(|d| d.insert_temp(to_text_id, t));
    }
    let cmd = |app: &mut DesignApp, attrs: Value| {
        if to_text {
            let _ = app.run("type.char", json!({ "attrs": attrs }));
        } else {
            let mut p = attrs.as_object().cloned().unwrap_or_default();
            // object.fill / object.stroke name the swatch `swatch` and the tint `tint`.
            if let Some(v) = p.remove(key) {
                p.insert("swatch".into(), v);
            }
            if let Some(v) = p.remove(tint_key) {
                p.insert("tint".into(), v);
            }
            let _ = app.run(if stroke { "object.stroke" } else { "object.fill" }, Value::Object(p));
        }
    };
    if let Some(n) = picked {
        cmd(app, json!({ key: n }));
    } else if let Some(t) = new_tint {
        cmd(app, json!({ tint_key: t }));
    }
}

/// The Align To button's glyph shows what the objects align to, as InDesign's.
fn align_to_icon(to: &str) -> &'static str {
    match to {
        "keyObject" => "align-to-key",
        "margins" => "align-to-margins",
        "page" => "align-to-page",
        "spread" => "align-to-spread",
        _ => "align-to",
    }
}

fn align_row(app: &mut DesignApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let to = app.ui.align_to.clone();
        let resp = icon_toggle(ui, align_to_icon(&to), false, &format!("Align To: {to}"));
        egui::Popup::menu(&resp).show(|ui| {
            for (label, id) in [
                ("Align to Selection", "selection"),
                ("Align to Key Object", "keyObject"),
                ("Align to Margins", "margins"),
                ("Align to Page", "page"),
                ("Align to Spread", "spread"),
            ] {
                if ui.selectable_label(app.ui.align_to == id, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                    app.ui.align_to = id.into();
                    ui.close();
                }
            }
        });
        let (r, _) = ui.allocate_exact_size(vec2(1.0, FIELD_H), Sense::hover());
        ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, t.section_divider.gamma_multiply(1.6)));
        for (edge, icon, tip) in [
            ("left", "objalign-left", "Align left edges"),
            ("hcenter", "objalign-hcenter", "Align horizontal centers"),
            ("right", "objalign-right", "Align right edges"),
            ("top", "objalign-top", "Align top edges"),
            ("vcenter", "objalign-vcenter", "Align vertical centers"),
            ("bottom", "objalign-bottom", "Align bottom edges"),
        ] {
            if icon_toggle(ui, icon, false, crate::i18n::tr(&app.ui.language, tip)).clicked() {
                let _ = app.run("object.align", json!({"edge": edge, "to": to}));
            }
        }
    });
}

/// Properties › Align with several objects selected, as InDesign's: Distribute Objects (by an
/// edge or the centres) and Distribute Spacing (equal gaps), each with Use Spacing and its
/// amount in the document's units.
fn distribute_rows(app: &mut DesignApp, ui: &mut Ui, count: usize) {
    let lang = app.ui.language.clone();
    let unit = units(app);
    let mut run = None;
    let groups: [(&str, &str, &[(&str, &str, &str)]); 2] = [
        (
            "Distribute Objects:",
            "props_distribute_objects",
            &[
                ("dist-top", "top", "Distribute top edges"),
                ("dist-vcenter", "vcenter", "Distribute vertical centers"),
                ("dist-bottom", "bottom", "Distribute bottom edges"),
                ("dist-left", "left", "Distribute left edges"),
                ("dist-hcenter", "hcenter", "Distribute horizontal centers"),
                ("dist-right", "right", "Distribute right edges"),
            ],
        ),
        (
            "Distribute Spacing:",
            "props_distribute_spacing",
            &[("object-distribute-v", "vertical", "Distribute vertical space"), ("object-distribute-h", "horizontal", "Distribute horizontal space")],
        ),
    ];
    for (title, key, buttons) in groups {
        let id = egui::Id::new(key);
        let (mut on, mut amount): (bool, f64) = ui.data(|d| d.get_temp(id)).unwrap_or((false, 0.0));
        ui.add_space(6.0);
        widgets::caption(ui, crate::i18n::tr(&lang, title));
        // Two objects are distributed only by a spacing, as in InDesign: without Use Spacing the
        // buttons need three or more.
        let enabled = on || count >= 3;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (icon, what, tip) in buttons {
                let b = ui.add_enabled_ui(enabled, |ui| icon_toggle(ui, icon, false, crate::i18n::tr(&lang, tip))).inner;
                if b.on_disabled_hover_text(crate::i18n::tr(&lang, "Select three or more objects, or use spacing.")).clicked() {
                    let mut p = if key == "props_distribute_objects" { json!({"edge": what}) } else { json!({"axis": what, "by": "spacing"}) };
                    if on {
                        p["spacing"] = json!(amount);
                    }
                    run = Some(p);
                }
            }
        });
        ui.horizontal(|ui| {
            widgets::checkbox(ui, &mut on, crate::i18n::tr(&lang, "Use Spacing"));
            ui.add_enabled_ui(on, |ui| {
                if let Some(v) = widgets::spin_measure(ui, &format!("{key}_amount"), Some(amount), unit, 84.0) {
                    amount = v;
                }
            });
        });
        ui.data_mut(|d| d.insert_temp(id, (on, amount)));
    }
    if let Some(p) = run {
        let _ = app.run("object.distribute", p);
    }
}

fn wrap_section(app: &mut DesignApp, ui: &mut Ui, i: &SelInfo) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        for (icon, mode, tip) in [
            ("wrap-none", "none", "No Text Wrap"),
            ("wrap-bbox", "boundingBox", "Wrap Around Bounding Box"),
            ("wrap-contour", "contour", "Wrap Around Object Shape"),
            ("wrap-jump", "jumpObject", "Jump Object"),
            ("wrap-next", "jumpToNextColumn", "Jump to Next Column"),
        ] {
            if icon_toggle(ui, icon, i.wrap == mode, crate::i18n::tr(&app.ui.language, tip)).clicked() {
                let _ = app.run("object.textWrap", json!({"mode": mode}));
            }
        }
        ui.add_space(2.0);
        let mut inv = i.wrap_invert;
        let enabled = i.wrap != "none";
        let r = ui.add_enabled_ui(enabled, |ui| widgets::checkbox(ui, &mut inv, crate::i18n::tr(&app.ui.language, "Invert"))).inner;
        if r.changed() {
            let _ = app.run("object.textWrap", json!({"mode": null, "invert": inv}));
        }
    });
    wrap_offsets(app, ui, i);
    if more_options(ui, &app.ui.language).clicked() {
        app.ui.open_panel = Some("textWrap".into());
    }
}

/// The wrap offsets under the wrap buttons, as InDesign's Properties panel shows them: Top and
/// Bottom, the link that makes all four the same, then Left and Right. Greyed with no wrap.
fn wrap_offsets(app: &mut DesignApp, ui: &mut Ui, i: &SelInfo) {
    let t = Tokens::get(ui.ctx());
    let lang = app.ui.language.clone();
    let tr = |s: &str| crate::i18n::tr(&lang, s).to_string();
    let u = units(app);
    let enabled = i.wrap != "none";
    let offsets = i.wrap_offsets;
    ui.add_space(4.0);
    let b = block(ui, 2.0 * FIELD_H + 5.0);
    let mut set = None;
    // The link's state belongs to the selection: another selection starts linked again when its
    // four offsets are the same.
    let selected: Vec<u64> = app.session.active().map(|st| st.selection.items.iter().map(|i| i.0).collect()).unwrap_or_default();
    let link_id = egui::Id::new(("prop_wrap_linked", app.session.active().map(|st| st.uid), selected));
    ui.add_enabled_ui(enabled, |ui| {
        // Linked while the four are the same, until the link is clicked.
        let same = offsets.iter().all(|v| (v - offsets[0]).abs() < 1e-9);
        let linked = ui.data(|d| d.get_temp::<bool>(link_id)).unwrap_or(same);
        // Offsets are [top, left, bottom, right].
        for (k, key, icon, tip, x, y) in [
            (0, "wrapTop", "margin-top", "Top", 0.0, 0.0),
            (2, "wrapBottom", "margin-bottom", "Bottom", 0.0, FIELD_H + 5.0),
            (1, "wrapLeft", "margin-inside", "Left", 140.0, 0.0),
            (3, "wrapRight", "margin-outside", "Right", 140.0, FIELD_H + 5.0),
        ] {
            let ir = sub(b, x, y + 2.0, 17.0, 17.0);
            icons::paint(ui.painter(), ir, icon, if enabled { t.icon } else { t.text_dim });
            ui.interact(ir, ui.id().with(("prop_wrap_off", k)), Sense::hover()).on_hover_ui(|ui| {
                crate::rtl::label(ui, tr(tip));
            });
            let nv = place(ui, sub(b, x + 20.0, y, 76.0, FIELD_H), |ui| {
                NumField::measure(key, Some(offsets[k]), u).width(76.0).spinner().range(-8000.0, 8000.0).enabled(enabled).show(ui)
            });
            if let Some(v) = nv {
                // Linked, all four; else this side alone, each object keeping its other offsets.
                let mut o = [None; 4];
                if linked {
                    o = [Some(v); 4];
                } else {
                    o[k] = Some(v);
                }
                set = Some(o);
            }
        }
        if place(ui, sub(b, 106.0, (FIELD_H + 5.0) / 2.0, 22.0, FIELD_H), |ui| {
            widgets::icon_toggle_sized(ui, if linked { "link" } else { "link-broken" }, linked, &tr("Make all settings the same"), vec2(22.0, 21.0))
                .clicked()
        }) {
            ui.data_mut(|d| d.insert_temp(link_id, !linked));
        }
    });
    if let Some(o) = set {
        // Each object keeps its own mode: only the offsets change.
        let _ = app.run("object.textWrap", json!({"mode": null, "offset": o}));
    }
}

fn arrange_menu(app: &mut DesignApp, resp: &egui::Response) {
    egui::Popup::menu(resp).show(|ui| {
        for (label, cmd) in [
            ("Bring to Front", "object.bringToFront"),
            ("Bring Forward", "object.bringForward"),
            ("Send Backward", "object.sendBackward"),
            ("Send to Back", "object.sendToBack"),
        ] {
            if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                let _ = app.run(cmd, json!({}));
                ui.close();
            }
        }
    });
}

fn convert_shape_menu(app: &mut DesignApp, resp: &egui::Response) {
    egui::Popup::menu(resp).show(|ui| {
        for (label, to) in [
            ("Rectangle", "rectangle"),
            ("Rounded Rectangle", "roundedRectangle"),
            ("Beveled Rectangle", "beveledRectangle"),
            ("Inverse Rounded Rectangle", "inverseRoundedRectangle"),
            ("Ellipse", "ellipse"),
            ("Triangle", "triangle"),
            ("Polygon", "polygon"),
            ("Line", "line"),
            ("Orthogonal Line", "orthogonalLine"),
        ] {
            if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                if let Err(e) = app.run("object.convertShape", json!({"to": to})) {
                    app.status(format!("Convert Shape: {e}"));
                }
                ui.close();
            }
        }
    });
}

fn quick_actions_object(app: &mut DesignApp, ui: &mut Ui, i: &SelInfo) {
    let fw = full_width(ui);
    let hw = (fw - 10.0) / 2.0;
    if i.is_text {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let r = outline_button(ui, crate::i18n::tr(&app.ui.language, "Convert Shape"), hw);
            convert_shape_menu(app, &r);
            let r = outline_button(ui, crate::i18n::tr(&app.ui.language, "Arrange"), hw);
            arrange_menu(app, &r);
        });
        ui.add_space(4.0);
        if outline_button(ui, crate::i18n::tr(&app.ui.language, "Fill with Placeholder Text"), fw).clicked() {
            let _ = app.run("type.fillWithPlaceholder", json!({}));
        }
        ui.add_space(4.0);
        if outline_button(ui, crate::i18n::tr(&app.ui.language, "Edit in Story Editor"), fw).clicked() {
            let _ = app.run("app.storyEditor", json!({}));
        }
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let r = outline_button(ui, crate::i18n::tr(&app.ui.language, "Arrange"), hw);
        arrange_menu(app, &r);
        if outline_button(ui, crate::i18n::tr(&app.ui.language, if i.count > 1 { "Group" } else { "Lock" }), hw).clicked() {
            let _ = app.run(if i.count > 1 { "object.group" } else { "object.lock" }, json!({}));
        }
    });
    ui.add_space(4.0);
    if i.kind == "<group>" {
        if outline_button(ui, crate::i18n::tr(&app.ui.language, "Ungroup"), fw).clicked() {
            let _ = app.run("object.ungroup", json!({}));
        }
    } else {
        let r = outline_button(ui, crate::i18n::tr(&app.ui.language, "Convert Shape"), fw);
        convert_shape_menu(app, &r);
    }
}

// ---------------------------------------------------------------- Text

fn text_style_section(app: &mut DesignApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    section(ui, crate::i18n::tr(&app.ui.language, "Text Style"), true);
    let Some(a) = text_attrs(app) else { return };
    let tab = app.ui.text_style_tab;
    let fw = full_width(ui);
    if let Some(k) = widgets::segmented(
        ui,
        &[crate::i18n::tr(&app.ui.language, "Paragraph Styles"), crate::i18n::tr(&app.ui.language, "Character Styles")],
        tab as usize,
        fw,
    ) {
        app.ui.text_style_tab = k as u8;
    }
    ui.add_space(5.0);
    let (names, cur): (Vec<String>, String) = {
        let Some(st) = app.session.active() else { return };
        if tab == 0 {
            (
                st.doc.styles.paragraph.iter().map(|p| p.name.clone()).filter(|n| n != pagenor_doc::NO_PARA_STYLE).collect(),
                a["paragraphStyle"].as_str().unwrap_or("").to_string(),
            )
        } else {
            (st.doc.styles.character.iter().map(|p| p.name.clone()).collect(), a["characterStyle"].as_str().unwrap_or("[None]").to_string())
        }
    };
    let ov = if tab == 0 { a["paraOverrides"].as_u64().unwrap_or(0) + a["charOverrides"].as_u64().unwrap_or(0) } else { 0 };
    let shown = crate::i18n::style_name(&app.ui.language, &cur);
    let label = if ov > 0 { format!("{shown}+") } else { shown.to_string() };
    let resp = widgets::dropdown_h(ui, "", fw, 34.0);
    // "Ag" swatch + style name.
    let ag = Rect::from_min_size(resp.rect.min + vec2(6.0, 6.0), vec2(22.0, 22.0));
    ui.painter().rect_filled(ag, 1.0, egui::Color32::WHITE);
    ui.painter().text(ag.center(), egui::Align2::CENTER_CENTER, "Ag", egui::FontId::new(13.0, egui::FontFamily::Proportional), egui::Color32::BLACK);
    crate::rtl::paint(
        &ui.painter().with_clip_rect(resp.rect.shrink2(vec2(20.0, 0.0))),
        pos2(ag.max.x + 8.0, resp.rect.center().y),
        egui::Align2::LEFT_CENTER,
        &label,
        egui::FontId::proportional(11.5),
        t.text,
    );
    let mut pick = None;
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(fw);
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for n in &names {
                if ui.selectable_label(*n == cur, crate::rtl::widget(ui, crate::i18n::style_name(&app.ui.language, n))).clicked() {
                    pick = Some(n.clone());
                    ui.close();
                }
            }
        });
    });
    if let Some(n) = pick {
        if tab == 0 {
            let _ = app.run("style.paragraph.apply", json!({"name": n, "clearOverrides": false}));
        } else {
            let _ = app.run("style.character.apply", json!({"name": n}));
        }
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if icon_toggle(
            ui,
            "pilcrow-menu",
            false,
            crate::i18n::tr(&app.ui.language, if tab == 0 { "Paragraph Styles panel" } else { "Character Styles panel" }),
        )
        .clicked()
        {
            app.ui.open_panel = Some(if tab == 0 { "paragraphStyles" } else { "characterStyles" }.into());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.add_space(4.0);
            if icon_toggle(ui, "style-new", false, crate::i18n::tr(&app.ui.language, crate::i18n::tr(&app.ui.language, "Create new style"))).clicked()
            {
                let cmd = if tab == 0 { "style.paragraph.create" } else { "style.character.create" };
                let _ = app.run(cmd, json!({}));
            }
            if icon_toggle(ui, "style-clear", false, crate::i18n::tr(&app.ui.language, crate::i18n::tr(&app.ui.language, "Clear overrides")))
                .clicked()
                && tab == 0
                && !cur.is_empty()
            {
                let _ = app.run("style.paragraph.apply", json!({"name": cur, "clearOverrides": true}));
            }
            if icon_toggle(ui, "style-load", false, crate::i18n::tr(&app.ui.language, "Styles panel")).clicked() {
                app.ui.open_panel = Some(if tab == 0 { "paragraphStyles" } else { "characterStyles" }.into());
            }
        });
    });
}

fn text_appearance_section(app: &mut DesignApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let Some(a) = text_attrs(app) else { return };
    let Some(doc) = app.session.active().map(|d| d.doc.clone()) else { return };
    let c = &a["chars"];
    for (k, (key, label)) in [("fill", "Fill"), ("stroke", "Stroke")].into_iter().enumerate() {
        let sw = c[key].as_str().unwrap_or(pagenor_color::swatch::NONE).to_string();
        let b = block(ui, FIELD_H);
        let (col, g) = widgets::swatch_colors(&doc, &sw, 1.0);
        let chip = sub(b, 4.0, 2.0, 17.0, 17.0);
        if k == 0 {
            widgets::paint_chip(ui.painter(), chip, col, g);
        } else {
            widgets::paint_stroke_chip(ui.painter(), chip, col, egui::Color32::from_gray(20));
        }
        ui.painter().rect_stroke(chip, 0.0, Stroke::new(1.0, t.field_border), StrokeKind::Inside);
        // The "T" marks text formatting.
        let tc = if col.is_some_and(|c| c.r() as u32 + c.g() as u32 + c.b() as u32 > 380) { egui::Color32::BLACK } else { egui::Color32::WHITE };
        if k == 0 {
            ui.painter().text(chip.center(), egui::Align2::CENTER_CENTER, "T", crate::theme::semibold(12.0), tc);
        }
        let resp = ui.interact(chip, ui.id().with(("tchip", k)), Sense::click()).on_hover_text(format!("{label}: {sw}"));
        swatch_menu(app, &resp, &doc, &sw, k != 0, false, true);
        if k == 0 {
            crate::rtl::paint(
                ui.painter(),
                b.min + vec2(34.0, FIELD_H / 2.0),
                egui::Align2::LEFT_CENTER,
                crate::i18n::tr(&app.ui.language, label),
                egui::FontId::proportional(11.5),
                t.text,
            );
        } else {
            if place(ui, sub(b, 34.0, 0.0, 56.0, FIELD_H), |ui| link_label(ui, crate::i18n::tr(&app.ui.language, label), 56.0)).clicked() {
                app.ui.open_panel = Some("stroke".into());
            }
            const WEIGHTS: &[f64] = &[0.0, 0.25, 0.5, 0.75, 1.0, 2.0, 3.0, 4.0, 5.0, 10.0];
            if let Some(v) = place(ui, sub(b, 96.0, 0.0, 69.0, FIELD_H), |ui| {
                NumField::number("tsw", c["strokeWeight"].as_f64(), " pt", 3).width(69.0).spinner().presets(WEIGHTS).range(0.0, 800.0).show(ui)
            }) {
                let _ = app.run("type.char", json!({"attrs": {"strokeWeight": v}}));
            }
        }
        ui.add_space(4.0);
    }
}

/// Character section: font family (with search), style, size/leading, kerning/tracking, •••.
fn character_section(app: &mut DesignApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let Some(a) = text_attrs(app) else { return };
    let c = a["chars"].clone();
    let fam = c["fontFamily"].as_str().unwrap_or("").to_string();
    let sty = c["fontStyle"].as_str().unwrap_or("").to_string();
    let fw = full_width(ui);
    // Family dropdown with a search segment on the left.
    let fonts = super::fonts(app);
    let menu = super::font_menu(app);
    let resp = widgets::dropdown(ui, "", fw);
    let r = resp.rect;
    icons::paint(ui.painter(), Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(14.0, 14.0)), "search", t.icon);
    widgets::chevron_down(ui.painter(), r.min + vec2(22.0, 10.5), t.icon);
    ui.painter().text(
        r.min + vec2(30.0, 10.5),
        egui::Align2::LEFT_CENTER,
        if fam.is_empty() { "—".to_string() } else { super::font_label(app, &menu, &fam) },
        egui::FontId::proportional(11.5),
        t.text,
    );
    if let Some(f) = super::font_popup(app, &resp, &menu, &fam) {
        super::apply_font(app, &f);
    }
    ui.add_space(1.0);
    let styles = fonts.styles(&fam);
    let cur = styles.iter().position(|s| *s == sty);
    if let Some(k) = widgets::dropdown_list(ui, if sty.is_empty() { "—" } else { &sty }, fw, &styles, cur) {
        let _ = app.run("type.char", json!({"attrs": {"fontStyle": styles[k]}}));
    }
    ui.add_space(1.0);
    let half = (fw - 10.0) / 2.0;
    let b = block(ui, 2.0 * FIELD_H + 5.0);
    let size = c["size"].as_f64();
    let auto = c["leading"]["kind"].as_str() != Some("points");
    let lv = if auto { size.map(|s| s * a["para"]["autoLeading"].as_f64().unwrap_or(1.2)) } else { c["leading"]["value"].as_f64() };
    icons::paint(ui.painter(), sub(b, 0.0, 1.0, 19.0, 19.0), "font-size", t.icon);
    if let Some(v) = place(ui, sub(b, 24.0, 0.0, half - 24.0, FIELD_H), |ui| {
        NumField::number("csize", size, " pt", 2).width(half - 24.0).spinner().presets(widgets::FONT_SIZE_PRESETS).range(0.1, 1296.0).show(ui)
    }) {
        let _ = app.run("type.char", json!({"attrs": {"size": v}}));
    }
    icons::paint(ui.painter(), sub(b, half + 10.0, 1.0, 19.0, 19.0), "leading", t.icon);
    let lw = half - 24.0;
    let lshow = lv.map(|v| (v * 100.0).round() / 100.0);
    if let Some(v) = place(ui, sub(b, half + 34.0, 0.0, lw, FIELD_H), |ui| {
        let key = if auto { "cleadauto" } else { "clead" };
        // Auto leading is shown in parentheses, like "(14.4 pt)".
        NumField::number(key, lshow, " pt", 2).width(lw).spinner().presets(widgets::FONT_SIZE_PRESETS).range(0.0, 5000.0).parens(auto).show(ui)
    }) {
        let _ = app.run("type.char", json!({"attrs": {"leading": {"kind": "points", "value": v}}}));
    }
    // Kerning / tracking.
    icons::paint(ui.painter(), sub(b, 0.0, 27.0, 19.0, 19.0), "kerning", t.icon);
    let kern = c["kerning"]["kind"].as_str().unwrap_or("metrics").to_string();
    let kern_label = match kern.as_str() {
        "optical" => "Optical".to_string(),
        "none" => "0".to_string(),
        "manual" => format!("{}", c["kerning"]["value"].as_f64().unwrap_or(0.0)),
        _ => "Metrics".to_string(),
    };
    place(ui, sub(b, 24.0, 26.0, half - 24.0, FIELD_H), |ui| {
        let resp = widgets::dropdown(ui, crate::i18n::tr(&app.ui.language, &kern_label), half - 24.0);
        egui::Popup::menu(&resp).show(|ui| {
            for (label, v) in [("Metrics", json!({"kind": "metrics"})), ("Optical", json!({"kind": "optical"})), ("0", json!({"kind": "none"}))] {
                if ui.selectable_label(kern_label == label, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                    let _ = app.run("type.char", json!({"attrs": {"kerning": v}}));
                    ui.close();
                }
            }
        });
    });
    icons::paint(ui.painter(), sub(b, half + 10.0, 27.0, 19.0, 19.0), "tracking", t.icon);
    const TRACK: &[f64] = &[-100.0, -75.0, -50.0, -25.0, -10.0, -5.0, 0.0, 5.0, 10.0, 25.0, 50.0, 75.0, 100.0, 200.0];
    if let Some(v) = place(ui, sub(b, half + 34.0, 26.0, lw, FIELD_H), |ui| {
        NumField::number("ctrack", c["tracking"].as_f64(), "", 0).width(lw).spinner().presets(TRACK).step(5.0).range(-1000.0, 10000.0).show(ui)
    }) {
        let _ = app.run("type.char", json!({"attrs": {"tracking": v}}));
    }
    // Language: hyphenation, spelling and typographer's quotes follow it.
    ui.add_space(1.0);
    let lang = c["language"].as_str().unwrap_or("English: USA").to_string();
    let label = crate::i18n::tr(&app.ui.language, "Language");
    let resp = widgets::dropdown(ui, crate::i18n::tr(&app.ui.language, &lang), fw).on_hover_ui(|ui| {
        crate::rtl::label(ui, label);
    });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, label));
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(fw);
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| language_menu(app, ui, &lang));
    });
    if more_options(ui, &app.ui.language).clicked() {
        app.ui.open_panel = Some("character".into());
    }
}

/// Paragraph section: the 9 alignment buttons and •••.
fn paragraph_section(app: &mut DesignApp, ui: &mut Ui) {
    let Some(a) = text_attrs(app) else { return };
    let cur: Align = serde_json::from_value(a["para"]["align"].clone()).unwrap_or_default();
    let fw = full_width(ui);
    let pitch = fw / 9.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (al, icon) in [
            (Align::Left, "palign-left"),
            (Align::Center, "palign-center"),
            (Align::Right, "palign-right"),
            (Align::LeftJustified, "palign-justify-left"),
            (Align::CenterJustified, "palign-justify-center"),
            (Align::RightJustified, "palign-justify-right"),
            (Align::FullyJustified, "palign-justify-all"),
            (Align::TowardsSpine, "palign-spine-towards"),
            (Align::AwayFromSpine, "palign-spine-away"),
        ] {
            if widgets::icon_toggle_sized(ui, icon, cur == al, al.label(), vec2(pitch.min(23.0), 21.0)).clicked() {
                let _ = app.run("type.para", json!({"attrs": {"align": al}}));
            }
            if pitch > 23.0 {
                ui.add_space(pitch - 23.0);
            }
        }
    });
    if more_options(ui, &app.ui.language).clicked() {
        app.ui.open_panel = Some("paragraph".into());
    }
}

fn bullets_section(app: &mut DesignApp, ui: &mut Ui) {
    let Some(a) = text_attrs(app) else { return };
    let lt = a["para"]["listType"].as_str().unwrap_or("none").to_string();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (icon, kind, tip) in [("bullets", "bullets", "Bulleted List"), ("numbering", "numbers", "Numbered List")] {
            let on = lt == kind;
            if icon_toggle(ui, icon, on, crate::i18n::tr(&app.ui.language, tip)).clicked() {
                let _ = app.run("type.para", json!({"attrs": {"listType": if on { "none" } else { kind }}}));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            if outline_button(ui, crate::i18n::tr(&app.ui.language, "Options"), 66.0).clicked() {
                app.ui.open_panel = Some("paragraph".into());
            }
        });
    });
}

fn quick_actions_text(app: &mut DesignApp, ui: &mut Ui) {
    let fw = full_width(ui);
    let hw = (fw - 10.0) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let r = outline_button(ui, crate::i18n::tr(&app.ui.language, "Change Case"), hw);
        egui::Popup::menu(&r).show(|ui| {
            for (label, v) in [("UPPERCASE", "allCaps"), ("Small Caps", "smallCaps"), ("Normal", "normal")] {
                if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                    let _ = app.run("type.char", json!({"attrs": {"capitalization": v}}));
                    ui.close();
                }
            }
        });
        if outline_button(ui, crate::i18n::tr(&app.ui.language, "Story Editor"), hw).clicked() {
            let _ = app.run("app.storyEditor", json!({}));
        }
    });
    ui.add_space(4.0);
    if outline_button(ui, crate::i18n::tr(&app.ui.language, "Fill with Placeholder Text"), fw).clicked() {
        let _ = app.run("type.fillWithPlaceholder", json!({}));
    }
}

/// Text Frame section: columns, gutter, [Options].
fn text_frame_section(app: &mut DesignApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let u = units(app);
    let Some(st) = app.session.active() else { return };
    let fid = st.selection.items.first().copied().or_else(|| st.selection.text.and_then(|t| t.frame));
    let Some(opts) = fid.and_then(|f| st.doc.item(f)).and_then(|i| i.text_frame()).map(|t| t.options.clone()) else { return };
    let b = block(ui, FIELD_H);
    icons::paint(ui.painter(), sub(b, 0.0, 1.0, 19.0, 19.0), "text-columns", t.icon);
    if let Some(v) = place(ui, sub(b, 22.0, 0.0, 54.0, FIELD_H), |ui| {
        NumField::number("tfcols", Some(opts.columns as f64), "", 0).width(54.0).spinner().range(1.0, 40.0).show(ui)
    }) {
        let _ = app.run("object.textFrameOptions", json!({"columns": v.max(1.0) as u64}));
    }
    icons::paint(ui.painter(), sub(b, 83.0, 1.0, 19.0, 19.0), "text-gutter", t.icon);
    if let Some(v) = place(ui, sub(b, 105.0, 0.0, 54.0, FIELD_H), |ui| {
        NumField::measure("tfgut", Some(opts.gutter), u).width(54.0).spinner().range(0.0, 1440.0).show(ui)
    }) {
        let _ = app.run("object.textFrameOptions", json!({"gutter": v}));
    }
    let ow = (b.max.x - 8.0) - (b.min.x + 164.0);
    let options = place(ui, sub(b, 164.0, 0.5, ow, 20.0), |ui| outline_button(ui, crate::i18n::tr(&app.ui.language, "Options"), ow));
    #[cfg(test)]
    ui.data_mut(|data| data.insert_temp(egui::Id::new("r6_tfo_properties_button"), options.rect));
    if options.clicked() {
        crate::dialogs::open_text_frame_options(app);
    }
}

/// Languages offered for text (InDesign-style names).
pub(crate) const LANGUAGES: &[&str] = &[
    "[No Language]",
    "English: USA",
    "English: UK",
    "English: Canadian",
    "German: 2006 Reform",
    "German: Swiss 2006 Reform",
    "French",
    "French: Canadian",
    "Spanish",
    "Italian",
    "Portuguese",
    "Portuguese: Brazilian",
    "Dutch: 2005 Reform",
    "Danish",
    "Swedish",
    "Norwegian: Bokmål",
    "Finnish",
    "Polish",
    "Czech",
    "Hungarian",
    "Greek",
    "Russian",
    "Ukrainian",
    "Turkish",
    "Japanese",
    "Chinese",
    "Chinese: Simplified",
    "Chinese: Traditional",
    "Korean",
    "Arabic",
    "Hebrew",
    "Hindi",
    "Marathi",
    "Bengali",
    "Assamese",
    "Gujarati",
    "Punjabi",
    "Odia",
    "Tamil",
    "Telugu",
    "Kannada",
    "Malayalam",
];

/// The Language list (Character panel, Properties ▸ Character): picking one sets the language of
/// the selected text.
fn language_menu(app: &mut DesignApp, ui: &mut Ui, cur: &str) {
    for l in LANGUAGES {
        if ui.selectable_label(*l == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, l))).clicked() {
            let _ = app.run("type.char", json!({"attrs": {"language": l}}));
            ui.close();
        }
    }
}

pub fn character_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    let Some(a) = text_attrs(app) else {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Select text or a text frame."));
        return;
    };
    let c = a["chars"].clone();
    let fam = c["fontFamily"].as_str().unwrap_or("").to_string();
    let sty = c["fontStyle"].as_str().unwrap_or("").to_string();
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Character")).strong());
    super::font_family_picker(app, ui, &fam, 220.0);
    super::font_style_picker(app, ui, &fam, &sty, 220.0);
    variable_font_axes(app, ui, &fam, &sty);
    // Language: hyphenation, spelling and typographer's quotes follow it.
    let lang = c["language"].as_str().unwrap_or("English: USA").to_string();
    ui.horizontal(|ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, "Language"));
        egui::ComboBox::from_id_salt("char_language")
            .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, &lang)))
            .width(170.0)
            .show_ui(ui, |ui| language_menu(app, ui, &lang));
    });
    // Digits (World-Ready): shown for right-to-left paragraphs or once set.
    let digits = c["digits"].as_str().unwrap_or("default").to_string();
    if digits != "default" || a["para"]["direction"].as_str() == Some("rightToLeft") {
        ui.horizontal(|ui| {
            caption(ui, crate::i18n::tr(&app.ui.language, "Digits"));
            let opts = [("default", "Default"), ("arabic", "Arabic"), ("hindi", "Hindi"), ("farsi", "Farsi"), ("native", "Native")];
            let cur = opts.iter().find(|o| o.0 == digits).map_or("Default", |o| o.1);
            egui::ComboBox::from_id_salt("char_digits")
                .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, cur)))
                .width(120.0)
                .show_ui(ui, |ui| {
                    for (k, l) in opts {
                        if ui.selectable_label(k == digits, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, l))).clicked() {
                            let _ = app.run("type.char", json!({"attrs": {"digits": k}}));
                        }
                    }
                });
        });
    }
    egui::Grid::new("chargrid").num_columns(4).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, "Size"));
        if let Some(v) =
            NumField::number("pcs", c["size"].as_f64(), " pt", 2).width(72.0).presets(widgets::FONT_SIZE_PRESETS).range(0.1, 1296.0).show(ui)
        {
            let _ = app.run("type.char", json!({"attrs": {"size": v}}));
        }
        caption(ui, crate::i18n::tr(&app.ui.language, "Leading"));
        let auto = c["leading"]["kind"].as_str() != Some("points");
        let lv = if auto { c["size"].as_f64().map(|s| s * a["para"]["autoLeading"].as_f64().unwrap_or(1.2)) } else { c["leading"]["value"].as_f64() };
        if let Some(v) = number(ui, "pcl", lv, if auto { crate::i18n::tr(&app.ui.language, " (auto)") } else { " pt" }, 70.0, 2) {
            let _ = app.run("type.char", json!({"attrs": {"leading": {"kind": "points", "value": v}}}));
        }
        ui.end_row();
        caption(ui, crate::i18n::tr(&app.ui.language, "Tracking"));
        if let Some(v) = number(ui, "pct", c["tracking"].as_f64(), "", 60.0, 0) {
            let _ = app.run("type.char", json!({"attrs": {"tracking": v}}));
        }
        caption(ui, crate::i18n::tr(&app.ui.language, "Baseline"));
        if let Some(v) = number(ui, "pcb", c["baselineShift"].as_f64(), " pt", 70.0, 2) {
            let _ = app.run("type.char", json!({"attrs": {"baselineShift": v}}));
        }
        ui.end_row();
    });
    // Drafts belong to the document, parent-page mode and pane that opened them.
    ui.push_id(("character_scales", app.view_key()), |ui| {
        // Stacked rows keep the whole editor visible in a narrow dock.
        for (key, name) in [("hScale", "Horizontal Scale"), ("vScale", "Vertical Scale")] {
            ui.horizontal(|ui| {
                let label = crate::i18n::tr(&app.ui.language, name);
                caption(ui, label);
                if let Some(percent) = NumField::number(key, c[key].as_f64().map(|v| v * 100.0), "%", 1)
                    .label(label)
                    .width(80.0)
                    .range(1.0, 1000.0)
                    .presets(&[25.0, 50.0, 75.0, 80.0, 90.0, 100.0, 110.0, 120.0, 125.0, 150.0, 200.0])
                    .show(ui)
                {
                    let _ = app.run("type.char", json!({"attrs": {key: percent / 100.0}}));
                }
            });
        }
    });
    ui.horizontal(|ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, "Color"));
        super::swatch_picker(app, ui, "tfill", c["fill"].as_str().map(str::to_string), |app, n| {
            let _ = app.run("type.char", json!({"attrs": {"fill": n}}));
        });
        crate::rtl::label(ui, c["fill"].as_str().unwrap_or(""));
    });
    ui.horizontal(|ui| {
        // Bold and Italic pick the family's own styles (style linking).
        let (weight, italic) = super::fonts(app).traits_of(c["fontFamily"].as_str().unwrap_or_default(), c["fontStyle"].as_str().unwrap_or_default());
        let tip = |app: &DesignApp, name: &str, id: &str| {
            let name = crate::i18n::tr(&app.ui.language, name);
            match crate::menus::shortcut_of(app, id) {
                Some(sc) => format!("{name} ({})", crate::menus::shortcut_text(&sc)),
                None => name.to_string(),
            }
        };
        let (bold_tip, italic_tip) = (tip(app, "Bold", "type.bold"), tip(app, "Italic", "type.italic"));
        if ui
            .selectable_label(weight >= 650.0, egui::RichText::new("B").strong())
            .on_hover_ui(|ui| {
                crate::rtl::label(ui, bold_tip);
            })
            .clicked()
        {
            let _ = app.run("type.bold", json!({}));
        }
        if ui
            .selectable_label(italic, egui::RichText::new("I").italics())
            .on_hover_ui(|ui| {
                crate::rtl::label(ui, italic_tip);
            })
            .clicked()
        {
            let _ = app.run("type.italic", json!({}));
        }
        let caps = c["capitalization"].as_str() == Some("allCaps");
        if ui
            .selectable_label(caps, "TT")
            .on_hover_ui(|ui| {
                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "All Caps"));
            })
            .clicked()
        {
            let _ = app.run("type.char", json!({"attrs": {"capitalization": if caps { "normal" } else { "allCaps" }}}));
        }
        let ul = c["underline"].as_bool().unwrap_or(false);
        if ui
            .selectable_label(ul, "U")
            .on_hover_ui(|ui| {
                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Underline"));
            })
            .clicked()
        {
            let _ = app.run("type.char", json!({"attrs": {"underline": !ul}}));
        }
        let st = c["strikethrough"].as_bool().unwrap_or(false);
        if ui
            .selectable_label(st, "S")
            .on_hover_ui(|ui| {
                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Strikethrough"));
            })
            .clicked()
        {
            let _ = app.run("type.char", json!({"attrs": {"strikethrough": !st}}));
        }
        let sup = c["position"].as_str() == Some("superscript");
        if ui
            .selectable_label(sup, "T¹")
            .on_hover_ui(|ui| {
                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Superscript"));
            })
            .clicked()
        {
            let _ = app.run("type.char", json!({"attrs": {"position": if sup { "normal" } else { "superscript" }}}));
        }
        let features: Vec<String> =
            c["otfFeatures"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        crate::menus::menu_button(ui, "OpenType", |ui| open_type_menu(app, ui, &features));
    });
    // Underline / Strikethrough Options.
    for (key, title) in [("underline", "Underline Options"), ("strikethrough", "Strikethrough Options")] {
        if !c[key].as_bool().unwrap_or(false) {
            continue;
        }
        egui::CollapsingHeader::new(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, title))).id_salt(key).show(ui, |ui| {
            let size = c["size"].as_f64().unwrap_or(12.0);
            let auto_off = if key == "underline" { size * 0.12 } else { size * 0.3 };
            egui::Grid::new((key, "opts")).num_columns(4).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
                caption(ui, crate::i18n::tr(&app.ui.language, "Weight"));
                let w = c[format!("{key}Weight")].as_f64().unwrap_or(size / 14.0);
                if let Some(v) = number(ui, &format!("{key}w"), Some(w), " pt", 60.0, 2) {
                    let _ = app.run("type.char", json!({"attrs": {format!("{key}Weight"): v.max(0.0)}}));
                }
                caption(ui, crate::i18n::tr(&app.ui.language, "Offset"));
                let o = c[format!("{key}Offset")].as_f64().unwrap_or(auto_off);
                if let Some(v) = number(ui, &format!("{key}o"), Some(o), " pt", 60.0, 2) {
                    let _ = app.run("type.char", json!({"attrs": {format!("{key}Offset"): v}}));
                }
                ui.end_row();
            });
            ui.horizontal(|ui| {
                caption(ui, crate::i18n::tr(&app.ui.language, "Color"));
                let cur = c[format!("{key}Color")].as_str().filter(|s| !s.is_empty()).map(str::to_string);
                super::swatch_picker(app, ui, &format!("{key}c"), cur.clone(), |app, n| {
                    let _ = app.run("type.char", json!({"attrs": {format!("{key}Color"): n}}));
                });
                crate::rtl::label(ui, cur.unwrap_or_else(|| crate::i18n::tr(&app.ui.language, "(Text Color)").into()));
            });
        });
    }
}

/// The Character panel's OpenType menu: feature toggles, figure styles and stylistic sets.
pub fn open_type_menu(app: &mut DesignApp, ui: &mut egui::Ui, features: &[String]) {
    use pagenor_doc::otf;
    ui.set_min_width(220.0);
    for (tag, label, _) in otf::TOGGLES {
        let mut on = otf::is_on(features, tag);
        if ui.checkbox(&mut on, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
            let _ = app.run("type.openType", json!({"feature": tag, "on": on}));
            ui.close();
        }
    }
    ui.separator();
    let fig = otf::figures(features);
    for (id, label, ..) in otf::FIGURES {
        if ui.radio(fig == *id, *label).clicked() {
            let _ = app.run("type.openType", json!({"figures": id}));
            ui.close();
        }
    }
    ui.separator();
    crate::menus::menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Stylistic Sets")), |ui| {
        let mask = otf::stylistic_sets(features);
        for n in 1..=20u32 {
            let mut on = mask & (1 << (n - 1)) != 0;
            if ui.checkbox(&mut on, crate::rtl::widget(ui, format!("{} {n}", crate::i18n::tr(&app.ui.language, "Set")))).clicked() {
                let sets: Vec<u32> = (1..=20).filter(|k| if *k == n { on } else { mask & (1 << (k - 1)) != 0 }).collect();
                let _ = app.run("type.openType", json!({"stylisticSets": sets}));
                ui.close();
            }
        }
    });
}

pub fn paragraph_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    let Some(a) = text_attrs(app) else {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Select text or a text frame."));
        return;
    };
    let u = units(app);
    let p = a["para"].clone();
    ui.horizontal(|ui| {
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Paragraph")).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::menus::menu_button(ui, "☰", |ui| {
                for (label, id) in [
                    ("Paragraph Rules…", "app.paragraphRulesDialog"),
                    ("Justification…", "app.justificationDialog"),
                    ("Paragraph Borders and Shading…", "app.paragraphBordersDialog"),
                    ("Span Columns…", "app.spanColumnsDialog"),
                    ("Bullets and Numbering…", "app.bulletsNumberingDialog"),
                ] {
                    if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                        let _ = app.run(id, json!({}));
                        ui.close();
                    }
                }
            });
        });
    });
    let cur: Align = serde_json::from_value(p["align"].clone()).unwrap_or_default();
    ui.horizontal(|ui| {
        for (al, icon) in [
            (Align::Left, "align-left"),
            (Align::Center, "align-center"),
            (Align::Right, "align-right"),
            (Align::LeftJustified, "align-justify"),
            (Align::FullyJustified, "align-justify-all"),
        ] {
            if icons::button(ui, icon, 24.0, cur == al, al.label()).clicked() {
                let _ = app.run("type.para", json!({"attrs": {"align": al}}));
            }
        }
    });
    paragraph_direction_controls(app, ui, &p, true);
    egui::Grid::new("paragrid").num_columns(4).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
        for (row, ((la, ka), (lb, kb))) in [
            (("Left", "leftIndent"), ("Right", "rightIndent")),
            (("First", "firstLineIndent"), ("Last", "lastLineIndent")),
            (("Before", "spaceBefore"), ("After", "spaceAfter")),
        ]
        .into_iter()
        .enumerate()
        {
            caption(ui, crate::i18n::tr(&app.ui.language, la));
            if let Some(v) = measure(ui, &format!("pp{row}a"), p[ka].as_f64(), u, 64.0) {
                let _ = app.run("type.para", json!({"attrs": {ka: v}}));
            }
            caption(ui, crate::i18n::tr(&app.ui.language, lb));
            if let Some(v) = measure(ui, &format!("pp{row}b"), p[kb].as_f64(), u, 64.0) {
                let _ = app.run("type.para", json!({"attrs": {kb: v}}));
            }
            ui.end_row();
        }
        // Drop cap: number of lines and characters.
        for (label, key, max, id) in [
            ("Drop Lines", "dropCapLines", pagenor_compose::MAX_DROP_CAP_LINES, "ppdl"),
            ("Drop Chars", "dropCapChars", pagenor_compose::MAX_DROP_CAP_CHARS, "ppdc"),
        ] {
            caption(ui, crate::i18n::tr(&app.ui.language, label));
            if let Some(v) = NumField::number(id, p[key].as_f64(), "", 0).label(crate::i18n::tr(&app.ui.language, label)).width(64.0).show(ui) {
                set_drop_cap(app, key, (v.max(0.0) as u64).min(max as u64));
            }
        }
        ui.end_row();
    });
    ui.horizontal(|ui| {
        let mut h = p["hyphenate"].as_bool().unwrap_or(true);
        if ui.checkbox(&mut h, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Hyphenate"))).changed() {
            let _ = app.run("type.para", json!({"attrs": {"hyphenate": h}}));
        }
        let mut grid = p["gridAlign"].as_str() == Some("allLines");
        if ui.checkbox(&mut grid, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Align to baseline grid"))).changed() {
            let _ = app.run("type.para", json!({"attrs": {"gridAlign": if grid { "allLines" } else { "none" }}}));
        }
    });
    let mut optical = p["opticalMargin"].as_bool().unwrap_or(false);
    if ui.checkbox(&mut optical, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Optical Margin Alignment"))).changed() {
        let _ = app.run("type.para", json!({"attrs": {"opticalMargin": optical}}));
    }
    ui.horizontal(|ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, "Composer"));
        let single = p["composer"].as_str() == Some("singleLine");
        for (id, label) in [("worldReady", "World-Ready Paragraph"), ("worldReadySingleLine", "World-Ready Single-line")] {
            if ui.selectable_label(p["composer"].as_str() == Some(id), label).clicked() {
                let _ = app.run("type.para", json!({"attrs":{"composer":id}}));
            }
        }

        if ui.selectable_label(!single, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Paragraph"))).clicked() {
            let _ = app.run("type.para", json!({"attrs": {"composer": "paragraph"}}));
        }
        if ui.selectable_label(single, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Single-line"))).clicked() {
            let _ = app.run("type.para", json!({"attrs": {"composer": "singleLine"}}));
        }
    });
    // Paragraph Border and Shading.
    let swatches: Vec<String> =
        app.session.active().map(|d| d.doc.swatches.iter().filter(|w| !w.hidden).map(|w| w.name.clone()).collect()).unwrap_or_default();
    for (on_key, color_key, label) in [("shadingOn", "shadingColor", "Shading"), ("borderOn", "borderColor", "Border")] {
        ui.horizontal(|ui| {
            let mut on = p[on_key].as_bool().unwrap_or(false);
            if ui.checkbox(&mut on, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).changed() {
                let _ = app.run("type.para", json!({ on_key: on }));
            }
            if on {
                let cur = p[color_key].as_str().unwrap_or("[Black]").to_string();
                egui::ComboBox::from_id_salt(("pbs", label)).selected_text(&cur).width(110.0).show_ui(ui, |ui| {
                    for w in &swatches {
                        if ui.selectable_label(*w == cur, w).clicked() {
                            let _ = app.run("type.para", json!({ color_key: w }));
                        }
                    }
                });
                if label == "Shading" {
                    if let Some(v) = number(ui, "pshtint", p["shadingTint"].as_f64().map(|t| t * 100.0), "%", 46.0, 0) {
                        let _ = app.run("type.para", json!({"shadingTint": (v / 100.0).clamp(0.0, 1.0)}));
                    }
                } else if let Some(v) = number(ui, "pbw", p["borderWeights"][0].as_f64(), " pt", 50.0, 2) {
                    let w = [v.max(0.0); 4];
                    let _ = app.run("type.para", json!({ "borderWeights": w }));
                }
            }
        });
    }
    if p["shadingOn"].as_bool().unwrap_or(false) || p["borderOn"].as_bool().unwrap_or(false) {
        ui.horizontal(|ui| {
            caption(ui, crate::i18n::tr(&app.ui.language, "Offsets"));
            let o = p["borderOffsets"][0].as_f64().or(p["shadingOffsets"][0].as_f64());
            if let Some(v) = number(ui, "pbo", o, " pt", 50.0, 2) {
                let o = [v; 4];
                let _ = app.run("type.para", json!({ "borderOffsets": o, "shadingOffsets": o }));
            }
        });
    }
    let ps = a["paragraphStyle"].as_str().unwrap_or("").to_string();
    let ov = a["paraOverrides"].as_u64().unwrap_or(0) + a["charOverrides"].as_u64().unwrap_or(0);
    ui.horizontal(|ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, "Style"));
        super::para_style_picker(app, ui, &ps, ov > 0, 190.0);
    });
}

/// Stroke panel: weight, cap, miter limit, join, alignment, type, arrowheads, gap colour.
pub fn stroke_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    if super::cell_stroke::in_cells(app) {
        super::cell_stroke::panel(app, ui);
        return;
    }
    if super::colors_affect_text(app)
        && let Some(a) = text_attrs(app)
    {
        text_stroke_panel(app, ui, &a["chars"]);
        return;
    }
    let Some(i) = sel_info(app) else {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Select an object."));
        return;
    };
    let Some(st) = app.session.active().and_then(|d| d.selection.items.first().and_then(|id| d.doc.item(*id)).map(|it| it.stroke.clone())) else {
        return;
    };
    let t = Tokens::get(ui.ctx());
    egui::Grid::new("stroke_panel").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, "Weight:"));
        if let Some(v) = number(ui, "sw", Some(i.stroke_weight), " pt", 60.0, 3) {
            let _ = app.run("object.stroke", json!({"weight": v}));
        }
        ui.end_row();
        caption(ui, crate::i18n::tr(&app.ui.language, "Cap:"));
        ui.horizontal(|ui| {
            for (label, v, cur) in [("Butt", "butt", Cap::Butt), ("Round", "round", Cap::Round), ("Projecting", "projecting", Cap::Projecting)] {
                if ui.selectable_label(st.cap == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                    let _ = app.run("object.stroke", json!({"cap": v}));
                }
            }
        });
        ui.end_row();
        caption(ui, crate::i18n::tr(&app.ui.language, "Join:"));
        ui.horizontal(|ui| {
            for (label, v, cur) in [("Miter", "miter", Join::Miter), ("Round", "round", Join::Round), ("Bevel", "bevel", Join::Bevel)] {
                if ui.selectable_label(st.join == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                    let _ = app.run("object.stroke", json!({"join": v}));
                }
            }
        });
        ui.end_row();
        caption(ui, crate::i18n::tr(&app.ui.language, "Miter Limit:"));
        if let Some(v) = number(ui, "smiter", Some(st.miter_limit), " x", 60.0, 0) {
            let _ = app.run("object.stroke", json!({"miterLimit": v}));
        }
        ui.end_row();
        caption(ui, crate::i18n::tr(&app.ui.language, "Align Stroke:"));
        ui.horizontal(|ui| {
            for (label, a, cur) in
                [("Center", "center", StrokeAlign::Center), ("Inside", "inside", StrokeAlign::Inside), ("Outside", "outside", StrokeAlign::Outside)]
            {
                if ui.selectable_label(st.align == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                    let _ = app.run("object.stroke", json!({"align": a}));
                }
            }
        });
        ui.end_row();
        caption(ui, crate::i18n::tr(&app.ui.language, "Type:"));
        let custom: Vec<String> = app.session.active().map(|d| d.doc.stroke_styles.iter().map(|x| x.name.clone()).collect()).unwrap_or_default();
        let shown = match &st.kind {
            StrokeType::Style { name } => name.clone(),
            k => k.label().to_string(),
        };
        egui::ComboBox::from_id_salt("stype")
            .selected_text(crate::rtl::widget(
                ui,
                if matches!(st.kind, StrokeType::Style { .. }) { &shown } else { crate::i18n::tr(&app.ui.language, &shown) },
            ))
            .width(140.0)
            .show_ui(ui, |ui| {
                let built_in = [
                    "solid",
                    "dashed",
                    "dotted",
                    "thickThin",
                    "thinThick",
                    "thinThin",
                    "thickThick",
                    "thinThickThin",
                    "thickThinThick",
                    "wavy",
                    "hashed",
                ];
                for k in built_in {
                    let ty = if k == "dashed" { json!({"kind": k, "pattern": [12.0, 4.0]}) } else { json!({"kind": k}) };
                    let label = serde_json::from_value::<StrokeType>(ty.clone()).map(|k| k.label()).unwrap_or("");
                    if ui.selectable_label(shown == label, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                        let _ = app.run("object.stroke", json!({"type": ty}));
                    }
                }
                if !custom.is_empty() {
                    ui.separator();
                }
                for n in &custom {
                    if ui.selectable_label(shown == *n, n).clicked() {
                        let _ = app.run("object.stroke", json!({"type": {"kind": "style", "name": n}}));
                    }
                }
            });
        ui.end_row();
        for (key, label, cur, flip) in [("start", "Start/End:", st.start, true), ("end", "", st.end, false)] {
            caption(ui, crate::i18n::tr(&app.ui.language, label));
            egui::ComboBox::from_id_salt(key)
                .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, cur.label())))
                .width(140.0)
                .show_ui(ui, |ui| {
                    for a in Arrowhead::ALL {
                        ui.horizontal(|ui| {
                            arrow_preview(ui, a, flip, t.text_strong);
                            if ui.selectable_label(a == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, a.label()))).clicked() {
                                let _ = app.run("object.stroke", json!({key: a}));
                            }
                        });
                    }
                });
            ui.end_row();
        }
        caption(ui, crate::i18n::tr(&app.ui.language, "Gap Color:"));
        super::swatch_picker(app, ui, "sgap", Some(st.gap_swatch.clone()), |app, n| {
            let _ = app.run("object.stroke", json!({"gapSwatch": n}));
        });
        ui.end_row();
        caption(ui, crate::i18n::tr(&app.ui.language, "Color:"));
        super::swatch_picker(app, ui, "spick", Some(i.stroke.clone()), |app, n| {
            let _ = app.run("object.stroke", json!({"swatch": n}));
        });
        ui.end_row();
    });
}

/// Stroke panel while text is selected: the text's supported outline colour and weight.
fn text_stroke_panel(app: &mut DesignApp, ui: &mut egui::Ui, c: &Value) {
    let swatch = c["stroke"].as_str().unwrap_or(pagenor_color::swatch::NONE).to_string();
    egui::Grid::new("text_stroke_panel").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, "Weight:"));
        if let Some(v) = number(ui, "tsw_panel", c["strokeWeight"].as_f64(), " pt", 60.0, 3) {
            let _ = app.run("type.char", json!({"attrs": {"strokeWeight": v}}));
        }
        ui.end_row();
        caption(ui, crate::i18n::tr(&app.ui.language, "Color:"));
        super::swatch_picker(app, ui, "tspick", Some(swatch), |app, n| {
            let _ = super::apply_swatch(app, true, &n, None);
        });
        ui.end_row();
    });
}

/// A short line ending in arrowhead `a` (pointing left for Start, right for End).
fn arrow_preview(ui: &mut egui::Ui, a: Arrowhead, start: bool, color: egui::Color32) {
    use pagenor_geom::kurbo;
    let (r, _) = ui.allocate_exact_size(vec2(56.0, 14.0), Sense::hover());
    let mut line = kurbo::BezPath::new();
    let (y, x0, x1) = (r.center().y as f64, r.left() as f64 + 6.0, r.right() as f64 - 6.0);
    if start {
        line.move_to((x1, y));
        line.line_to((x0, y));
    } else {
        line.move_to((x0, y));
        line.line_to((x1, y));
    }
    let st = pagenor_doc::Stroke { weight: 1.5, end: a, ..Default::default() };
    let (line, heads) = pagenor_doc::arrow::apply(&line, &st, false).unwrap_or((line, vec![]));
    let pts = |p: &kurbo::BezPath| {
        let mut v = Vec::new();
        kurbo::flatten(p.iter(), 0.1, |el| match el {
            kurbo::PathEl::MoveTo(p) | kurbo::PathEl::LineTo(p) => v.push(pos2(p.x as f32, p.y as f32)),
            _ => {}
        });
        v
    };
    let painter = ui.painter();
    painter.add(egui::Shape::line(pts(&line), Stroke::new(1.5, color)));
    for h in heads {
        let p = pts(&h.path);
        match h.outline {
            Some(w) if matches!(h.path.elements().last(), Some(kurbo::PathEl::ClosePath)) => {
                painter.add(egui::Shape::closed_line(p, Stroke::new(w as f32, color)));
            }
            Some(w) => {
                painter.add(egui::Shape::line(p, Stroke::new(w as f32, color)));
            }
            None => {
                painter.add(egui::Shape::convex_polygon(p, color, Stroke::NONE));
            }
        }
    }
}

pub fn wrap_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    let info = sel_info(app);
    ui.horizontal(|ui| {
        for (icon, mode, tip) in [
            ("wrap-none", "none", "No Text Wrap"),
            ("wrap-bbox", "boundingBox", "Wrap Around Bounding Box"),
            ("wrap-contour", "contour", "Wrap Around Object Shape"),
            ("wrap-jump", "jumpObject", "Jump Object"),
            ("wrap-next", "jumpToNextColumn", "Jump to Next Column"),
        ] {
            let on = info.as_ref().is_some_and(|i| i.wrap == mode);
            if icons::button(ui, icon, 26.0, on, crate::i18n::tr(&app.ui.language, tip)).clicked() {
                let _ = app.run("object.textWrap", json!({"mode": mode}));
            }
        }
    });
    let u = units(app);
    ui.horizontal(|ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, "Offset"));
        if let Some(v) = measure(ui, "wo", Some(0.0), u, 60.0) {
            let _ = app.run("object.textWrap", json!({"mode": info.as_ref().map(|i| i.wrap).unwrap_or("boundingBox"), "offset": v}));
        }
    });
    let Some(i) = info.as_ref().filter(|i| i.wrap == "boundingBox" || i.wrap == "contour") else { return };
    let sides = [
        ("bothSides", "Both Right & Left Sides"),
        ("rightSide", "Right Side"),
        ("leftSide", "Left Side"),
        ("towardsSpine", "Side Towards Spine"),
        ("awayFromSpine", "Side Away from Spine"),
        ("largestArea", "Largest Area"),
    ];
    wrap_combo(app, ui, "wrap_side", "Wrap To", &sides, &[], &i.wrap_side, "side");
    if i.wrap == "contour" && i.is_graphic {
        // Detected edges, alpha channels and image paths aren't offered: composition doesn't read
        // the image. An imported one shows by name and wraps around the frame.
        let types = [("boundingBox", "Bounding Box"), ("graphicFrame", "Graphic Frame"), ("sameAsClipping", "Same as Clipping")];
        let shown_only = [("detectEdges", "Detect Edges"), ("alphaChannel", "Alpha Channel"), ("photoshopPath", "Photoshop Path")];
        wrap_combo(app, ui, "wrap_contour", "Contour Type", &types, &shown_only, &i.wrap_contour, "contour");
    }
}

/// A Text Wrap panel choice: `opts` are offered, `shown_only` only name the current value.
#[allow(clippy::too_many_arguments)]
fn wrap_combo(
    app: &mut DesignApp,
    ui: &mut egui::Ui,
    salt: &str,
    caption_text: &str,
    opts: &[(&str, &str)],
    shown_only: &[(&str, &str)],
    cur: &str,
    key: &str,
) {
    ui.horizontal(|ui| {
        caption(ui, crate::i18n::tr(&app.ui.language, caption_text));
        let shown = opts.iter().chain(shown_only).find(|o| o.0 == cur).map_or(cur, |o| o.1).to_string();
        egui::ComboBox::from_id_salt(salt).selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, &shown))).width(170.0).show_ui(
            ui,
            |ui| {
                for (k, l) in opts {
                    if ui.selectable_label(*k == cur, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, l))).clicked() {
                        let _ = app.run("object.textWrap", json!({ key: k }));
                    }
                }
            },
        );
    });
}

/// Boolean path operations, shared by the Properties controls.
const PATHFINDER: [(&str, &str, &str); 5] = [
    ("pf-add", "add", "Add"),
    ("pf-subtract", "subtract", "Subtract"),
    ("pf-intersect", "intersect", "Intersect"),
    ("pf-exclude", "exclude", "Exclude Overlap"),
    ("pf-minus-back", "minusBack", "Minus Back"),
];

/// Properties › Pathfinder (several objects selected): combine them into one shape.
fn pathfinder_row(app: &mut DesignApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (icon, op, tip) in PATHFINDER {
            if icon_toggle(ui, icon, false, crate::i18n::tr(&app.ui.language, tip)).clicked() {
                let _ = app.run("object.pathfinder", json!({"op": op}));
            }
        }
    });
}

/// Pathfinder panel: combine the selected shapes; make or release compound paths.
pub fn pathfinder_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Pathfinder")).strong());
    ui.horizontal_wrapped(|ui| {
        for (label, op) in
            [("Add", "add"), ("Subtract", "subtract"), ("Intersect", "intersect"), ("Exclude Overlap", "exclude"), ("Minus Back", "minusBack")]
        {
            if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() {
                let _ = app.run("object.pathfinder", json!({"op": op}));
            }
        }
    });
    ui.add_space(4.0);
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Paths")).strong());
    ui.horizontal(|ui| {
        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Make Compound"))).clicked() {
            let _ = app.run("object.makeCompoundPath", json!({}));
        }
        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Release"))).clicked() {
            let _ = app.run("object.releaseCompoundPath", json!({}));
        }
    });
}

pub fn align_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        for (edge, icon, tip) in [
            ("left", "object-align-left", "Align left edges"),
            ("hcenter", "object-align-hcenter", "Align horizontal centers"),
            ("right", "object-align-right", "Align right edges"),
            ("top", "object-align-top", "Align top edges"),
            ("vcenter", "object-align-vcenter", "Align vertical centers"),
            ("bottom", "object-align-bottom", "Align bottom edges"),
        ] {
            if widgets::icon_toggle(ui, icon, false, crate::i18n::tr(&app.ui.language, tip)).clicked() {
                let _ = app.run("object.align", json!({"edge": edge}));
            }
        }
    });
    ui.horizontal(|ui| {
        if widgets::icon_toggle(ui, "object-distribute-h", false, crate::i18n::tr(&app.ui.language, "Distribute ↔")).clicked() {
            let _ = app.run("object.distribute", json!({"axis": "horizontal"}));
        }
        if widgets::icon_toggle(ui, "object-distribute-v", false, crate::i18n::tr(&app.ui.language, "Distribute ↕")).clicked() {
            let _ = app.run("object.distribute", json!({"axis": "vertical"}));
        }
    });
}

/// Links: status (missing / modified / embedded), page and effective resolution of every placed
/// graphic; Relink, Go To Link, Update Link, Embed Link for the chosen row.
pub fn links_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    // Linked stories (Place and Link).
    let stories = app.session.execute("story.links", &json!({})).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    if !stories.is_empty() {
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Linked Stories")).strong());
        for l in &stories {
            let out = l["outOfDate"].as_bool().unwrap_or(false);
            ui.horizontal(|ui| {
                crate::rtl::label(ui, format!("Story {} ← story {}", l["story"], l["parent"]));
                if out {
                    crate::rtl::label(
                        ui,
                        crate::rtl::widget(
                            ui,
                            egui::RichText::new(crate::i18n::tr(&app.ui.language, "⚠ out of date")).color(egui::Color32::from_rgb(230, 160, 40)),
                        ),
                    );
                    if ui.small_button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Update"))).clicked() {
                        let _ = app.run("story.updateLink", json!({"story": l["story"]}));
                    }
                }
            });
        }
        ui.separator();
    }
    let Some(st) = app.session.active() else { return };
    let t = Tokens::get(ui.ctx());
    // Network paths may take an operating-system timeout. Native builds check them on one bounded
    // worker and keep drawing the last completed result; web builds have no filesystem access.
    #[cfg(not(target_arch = "wasm32"))]
    let refresh = app.links_worker.rows(
        ui.ctx(),
        crate::links_worker::Snapshot {
            key: crate::links_worker::Key::new(st.uid, &st.doc, st.path.as_deref()),
            doc: std::sync::Arc::clone(&st.doc),
            cache: std::sync::Arc::clone(&app.session.cache),
            document: st.path.as_ref().map(std::path::PathBuf::from),
        },
    );
    let rev = (st.uid, st.revision);
    let sel_key = egui::Id::new(("links_panel_sel", st.uid));
    let item_sel_key = egui::Id::new(("links_panel_item_sel", st.uid));
    #[cfg(not(target_arch = "wasm32"))]
    let rows = if !refresh.current {
        // Update edited/embedded metadata immediately, while the worker checks external files.
        // This bounded preview is memoized by allocation identity and never reads linked files.
        let key = egui::Id::new(("links_current_metadata", st.uid));
        type Preview = (std::sync::Weak<pagenor_doc::Document>, std::sync::Arc<Vec<Value>>);
        let cached: Option<Preview> = ui.data(|data| data.get_temp(key));
        match cached {
            Some((owner, rows)) if std::sync::Weak::ptr_eq(&owner, &std::sync::Arc::downgrade(&st.doc)) => rows,
            _ => {
                // Placement ownership, page and PPI must come from the current document too.
                // The existing preview API reads stored metadata only, never linked files.
                let rows = std::sync::Arc::new(pagenor_engine::cmd::preview_document_links(
                    &st.doc,
                    &app.session.cache,
                    st.path.as_deref().map(std::path::Path::new),
                ));
                ui.data_mut(|data| data.insert_temp(key, (std::sync::Arc::downgrade(&st.doc), rows.clone())));
                rows
            }
        }
    } else {
        refresh.values.clone()
    };
    #[cfg(target_arch = "wasm32")]
    let rows = app.session.execute("links.list", &json!({})).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Keep the rows stationary while a background check starts or finishes.
        let status = if refresh.checking {
            "Checking links…"
        } else if refresh.unavailable {
            "Link status is unavailable."
        } else {
            " "
        };
        ui.add_sized([ui.available_width(), 16.0], egui::Label::new(egui::RichText::new(status).color(t.text_dim).size(11.0)));
    }
    if rows.is_empty() {
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "No placed graphics.")).color(t.text_dim));
        return;
    }
    let missing = rows.iter().filter(|r| r["status"] == "missing").count();
    let modified = rows.iter().filter(|r| r["status"] == "modified").count();
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("{} files · {modified} modified · {missing} missing", rows.len())).size(11.0).color(t.text_dim));
        if ui.small_button("Update All Links").clicked() {
            let _ = app.run("links.update", json!({}));
        }
    });
    let search_key = egui::Id::new(("links_search", rev.0));
    let mut search: String = ui.data(|d| d.get_temp(search_key)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut search).hint_text("Search links").desired_width(ui.available_width()));
    ui.data_mut(|d| d.insert_temp(search_key, search.clone()));
    let query = search.to_lowercase();
    let filtered: Vec<_> = rows
        .iter()
        .filter(|r| {
            query.is_empty()
                || r["name"].as_str().unwrap_or("").to_lowercase().contains(&query)
                || r["path"].as_str().unwrap_or("").to_lowercase().contains(&query)
        })
        .collect();
    if filtered.is_empty() {
        ui.label("No links match.");
    }
    let mut chosen: Option<u64> = ui.data(|d| d.get_temp(sel_key));
    let mut chosen_item: Option<u64> = ui.data(|d| d.get_temp(item_sel_key));

    // If a placement was relinked, it moved under another asset row. Follow its use id so the
    // Links panel keeps the same placement selected after the document revision changes.
    if let Some(item) = chosen_item {
        match rows.iter().find_map(|r| {
            let uses = r["uses"].as_array()?;
            if uses.iter().any(|u| u["id"].as_u64() == Some(item)) { Some((r["asset"].as_u64()?, uses.len())) } else { None }
        }) {
            Some((asset, uses)) => {
                chosen = Some(asset);
                // With one placement, source-level Relink/Go To and placement-level targeting
                // are equivalent; do not keep an invisible placement target after a split.
                if uses <= 1 {
                    chosen_item = None;
                }
            }
            None => chosen_item = None,
        }
    }
    let name_width = (ui.available_width() - 200.0).clamp(60.0, 160.0);
    egui::Grid::new("links_grid").num_columns(4).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Name")).color(t.text_dim).size(11.0));
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Status")).color(t.text_dim).size(11.0));
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Page · PPI")).color(t.text_dim).size(11.0));
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Color Mode")).color(t.text_dim).size(11.0));
        ui.end_row();
        for r in filtered {
            let aid = r["asset"].as_u64().unwrap_or(0);
            let name = r["name"].as_str().unwrap_or("");
            let response = ui
                .vertical(|ui| {
                    ui.set_width(name_width);
                    let name = ui.add(egui::Button::selectable(chosen == Some(aid) && chosen_item.is_none(), name).truncate()).on_hover_text(name);
                    match r["path"].as_str().filter(|path| !path.is_empty()) {
                        Some(path) => name.union(
                            ui.add(
                                egui::Label::new(egui::RichText::new(path).color(t.text_dim).size(11.0))
                                    .truncate()
                                    .sense(Sense::click())
                                    .show_tooltip_when_elided(false),
                            )
                            .on_hover_text(path),
                        ),
                        None => name,
                    }
                })
                .inner;
            if response.clicked() {
                chosen = Some(aid);
                chosen_item = None;
            }
            let (txt, col) = match r["status"].as_str().unwrap_or("") {
                "missing" => ("\u{26A0} Missing", egui::Color32::from_rgb(0xe5, 0x4b, 0x4b)),
                "modified" => ("\u{25B2} Modified", egui::Color32::from_rgb(0xe8, 0xb3, 0x2c)),
                "embedded" => ("Embedded", t.text_dim),
                "checking" => ("Checking…", t.text_dim),
                _ => ("OK", t.text_dim),
            };
            crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, txt)).color(col).size(11.0));
            let uses = r["uses"].as_array().cloned().unwrap_or_default();
            let info = match uses.first() {
                Some(u) => {
                    let page = u["page"].as_str().unwrap_or("PB");
                    let ppi = u["ppi"].as_f64().map(|p| format!(" · {p:.0} ppi")).unwrap_or_default();
                    let more = if uses.len() > 1 { format!(" (+{})", uses.len() - 1) } else { String::new() };
                    format!("{page}{ppi}{more}")
                }
                None => crate::i18n::tr(&app.ui.language, "unused").into(),
            };
            // Low effective resolution for print is flagged like the Preflight check.
            let low = uses.first().and_then(|u| u["ppi"].as_f64()).is_some_and(|p| p < 150.0);
            crate::rtl::label(
                ui,
                egui::RichText::new(info).size(11.0).color(if low { egui::Color32::from_rgb(0xe8, 0xb3, 0x2c) } else { t.text_dim }),
            );
            crate::rtl::label(ui, egui::RichText::new(r["colorMode"].as_str().unwrap_or("Unknown")).size(11.0).color(t.text_dim));
            ui.end_row();
            if uses.len() > 1 {
                for (index, u) in uses.iter().enumerate() {
                    let Some(item) = u["id"].as_u64() else { continue };
                    let selectable =
                        app.session.active().is_some_and(|st| st.doc.item(pagenor_doc::ItemId(item)).and_then(|it| it.graphic()).is_some());
                    let response = ui.add_enabled(
                        selectable,
                        egui::Button::selectable(chosen == Some(aid) && chosen_item == Some(item), format!("Placement {}: {name}", index + 1))
                            .truncate(),
                    );
                    if response
                        .on_hover_text(if selectable {
                            "Relink and Go To affect only this placement."
                        } else {
                            "Anchored/inline placement: use the source row."
                        })
                        .clicked()
                    {
                        chosen = Some(aid);
                        chosen_item = Some(item);
                    }
                    ui.label("");
                    let page = u["page"].as_str().unwrap_or("PB");
                    let ppi = u["ppi"].as_f64().map(|v| format!(" · {v:.0} ppi")).unwrap_or_default();
                    ui.label(format!("{page}{ppi}"));
                    ui.label(r["colorMode"].as_str().unwrap_or("Unknown"));
                    ui.end_row();
                }
            }
        }
    });
    match chosen_item {
        Some(item) => {
            ui.data_mut(|d| d.insert_temp(item_sel_key, item));
        }
        None => {
            ui.data_mut(|d| d.remove::<u64>(item_sel_key));
        }
    }
    if let Some(c) = chosen {
        ui.data_mut(|d| d.insert_temp(sel_key, c));
        // Read profile metadata only for the selected asset, once per document revision.
        let key = egui::Id::new("links_color_info");
        let identity = (rev, c);
        let cached: Option<(((u64, u64), u64), Value)> = ui.data(|d| d.get_temp(key));
        let info = match cached {
            Some((id, value)) if id == identity => Some(value),
            _ => app.session.execute("links.details", &json!({"asset":c})).ok().inspect(|value| {
                ui.data_mut(|d| d.insert_temp(key, (identity, value.clone())));
            }),
        };
        if let Some(info) = info {
            ui.add_space(6.0);
            egui::CollapsingHeader::new("File Information").default_open(true).show(ui, |ui| {
                ui.label(format!("Type: {}", info["type"].as_str().unwrap_or("Unknown")));
                if let Some(bytes) = info["bytes"].as_u64() {
                    ui.label(format!("Stored size: {:.1} KiB", bytes as f64 / 1024.0));
                }
                if let Some(px) = info["pixels"].as_array().filter(|p| p.len() == 2) {
                    ui.label(format!("Pixels: {} × {}", px.first().unwrap_or(&Value::Null), px.get(1).unwrap_or(&Value::Null)));
                }
                if let Some(crop) = info["pdfCrop"].as_str() {
                    ui.label(format!("PDF crop: {crop}"));
                }
            });

            crate::rtl::label(
                ui,
                format!("{}: {}", crate::i18n::tr(&app.ui.language, "Color Mode"), info["colorMode"].as_str().unwrap_or("Unknown")),
            );
            crate::rtl::label(
                ui,
                format!("{}: {}", crate::i18n::tr(&app.ui.language, "ICC Profile"), info["iccProfile"].as_str().unwrap_or("Unknown")),
            );
            crate::rtl::label(
                ui,
                egui::RichText::new(crate::i18n::tr(&app.ui.language, "Stored image metadata; imported previews may differ from the original."))
                    .size(11.0)
                    .color(t.text_dim),
            );
        }
    }
    ui.add_space(6.0);
    if let Some(path) = rows.iter().find(|r| r["asset"].as_u64() == chosen).and_then(|r| r["path"].as_str()).filter(|path| !path.is_empty()) {
        ui.add(egui::Label::new(egui::RichText::new(path).color(t.text_dim).size(11.0)).wrap());
        ui.add_space(6.0);
    }
    if let Some(aid) = chosen
        && let Some(r) = rows.iter().find(|r| r["asset"].as_u64() == Some(aid))
    {
        let name = r["name"].as_str().unwrap_or("");
        if let Some(item) = chosen_item {
            let index = r["uses"].as_array().and_then(|uses| uses.iter().position(|u| u["id"].as_u64() == Some(item))).map_or(1, |i| i + 1);
            ui.label(egui::RichText::new(format!("Placement {index} of {name}")).strong());
            ui.label(
                egui::RichText::new("Relink and Go To affect this placement. Update All and Embed All affect the shared source.")
                    .size(10.0)
                    .color(t.text_dim),
            );
        } else if r["uses"].as_array().is_some_and(|uses| uses.len() > 1) {
            ui.label(egui::RichText::new(format!("All placements of {name}")).strong());
        }
    }
    ui.horizontal_wrapped(|ui| {
        let Some(aid) = chosen else {
            crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Choose a link.")).color(t.text_dim).size(11.0));
            return;
        };
        let placement_target = chosen_item.map_or_else(|| json!({"asset":aid}), |item| json!({"item":item}));
        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Relink…"))).clicked() {
            let target = placement_target.clone();
            let _ = app.ask_open("relink", crate::file_dialogs::Bound::Document, move |app, path| {
                let mut p = target;
                p["path"] = json!(path);
                app.run("links.relink", p)
            });
        }

        if ui.small_button("Copy Path").clicked() {
            let _ = app.run("links.copyPath", json!({"asset":aid}));
        }
        if ui.add_enabled(app.services.reveal.is_some(), egui::Button::new("Show in Folder")).clicked() {
            let _ = app.run("links.reveal", json!({"asset":aid}));
        }
        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Go To"))).clicked() {
            let _ = app.run("links.goTo", placement_target.clone());
        }
        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, if chosen_item.is_some() { "Update All" } else { "Update" }))).clicked()
        {
            let _ = app.run("links.update", json!({"asset": aid}));
        }
        if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, if chosen_item.is_some() { "Embed All" } else { "Embed" }))).clicked() {
            let _ = app.run("links.embed", json!({"asset": aid}));
        }
    });
    ui.horizontal(|ui| {
        // Choose any file in the folder: missing links are looked up there by name.
        if ui
            .button(crate::i18n::tr(&app.ui.language, "Relink to Folder…"))
            .on_hover_ui(|ui| {
                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Pick a file in the folder holding the moved graphics"));
            })
            .clicked()
        {
            let _ = app.ask_open("relink", crate::file_dialogs::Bound::Document, |app, path| {
                let dir = std::path::Path::new(&path).parent().ok_or("No parent folder")?;
                let result = app.run("links.relinkFolder", json!({"dir":dir.to_string_lossy()}))?;
                app.status(format!("Relinked {}", result["relinked"]));
                Ok(result)
            });
        }
    });
}

pub fn info_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    if let Some(d) = super::guide_distance(app) {
        crate::rtl::label(ui, format!("{}: {}", if d.control_index() == 2 { "W" } else { "H" }, pagenor_geom::format_measure(d.value, d.unit)));
        return;
    }
    let u = units(app);
    let t = Tokens::get(ui.ctx());
    match sel_info(app) {
        Some(i) => {
            let f = |v: f64| pagenor_geom::format_measure(v, u);
            crate::rtl::label(ui, format!("X: {}   Y: {}", f(i.page_rect.x0), f(i.page_rect.y0)));
            crate::rtl::label(ui, format!("W: {}   H: {}", f(i.page_rect.width()), f(i.page_rect.height())));
            crate::rtl::label(
                ui,
                format!("{}: {}   {}: {}", crate::i18n::tr(&app.ui.language, "Fill"), i.fill, crate::i18n::tr(&app.ui.language, "Stroke"), i.stroke),
            );
        }
        None => {
            if let Some(st) = app.session.active() {
                crate::rtl::label(
                    ui,
                    format!(
                        "{} {} · {} {} · {} {}",
                        st.doc.page_count(),
                        crate::i18n::tr(&app.ui.language, "pages"),
                        st.doc.stories.len(),
                        crate::i18n::tr(&app.ui.language, "stories"),
                        st.doc.all_items().len(),
                        crate::i18n::tr(&app.ui.language, "items")
                    ),
                );
            }
        }
    }
    crate::rtl::label(
        ui,
        egui::RichText::new(format!("{} {:.1} ms", crate::i18n::tr(&app.ui.language, "Render"), app.perf.render_ms)).color(t.text_dim),
    );
}

pub fn effects_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    let Some(st) = app.session.active() else { return };
    let Some(it) = st.selection.items.first().and_then(|i| st.doc.item(*i)).cloned() else {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Select an object."));
        return;
    };
    use pagenor_color::BlendMode as B;
    const MODES: [B; 16] = [
        B::Normal,
        B::Multiply,
        B::Screen,
        B::Overlay,
        B::SoftLight,
        B::HardLight,
        B::ColorDodge,
        B::ColorBurn,
        B::Darken,
        B::Lighten,
        B::Difference,
        B::Exclusion,
        B::Hue,
        B::Saturation,
        B::Color,
        B::Luminosity,
    ];
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("blend")
            .selected_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, it.blend.label())))
            .width(130.0)
            .show_ui(ui, |ui| {
                for m in MODES {
                    if ui.selectable_label(m == it.blend, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, m.label()))).clicked() {
                        let _ = app.run("object.opacity", json!({"opacity": it.opacity, "blend": m}));
                    }
                }
            });
        caption(ui, crate::i18n::tr(&app.ui.language, "Opacity"));
        if let Some(v) = number(ui, "eop", Some(it.opacity as f64 * 100.0), "%", 46.0, 0) {
            let _ = app.run("object.opacity", json!({"opacity": (v / 100.0).clamp(0.0, 1.0)}));
        }
    });
    // The levels, as in InDesign's Effects panel: Object (or Group) with its blend mode and
    // opacity ("Group: Color Dodge 100%") and an fx badge when it has effects, which opens the
    // Effects dialog; Stroke, Fill and Text are listed greyed (their own transparency isn't kept).
    let group = it.is_group();
    let first_effect = crate::effects_dialog::first_page(&it.effects);
    ui.horizontal(|ui| {
        let level = crate::i18n::tr(&app.ui.language, if group { "Group:" } else { "Object:" });
        crate::rtl::label(ui, egui::RichText::new(level).font(crate::theme::semibold(12.0)));
        crate::rtl::label(ui, format!("{} {}%", crate::i18n::tr(&app.ui.language, it.blend.label()), (it.opacity * 100.0).round()));
        if let Some(page) = first_effect {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let badge = ui
                    .add(egui::Button::new(egui::RichText::new("fx").italics().strong()).frame(false))
                    .on_hover_text(crate::i18n::tr(&app.ui.language, "Effects…"));
                if badge.clicked() {
                    crate::effects_dialog::open(app, page);
                }
            });
        }
    });
    ui.add_enabled_ui(false, |ui| {
        for (level, shown) in [("Stroke:", true), ("Fill:", true), ("Text:", it.is_text_frame())] {
            ui.horizontal(|ui| {
                crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, level));
                if shown {
                    crate::rtl::label(ui, format!("{} 100%", crate::i18n::tr(&app.ui.language, pagenor_color::BlendMode::Normal.label())));
                }
            });
        }
    });
    divider(ui);
    // Groups only, as in InDesign (greyed for other objects).
    ui.horizontal(|ui| {
        let mut iso = it.isolate;
        let label = crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Isolate Blending"));
        if ui.add_enabled(group, egui::Checkbox::new(&mut iso, label)).changed() {
            let _ = app.run("object.transparencyGroup", json!({"isolate": iso}));
        }
        let mut ko = it.knockout;
        let label = crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Knockout Group"));
        if ui.add_enabled(group, egui::Checkbox::new(&mut ko, label)).changed() {
            let _ = app.run("object.transparencyGroup", json!({"knockout": ko}));
        }
    });
    divider(ui);
    // The buttons at the bottom of InDesign's Effects panel: clear all effects and make the object
    // opaque, add an effect (each opens the Effects dialog on its page), remove the effects.
    let mut fx = None;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if icons::button(ui, "trash", 20.0, false, crate::i18n::tr(&app.ui.language, "Remove effects from the selected target")).clicked() {
            let _ = app.run("object.clearEffects", json!({}));
        }
        fx = Some(icons::button(ui, "fx", 20.0, false, crate::i18n::tr(&app.ui.language, "Add an object effect to the selected target")));
        if icons::button(ui, "none", 20.0, false, crate::i18n::tr(&app.ui.language, "Clear all effects and make object opaque")).clicked() {
            let _ = app.run("object.clearEffects", json!({"opaque": true}));
        }
    });
    if let Some(fx) = fx {
        egui::Popup::menu(&fx).show(|ui| {
            for (page, label) in crate::effects_dialog::PAGES {
                let text = format!("{}…", crate::i18n::tr(&app.ui.language, label));
                if ui.button(crate::rtl::widget(ui, text)).clicked() {
                    crate::effects_dialog::open(app, page);
                    ui.close();
                }
            }
        });
    }
}

pub fn preflight_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    let mut on = app.ui.live_preflight;
    if ui.checkbox(&mut on, "Enable live preflight for all documents").changed() {
        let _ = app.run("preflight.live", json!({"on":on}));
    }
    if !on {
        app.preflight.stop();
        ui.label("Preflight off");
        return;
    }
    let t = Tokens::get(ui.ctx());
    let report = app.preflight.get(&app.session, ui.ctx(), app.ui.live_preflight);
    if report.checking || report.unavailable {
        ui.label(if report.checking { "Checking document…" } else { "Live document checking is unavailable." });
        return;
    }
    let issues = report.issues;
    let errors = issues.iter().filter(|i| i.severity == "error").count();
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(
            r.center(),
            4.5,
            if errors == 0 { egui::Color32::from_rgb(60, 200, 90) } else { egui::Color32::from_rgb(235, 50, 50) },
        );
        crate::rtl::label(
            ui,
            if issues.is_empty() {
                crate::i18n::tr(&app.ui.language, "No errors").to_string()
            } else {
                format!(
                    "{errors} {}, {} {}",
                    crate::i18n::tr(&app.ui.language, "errors"),
                    issues.len() - errors,
                    crate::i18n::tr(&app.ui.language, "warnings")
                )
            },
        );
    });
    divider(ui);
    for i in issues.iter() {
        let page = i.page.filter(|_| app.session.active().is_some()).map(|p| app.session.page_label(p));
        let text = format!("{}  {}", if i.severity == "error" { "⛔" } else { "⚠" }, i.message);
        let resp = ui.add(egui::Button::new(egui::RichText::new(text).size(11.0)).frame(false));
        if let Some(pg) = &page {
            crate::rtl::label(ui, egui::RichText::new(format!("   page {pg}")).size(10.0).color(t.text_dim));
        }
        if resp.clicked() {
            if let Some(id) = i.item {
                let _ = app.run("selection.set", json!({"ids": [id]}));
            }
            if let Some(p) = i.page {
                crate::canvas::go_to_page(app, p);
            }
        }
    }
}

/// Window › Output › Attributes: overprint fill, stroke and gap; nonprinting.
pub fn attributes_panel(app: &mut DesignApp, ui: &mut egui::Ui) {
    let Some(it) = app.session.active().and_then(|d| d.selection.items.first().and_then(|id| d.doc.item(*id)).cloned()) else {
        crate::rtl::label(ui, crate::i18n::tr(&app.ui.language, "Select an object."));
        return;
    };
    let rows = [
        ("overprintFill", "Overprint Fill", it.fill.overprint),
        ("overprintStroke", "Overprint Stroke", it.stroke.overprint),
        ("nonprinting", "Nonprinting", it.nonprinting),
        ("overprintGap", "Overprint Gap", it.stroke.gap_overprint),
    ];
    egui::Grid::new("attributes_panel").num_columns(2).spacing(vec2(16.0, 6.0)).show(ui, |ui| {
        for (i, (key, label, on)) in rows.into_iter().enumerate() {
            let mut v = on;
            if ui.checkbox(&mut v, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).changed() {
                let _ = app.run("object.attributes", json!({ key: v }));
            }
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });
}

/// Variable Font sliders: one per axis; the style becomes `Named {tag:value,…}`.
fn variable_font_axes(app: &mut DesignApp, ui: &mut egui::Ui, family: &str, style: &str) {
    if family.is_empty() {
        return;
    }
    let db = super::fonts(app);
    let axes = db.axes(family, style);
    if axes.is_empty() {
        return;
    }
    let base = pagenor_fonts::base_style(style).to_string();
    let face = db.face(family, style);
    let cur = |tag: &str, default: f32| face.coords.iter().find(|(t, _)| t == tag.as_bytes()).map_or(default, |c| c.1);
    let mut values: Vec<(String, f32)> = axes.iter().map(|a| (a.0.clone(), cur(&a.0, a.3))).collect();
    let mut changed = false;
    crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(&app.ui.language, "Variable Font")).size(11.0));
    egui::Grid::new("vf_axes").num_columns(2).spacing(vec2(6.0, 2.0)).show(ui, |ui| {
        for (i, (_, name, min, _, max)) in axes.iter().enumerate() {
            caption(ui, name);
            if ui.add(egui::Slider::new(&mut values[i].1, *min..=*max).step_by(1.0)).drag_stopped() {
                changed = true;
            }
            ui.end_row();
        }
    });
    if changed {
        let spec = values.iter().map(|(t, v)| format!("{t}:{}", v.round())).collect::<Vec<_>>().join(",");
        let _ = app.run("type.char", json!({"attrs": {"fontStyle": format!("{base} {{{spec}}}")}}));
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn placement_relink_button_targets_only_the_chosen_use() {
        let dir = tempfile::tempdir().unwrap();
        let replacement = dir.path().join("replacement.svg");
        std::fs::write(
            &replacement,
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"><rect width="64" height="32" fill="#cc8844"/></svg>"##,
        )
        .unwrap();
        let (mut app, items, assets) = linked_graphics(&[Some("/project/assets/photo.svg")]);
        app.run("selection.set", json!({"ids":[items[0].0]})).unwrap();
        let second = pagenor_doc::ItemId(app.run("edit.duplicate", json!({})).unwrap()["ids"][0].as_u64().unwrap());
        let picked = replacement.to_string_lossy().to_string();
        app.services.pick_open = Some(Box::new(move |_| Some(picked.clone())));
        let mut h = links_harness(app, 420.0);
        h.get_by_label("Placement 2: photo.svg").click();
        h.run_steps(3);
        capture_links(&mut h, "placement-selected");
        h.get_by_label("Relink…").click();
        h.run_steps(3);
        let d = &h.state().session.doc().unwrap().doc;
        assert_eq!(d.item(items[0]).unwrap().graphic().unwrap().asset, assets[0]);
        assert_ne!(d.item(second).unwrap().graphic().unwrap().asset, assets[0]);
        let _ = h.get_by_label("replacement.svg");
        assert!(h.query_by_label("Update All").is_none());
        capture_links(&mut h, "placement-relinked");
        h.get_by_label("Go To").click();
        h.run_steps(3);
        assert_eq!(h.state().session.doc().unwrap().selection.items, vec![second]);
    }
    #[test]
    fn links_panel_exposes_individual_placements_and_makes_action_scope_clear() {
        let path = "/project/assets/photo.svg";
        let (mut app, items, assets) = linked_graphics(&[Some(path)]);
        app.run("selection.set", json!({"ids": [items[0].0]})).unwrap();
        let dup = app.run("edit.duplicate", json!({})).unwrap();
        let second = pagenor_doc::ItemId(dup["ids"][0].as_u64().unwrap());
        assert_eq!(app.session.active().unwrap().doc.item(second).unwrap().graphic().unwrap().asset, assets[0]);

        let mut h = links_harness(app, 420.0);
        let _ = h.get_by_label("Placement 1: photo.svg");
        h.get_by_label("Placement 2: photo.svg").click();
        h.run_steps(3);
        let _ = h.get_by_label("Placement 2 of photo.svg");
        let _ = h.get_by_label("Update All");
        let _ = h.get_by_label("Embed All");
        h.get_by_label("Go To").click();
        h.run_steps(3);
        assert_eq!(h.state().session.active().unwrap().selection.items, vec![second]);

        // Choosing the source name button clears placement scope and restores source-wide labels.
        h.get_by_label("photo.svg").click();
        h.run_steps(3);
        let _ = h.get_by_label("Update");
        let _ = h.get_by_label("Embed");
        assert!(h.query_by_label("Update All").is_none());
        assert!(h.query_by_label("Embed All").is_none());
    }

    fn linked_graphics(paths: &[Option<&str>]) -> (DesignApp, Vec<pagenor_doc::ItemId>, Vec<pagenor_doc::AssetId>) {
        use pagenor_doc::{Asset, AssetId, Content, Graphic, ItemId};
        use std::sync::Arc;
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"title": "Linked graphics"})).unwrap();
        let mut items = Vec::new();
        let mut assets = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let x = 72 + index * 100;
            let id = ItemId(app.run("frame.create", json!({"rect": [x, 72, x + 72, 144]})).unwrap()["id"].as_u64().unwrap());
            let doc = Arc::make_mut(&mut app.session.doc_mut().unwrap().doc);
            let aid = AssetId(doc.alloc());
            doc.assets.insert(
                aid,
                Arc::new(Asset {
                    id: aid,
                    name: "photo.svg".into(),
                    mime: "image/svg+xml".into(),
                    link: path.map(str::to_owned),
                    data: Arc::new(
                        br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" fill="#4488cc"/></svg>"##
                            .to_vec(),
                    ),
                    pixels: Some((32, 32)),
                    page: 0,
                    pdf_crop: Default::default(),
                    pdf_box: None,
                    pdf_recorded_box: None,
                }),
            );
            doc.item_mut(id).unwrap().content = Content::Graphic(Graphic {
                asset: aid,
                size: (72.0, 72.0),
                xf: pagenor_geom::Affine::IDENTITY,
                auto_fit: Default::default(),
                fit_align: 4,
                crop: [0.0; 4],
                clip: None,
                wrap: Default::default(),
            });
            items.push(id);
            assets.push(aid);
        }
        (app, items, assets)
    }

    fn links_harness(app: DesignApp, width: f32) -> Harness<'static, DesignApp> {
        let builder = Harness::builder().with_size(vec2(width, 600.0));
        let builder = if std::env::var_os("PAGENOR_LINKS_FIXTURES").is_some() { builder.wgpu() } else { builder };
        let mut ready = false;
        let mut h = builder.build_ui_state(
            move |ui, app: &mut DesignApp| {
                if !ready {
                    crate::theme::install_fonts(ui.ctx(), "");
                    crate::theme::apply(ui.ctx(), &Tokens::for_brightness(Default::default()));
                    ready = true;
                    return;
                }
                links_panel(app, ui);
            },
            app,
        );
        h.input_mut().max_texture_side = Some(8192);
        h.run_steps(3);
        h
    }

    fn capture_links(h: &mut Harness<'_, DesignApp>, name: &str) {
        let Some(directory) = std::env::var_os("PAGENOR_LINKS_FIXTURES").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&directory).unwrap();
        h.render().unwrap().save(directory.join(format!("links-paths-{name}.png"))).unwrap();
        if name == "same-named-sources" {
            let doc = &h.state().session.active().unwrap().doc;
            let mut value = serde_json::to_value(doc).unwrap();
            value["assetData"] =
                Value::Object(doc.assets.iter().map(|(id, a)| (id.0.to_string(), json!(pagenor_engine::cmd::base64_encode(&a.data)))).collect());
            std::fs::write(directory.join("links-paths-synthetic.pgnr"), serde_json::to_vec(&value).unwrap()).unwrap();
        }
    }

    /// With the caret in text, the Stroke panel offers the text's stroke options, not an empty panel.
    #[test]
    fn stroke_panel_shows_the_text_stroke_options_while_text_is_selected() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [72, 72, 400, 400], "content": "text", "caret": true})).unwrap();
        let mut ready = false;
        let mut h = Harness::builder().with_size(vec2(320.0, 400.0)).build_ui_state(
            move |ui, app: &mut DesignApp| {
                if !ready {
                    crate::theme::install_fonts(ui.ctx(), "");
                    crate::theme::apply(ui.ctx(), &Tokens::for_brightness(Default::default()));
                    ready = true;
                    return;
                }
                stroke_panel(app, ui);
            },
            app,
        );
        h.run_steps(3);
        assert!(h.query_by_label("Select an object.").is_none());
        h.get_by_label("Weight:");
        h.get_by_label("Color:");
        assert!(h.query_by_label("Stroke Behind Fill").is_none(), "do not expose a control without renderer/model support");
    }

    /// As InDesign's: Edit Page takes the Page tool to the page in view, and Properties sets that
    /// page alone; Back returns to the document.
    #[test]
    fn edit_page_shows_the_page_and_sets_its_size_alone() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 3, "facingPages": false})).unwrap();
        app.ui.dock_tab = "properties".into();
        let mut h = crate::test_window::open(app, vec2(1400.0, 900.0));
        crate::canvas::go_to_page(&mut h.state_mut().app, 1);
        h.run_steps(3);
        h.get_by_label("Edit Page").click();
        h.run_steps(3);
        assert_eq!((h.state().app.session.tool_id(), h.state().app.ui.page_edit.map(|(_, page)| page)), ("page", Some(1)));
        assert!(h.query_by_label("Document Setup").is_none(), "no dialog");
        let _ = h.get_by_label("Page Size");
        let _ = h.get_by_label("Margins and Columns");
        h.get_by_label("Landscape").click();
        h.run_steps(3);
        let doc = &h.state().app.session.active().unwrap().doc;
        let size = |abs: usize| doc.page(abs).map(|p| (p.width, p.height)).unwrap();
        assert_eq!(size(1), (792.0, 612.0), "the page turns");
        assert_eq!((size(0), size(2)), ((612.0, 792.0), (612.0, 792.0)), "the others don't");
        h.get_by_label("Back").click();
        h.run_steps(3);
        assert_eq!((h.state().app.session.tool_id(), h.state().app.ui.page_edit.map(|(_, page)| page)), ("selection", None));
        let _ = h.get_by_label("Edit Page");
    }

    #[test]
    fn links_panel_distinguishes_same_named_sources_and_keeps_link_actions() {
        let first = "/project/assets/studio-a/photo.svg";
        let second = "/project/assets/studio-b/photo.svg";
        let (app, items, assets) = linked_graphics(&[Some(first), Some(second), None]);
        let mut h = links_harness(app, 320.0);
        assert_eq!(h.get_all_by_label("photo.svg").count(), 3);
        assert!(h.query_by_label(first).is_some(), "the first source path is visible in the row");
        capture_links(&mut h, "same-named-sources");
        h.get_by_label(second).click();
        h.run_steps(3);
        capture_links(&mut h, "selected-studio-b");
        h.get_by_label("Go To").click();
        h.run_steps(3);
        assert_eq!(h.state().session.active().unwrap().selection.items, vec![items[1]]);
        h.get_by_label("Embed").click();
        h.run_steps(3);
        assert!(h.state().session.active().unwrap().doc.assets[&assets[1]].link.is_none());
        assert_eq!(h.state().session.active().unwrap().doc.assets[&assets[0]].link.as_deref(), Some(first));
        assert!(h.query_by_label(second).is_none(), "an embedded graphic no longer shows a source path");
        assert_eq!(h.get_all_by_label("Embedded").count(), 2);
        assert_eq!(h.get_all_by_label("photo.svg").count(), 3);
        capture_links(&mut h, "embedded");
        h.get_by_label(first).click();
        h.run_steps(3);
        capture_links(&mut h, "selected-studio-a");
        h.get_by_label("Go To").click();
        h.run_steps(3);
        assert_eq!(h.state().session.active().unwrap().selection.items, vec![items[0]]);
    }

    #[test]
    fn links_panel_keeps_long_source_paths_inside_a_narrow_panel() {
        let path = "/project/assets/studio-a/very-long-folder-name/another-long-folder-name/photo.svg";
        let (app, _, _) = linked_graphics(&[Some(path)]);
        let mut h = links_harness(app, 240.0);
        let source = h.get_by_label(path).rect();
        assert!(source.width() < 150.0, "the source is truncated to its column: {source:?}");
        assert!(source.right() <= 240.0, "the source stays inside the narrow panel: {source:?}");
        assert!(h.get_by_label("Page · PPI").rect().right() <= 240.0);
        h.get_by_label(path).click();
        h.run_steps(3);
        assert!(h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(text) if text.galley.job.text == path && !text.galley.elided && text.visual_bounding_rect().right() <= 240.0)), "the selected path is painted in full and wraps inside the panel");
        capture_links(&mut h, "long-path-narrow");
    }

    use egui_kittest::{Harness, kittest::Queryable};

    use super::*;

    #[test]
    fn optical_margin_checkbox_changes_paragraphs_and_undo_restores_them() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect":[72,72,300,200], "content":"text", "text":"Margin test", "caret":true})).unwrap();
        app.run("edit.selectAll", json!({})).unwrap();
        let mut h = Harness::builder().with_size(vec2(320.0, 1400.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let id = egui::Id::new("paragraph_test_fonts");
                if ui.data(|d| d.get_temp::<bool>(id)).is_none() {
                    ui.ctx().set_fonts(crate::theme::font_definitions(pagenor_fonts::CRAFT_FONTS, ""));
                    ui.data_mut(|d| d.insert_temp(id, true));
                    return;
                }
                paragraph_panel(app, ui);
            },
            app,
        );
        h.run_steps(3);
        assert_eq!(text_attrs(h.state_mut()).unwrap()["para"]["opticalMargin"], false);
        h.get_by_label("Optical Margin Alignment").click();
        h.run_steps(2);
        assert_eq!(text_attrs(h.state_mut()).unwrap()["para"]["opticalMargin"], true);
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(text_attrs(h.state_mut()).unwrap()["para"]["opticalMargin"], false);
    }

    fn language(app: &mut DesignApp) -> Value {
        text_attrs(app).unwrap()["chars"]["language"].clone()
    }

    #[test]
    fn properties_character_section_sets_the_language() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [72, 72, 300, 200], "content": "text", "text": "bunun", "caret": true})).unwrap();
        app.run("edit.selectAll", json!({})).unwrap();
        assert_ne!(language(&mut app), "French");
        let mut h = Harness::builder().with_size(vec2(320.0, 1400.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                // The panel's fonts are installed before its first frame.
                let id = egui::Id::new("test_fonts");
                if ui.data(|d| d.get_temp::<bool>(id)).is_none() {
                    crate::theme::install_fonts(ui.ctx(), "");
                    ui.data_mut(|d| d.insert_temp(id, true));
                    return;
                }
                show(app, ui);
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("Language").click();
        h.run_steps(2);
        h.get_by_label("French").click();
        h.run_steps(2);
        assert_eq!(language(h.state_mut()), "French");
    }
}

#[cfg(test)]
mod swatch_click_tests {
    use egui_kittest::{Harness, kittest::Queryable};

    use super::*;

    #[test]
    fn clicking_a_swatch_chip_in_the_appearance_fill_menu_applies_it() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        // A graphic frame: the Appearance section shows a single Fill chip.
        let id = app.run("frame.create", json!({"rect": [72, 72, 300, 200]})).unwrap()["id"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        let before = app.session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().fill.swatch.clone();
        assert_ne!(before, "[Paper]");
        let mut h = Harness::builder().with_size(vec2(320.0, 1400.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let id = egui::Id::new("test_fonts");
                if ui.data(|d| d.get_temp::<bool>(id)).is_none() {
                    crate::theme::install_fonts(ui.ctx(), "");
                    ui.data_mut(|d| d.insert_temp(id, true));
                    return;
                }
                show(app, ui);
            },
            app,
        );
        h.run_steps(3);
        // Open the Fill menu from the Appearance chip.
        h.get_by_label("Fill swatch").click();
        h.run_steps(3);
        // Click the *chip* (the row's left edge), not the name.
        let name = "[Paper]".to_string();
        let row = h.get_by_label(&name).rect();
        // The row spans the menu (chip + name), not just the name text.
        assert!(row.width() > 150.0, "the row is the full menu width, chip included: {row:?}");
        let p = row.min + vec2(8.0, row.height() / 2.0);
        h.hover_at(p);
        h.drag_at(p);
        h.drop_at(p);
        h.run_steps(4);
        let after = h.state().session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().fill.swatch.clone();
        assert_eq!(after, name, "clicking the swatch chip applies it");
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(h.state().session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().fill.swatch, before);
    }
}

#[cfg(test)]
mod color_picker_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    #[test]
    fn double_click_fill_and_stroke_open_picker_and_confirm_undo() {
        for target in ["fill", "stroke"] {
            let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({})).unwrap();
            let id = app.run("frame.create", json!({"rect":[72,72,300,200]})).unwrap()["id"].as_u64().unwrap();
            app.run("selection.set", json!({"ids":[id]})).unwrap();
            let before = app.session.active().unwrap().doc.clone();
            let mut h = Harness::builder().with_step_dt(1.0 / 60.0).with_size(vec2(1440.0, 900.0)).build_ui_state(
                |ui, app: &mut DesignApp| {
                    let ctx = ui.ctx().clone();
                    app.logic(&ctx);
                    app.ui(ui);
                },
                app,
            );
            h.run_steps(3);
            let pos = h.get_by_label(&format!("{} swatch", if target == "fill" { "Fill" } else { "Stroke" })).rect().center();
            // A recent click elsewhere can make egui classify the next double as a triple.
            let outside = egui::pos2(10.0, 10.0);
            h.hover_at(outside);
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: outside, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            }
            h.run_steps(1);
            for _ in 0..2 {
                h.hover_at(pos);
                for pressed in [true, false] {
                    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
                }
                h.run_steps(1);
            }
            let d = h.state().ui.dialog.as_ref().expect("double click opens picker");
            assert_eq!(d.id, "colorPicker");
            assert_eq!(d.fields["target"], target);
            h.state_mut().ui.dialog.as_mut().unwrap().fields.insert("hex".into(), json!("#2367ab"));
            crate::dialogs::confirm(h.state_mut()).unwrap();
            assert_ne!(h.state().session.active().unwrap().doc, before);
            h.state_mut().run("edit.undo", json!({})).unwrap();
            assert_eq!(h.state().session.active().unwrap().doc, before);
        }
    }
    fn panel(app: DesignApp) -> Harness<'static, DesignApp> {
        let mut h = Harness::builder().with_step_dt(1.0 / 60.0).with_size(vec2(320.0, 1400.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let id = egui::Id::new("test_fonts");
                if ui.data(|d| d.get_temp::<bool>(id)).is_none() {
                    crate::theme::install_fonts(ui.ctx(), "");
                    ui.data_mut(|d| d.insert_temp(id, true));
                    return;
                }
                show(app, ui);
            },
            app,
        );
        h.run_steps(3);
        h
    }

    #[test]
    fn properties_transform_values_follow_a_selected_graphic() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let f = app.run("frame.create", json!({"rect": [100, 100, 300, 300], "content": "graphic"})).unwrap()["id"].clone();
        let png = pagenor_render::Rendered { width: 200, height: 100, pixels: vec![255; 200 * 100 * 4] }.to_png();
        app.run("file.place", json!({"base64": pagenor_engine::cmd::base64_encode(&png), "name": "synthetic.png", "frame": f})).unwrap();
        app.run("transform.rotate", json!({"ids": [f], "angle": -45})).unwrap();
        app.run("selection.set", json!({"ids": [f], "content": true})).unwrap();
        app.run("transform.set", json!({"rotation": 0})).unwrap();
        let info = super::sel_info(&app).unwrap();
        assert!((info.page_rect.width() - 400.0).abs() < 1e-6 && (info.page_rect.height() - 200.0).abs() < 1e-6);
        let h = panel(app);
        assert!(
            h.query_by(|n| n.role() == egui::accesskit::Role::TextInput && n.value().as_deref() == Some("-45°")).is_none(),
            "the graphic's angle is shown rather than its frame's angle"
        );
    }

    #[test]
    fn several_objects_are_named_as_indesign_names_them() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let text = |app: &mut DesignApp, x: u64| {
            app.run("frame.create", json!({"rect": [x, 72, x + 100, 140], "content": "text", "text": "75%"})).unwrap()["id"].as_u64().unwrap()
        };
        let (a, b) = (text(&mut app, 72), text(&mut app, 200));
        let rect = app.run("frame.create", json!({"rect": [72, 200, 172, 300]})).unwrap()["id"].as_u64().unwrap();
        let title = |app: &mut DesignApp, ids: Vec<u64>| {
            app.run("selection.set", json!({ "ids": ids })).unwrap();
            selection_title(app, &super::super::sel_info(app))
        };
        assert_eq!(title(&mut app, vec![a, b]), "Text Frames");
        // A number, its text and the square under it: the tutorial's column.
        assert_eq!(title(&mut app, vec![a, b, rect]), "Mixed Objects");
        assert_eq!(title(&mut app, vec![a]), "Text Frame");
        // Empty graphic frames, as the tutorial's slanted row: "Frames".
        let frames: Vec<u64> = (0..2)
            .map(|k| {
                app.run("frame.create", json!({"rect": [72 + 120 * k, 400, 172 + 120 * k, 480], "content": "graphic"})).unwrap()["id"]
                    .as_u64()
                    .unwrap()
            })
            .collect();
        assert_eq!(title(&mut app, frames.clone()), "Frames");
        let shape = app.run("frame.create", json!({"rect": [72, 500, 172, 580], "content": "unassigned"})).unwrap()["id"].as_u64().unwrap();
        assert_eq!(title(&mut app, vec![frames[0], shape]), "Mixed Objects", "a frame and a drawn rectangle");
        // Placed images, as the tutorial's three pictures.
        let png = pagenor_render::Rendered { width: 40, height: 40, pixels: vec![200u8; 40 * 40 * 4] }.to_png();
        let b64 = pagenor_engine::cmd::base64_encode(&png);
        let mut pics = vec![];
        for x in [300, 420] {
            let f = app.run("frame.create", json!({"rect": [x, 200, x + 100, 300], "content": "graphic"})).unwrap()["id"].as_u64().unwrap();
            app.run("file.place", json!({"base64": b64, "name": "a.png", "frame": f})).unwrap();
            pics.push(f);
        }
        // Embedded pictures (placed from bytes) are images; ones placed from files, as in the
        // tutorial, linked files; some of each, mixed.
        assert_eq!(title(&mut app, pics.clone()), "Images");
        assert_eq!(title(&mut app, vec![pics[0]]), "Image");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("snowflake.png");
        // A different raster keeps linked and embedded assets distinct: the importer
        // deduplicates identical bytes, so reusing `png` makes all frames share link metadata.
        let linked_png = pagenor_render::Rendered { width: 1, height: 1, pixels: vec![255, 0, 0, 255] }.to_png();
        std::fs::write(&path, &linked_png).unwrap();
        let linked: Vec<u64> = [320, 440]
            .into_iter()
            .map(|y| {
                let f = app.run("frame.create", json!({"rect": [300, y, 400, y + 100], "content": "graphic"})).unwrap()["id"].as_u64().unwrap();
                app.run("file.place", json!({"path": path.to_string_lossy(), "frame": f})).unwrap();
                f
            })
            .collect();
        assert_eq!(title(&mut app, vec![linked[0]]), "Linked File");
        assert_eq!(title(&mut app, linked.clone()), "Linked Files");
        assert_eq!(title(&mut app, vec![linked[0], pics[0]]), "Mixed Objects");
    }

    #[test]
    fn apply_to_text_colours_the_text_of_several_text_frames() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let mut ids = vec![];
        let mut stories = vec![];
        for x in [72, 250, 430] {
            let r = app.run("frame.create", json!({"rect": [x, 72, x + 150, 140], "content": "text", "text": "75%"})).unwrap();
            ids.push(r["id"].as_u64().unwrap());
            stories.push(pagenor_doc::StoryId(r["story"].as_u64().unwrap()));
        }
        app.run("selection.set", json!({"ids": ids})).unwrap();
        let mut h = panel(app);
        h.get_by_label("Fill swatch").click();
        h.run_steps(3);
        // Three text frames, as one: Apply To is offered.
        assert!(h.query_by_label("Apply To:").is_some());
        h.get_by_label("Text").click();
        h.run_steps(3);
        h.get_by_label(CYAN).click();
        h.run_steps(3);
        let doc = &h.state().session.active().unwrap().doc;
        for (id, story) in ids.iter().zip(&stories) {
            assert_eq!(doc.story(*story).unwrap().char_format_at(0).over.fill.as_deref(), Some(CYAN), "every frame's text is cyan");
            assert_eq!(doc.item(pagenor_doc::ids::ItemId(*id)).unwrap().fill.swatch, "[None]", "the frames aren't");
        }
    }

    /// Several objects: Properties › Align shows InDesign's Distribute Objects and Distribute
    /// Spacing rows; a button spreads the objects, and Use Spacing sets the distance.
    #[test]
    fn several_objects_can_be_distributed_from_properties() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let ids: Vec<u64> = [72.0, 100.0, 300.0]
            .iter()
            .map(|y| app.run("frame.create", json!({"rect": [72.0, *y, 132.0, y + 20.0]})).unwrap()["id"].as_u64().unwrap())
            .collect();
        app.run("selection.set", json!({ "ids": ids })).unwrap();
        let top = |app: &DesignApp, id: u64| app.session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().bounds().y0;
        let mut h = panel(app);
        let _ = h.get_by_label("Distribute Objects:");
        let _ = h.get_by_label("Distribute Spacing:");
        h.get_by_label("Distribute top edges").click();
        h.run_steps(3);
        assert_eq!(top(h.state(), ids[1]), 186.0, "the middle one halfway between the others");
        // Use Spacing ticked under Distribute Spacing, with 0: the frames touch. (The checkbox is
        // set through its state; #1394 makes checkboxes visible to assistive technology.)
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("props_distribute_spacing"), (true, 0.0f64)));
        h.run_steps(2);
        h.state_mut().run("selection.set", json!({ "ids": ids })).unwrap();
        h.get_by_label("Distribute vertical space").click();
        h.run_steps(3);
        assert_eq!(top(h.state(), ids[1]) - top(h.state(), ids[0]), 20.0, "Use Spacing with 0: the frames touch");
    }

    /// The Align To button shows the target picked in its menu.
    #[test]
    fn the_align_to_button_shows_its_target() {
        assert_eq!(align_to_icon("selection"), "align-to");
        assert_eq!(align_to_icon("keyObject"), "align-to-key");
        assert_eq!(align_to_icon("margins"), "align-to-margins");
        assert_eq!(align_to_icon("page"), "align-to-page");
        assert_eq!(align_to_icon("spread"), "align-to-spread");
    }

    #[test]
    fn transform_flips_and_rotates_from_properties() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let id = app.run("frame.create", json!({"rect": [72, 72, 300, 200]})).unwrap()["id"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        let mut h = panel(app);
        let xf = |h: &Harness<'_, DesignApp>| h.state().session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().xf;
        // Flip Horizontal mirrors the frame (a negative determinant); Flip Vertical as well brings it
        // back to a half turn, as in the tutorial's petal.
        h.get_by_label("Flip Horizontal").click();
        h.run_steps(3);
        assert!(xf(&h).determinant() < 0.0, "{:?}", xf(&h));
        h.get_by_label("Flip Vertical").click();
        h.run_steps(3);
        let c = xf(&h).as_coeffs();
        assert!((c[0] + 1.0).abs() < 1e-9 && (c[3] + 1.0).abs() < 1e-9, "a half turn: {c:?}");
        let info = h.state_mut().session.execute("transform.info", &json!({})).unwrap();
        assert!((info["rotation"].as_f64().unwrap().abs() - 180.0).abs() < 1e-6, "{info}");
        // A quarter turn clockwise from there.
        h.get_by_label("Rotate 90° Clockwise").click();
        h.run_steps(3);
        let info = h.state_mut().session.execute("transform.info", &json!({})).unwrap();
        assert!((info["rotation"].as_f64().unwrap() - 90.0).abs() < 1e-6, "{info}");
        // The angle and scale fields are there.
        assert!(h.query_by(|n| n.role() == egui::accesskit::Role::TextInput && n.value().as_deref() == Some("90°")).is_some());
    }
    #[test]
    fn several_shapes_show_pathfinder_and_intersect_combines_them() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let a = app.run("frame.create", json!({"rect": [100, 100, 300, 300], "shape": "ellipse"})).unwrap()["id"].clone();
        let b = app.run("frame.create", json!({"rect": [200, 100, 300, 200]})).unwrap()["id"].clone();
        // One shape: no Pathfinder section.
        app.run("selection.set", json!({"ids": [a]})).unwrap();
        let mut h = panel(app);
        assert!(h.query_by_label("Pathfinder").is_none());
        // Two: the section and its five buttons; Intersect leaves one shape, the ellipse's quarter.
        h.state_mut().run("selection.set", json!({"ids": [a, b]})).unwrap();
        h.run_steps(3);
        assert!(h.query_by_label("Pathfinder").is_some());
        for op in ["Add", "Subtract", "Intersect", "Exclude Overlap", "Minus Back"] {
            assert!(h.query_by_label(op).is_some(), "{op}");
        }
        h.get_by_label("Intersect").click();
        h.run_steps(3);
        let doc = &h.state().session.active().unwrap().doc;
        let items = &doc.spreads[0].items;
        assert_eq!(items.len(), 1, "one shape left");
        let r = items[0].bounds();
        assert!((r.x0 - 200.0).abs() < 0.5 && (r.y1 - 200.0).abs() < 0.5 && (r.x1 - 300.0).abs() < 0.5, "{r:?}");
    }
    /// Properties › Text Wrap shows the four offsets under the wrap buttons, as InDesign's
    /// Properties panel does: linked at first, so one value sets all four; unlinked, one side.
    #[test]
    fn properties_text_wrap_shows_and_sets_the_offsets() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let id = app.run("frame.create", json!({"rect": [72, 72, 300, 200], "shape": "rectangle"})).unwrap()["id"].as_u64().unwrap();
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        app.run("object.textWrap", json!({"mode": "boundingBox", "offset": 0})).unwrap();
        let offsets = |app: &DesignApp| app.session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().wrap.offsets;
        let mut h = panel(app);
        // The fields between the Text Wrap heading and Quick Actions: Top, Left, Bottom, Right.
        let fields = |h: &Harness<'_, DesignApp>| {
            let (top, bottom) = (h.get_by_label("Text Wrap").rect().bottom(), h.get_by_label("Quick Actions").rect().top());
            let mut v: Vec<egui::Rect> = h
                .get_all_by_role(egui::accesskit::Role::TextInput)
                .map(|n| n.rect())
                .filter(|r| r.center().y > top && r.center().y < bottom)
                .collect();
            v.sort_by(|a, b| (a.top(), a.left()).partial_cmp(&(b.top(), b.left())).unwrap());
            v
        };
        let f = fields(&h);
        assert_eq!(f.len(), 4, "four offsets: {f:?}");
        let type_in = |h: &mut Harness<'_, DesignApp>, at: egui::Rect, text: &str| {
            h.hover_at(at.center());
            h.drag_at(at.center());
            h.drop_at(at.center());
            h.run_steps(2);
            h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
            h.event(egui::Event::Text(text.into()));
            h.key_press(egui::Key::Enter);
            h.run_steps(3);
        };
        // Linked: the top offset sets all four.
        type_in(&mut h, f[0], "12pt");
        assert_eq!(offsets(h.state()), [12.0; 4]);
        // Unlinked: the bottom one alone.
        let (top, bottom) = (h.get_by_label("Text Wrap").rect().bottom(), h.get_by_label("Quick Actions").rect().top());
        h.get_all_by_label("Make all settings the same").find(|n| n.rect().center().y > top && n.rect().center().y < bottom).unwrap().click();
        h.run_steps(2);
        let f = fields(&h);
        type_in(&mut h, f[2], "6pt");
        assert_eq!(offsets(h.state()), [12.0, 12.0, 6.0, 12.0], "[top, left, bottom, right]");
    }

    /// Properties › Frame Fitting has Auto-Fit and an Options button, as InDesign's: ticking
    /// Auto-Fit makes the picture refit when its frame is resized.
    #[test]
    fn properties_frame_fitting_sets_auto_fit_and_opens_its_options() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let id = app.run("frame.create", json!({"rect": [72, 72, 272, 172]})).unwrap()["id"].as_u64().unwrap();
        let png = pagenor_render::Rendered { width: 40, height: 20, pixels: vec![200; 40 * 20 * 4] }.to_png();
        app.run("file.place", json!({"base64": pagenor_engine::cmd::base64_encode(&png), "name": "p.png", "frame": id})).unwrap();
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        let graphic = |app: &DesignApp| app.session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().graphic().unwrap().clone();
        assert_eq!(graphic(&app).auto_fit, pagenor_doc::Fitting::None);
        let mut h = panel(app);
        // A checkbox its section disables says so: Invert, with no text wrap.
        use egui_kittest::kittest::NodeT;
        assert!(h.get_by_label("Invert").accesskit_node().is_disabled());
        assert!(!h.get_by_label("Auto-Fit").accesskit_node().is_disabled());
        h.get_by_label("Auto-Fit").click();
        h.run_steps(3);
        assert_ne!(graphic(h.state()).auto_fit, pagenor_doc::Fitting::None, "Auto-Fit is on");
        // The frame resized: the picture follows it.
        h.state_mut().run("transform.resize", json!({"from": [72, 72, 272, 172], "to": [72, 72, 372, 272]})).unwrap();
        let g = graphic(h.state());
        let r = g.xf.transform_rect_bbox(pagenor_geom::Rect::new(0.0, 0.0, g.size.0, g.size.1));
        assert!(r.width() > 250.0, "refitted to the larger frame: {r:?}");
        h.get_by_label("Options").click();
        h.run_steps(3);
        assert!(h.state().ui.dialog.is_some(), "Frame Fitting Options opens");
    }

    const CYAN: &str = "C=100 M=0 Y=0 K=0";

    #[test]
    fn the_fill_menu_sets_a_tint() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let id = app.run("frame.create", json!({"rect": [72, 72, 300, 200]})).unwrap()["id"].as_u64().unwrap();
        app.run("object.fill", json!({"swatch": CYAN, "ids": [id]})).unwrap();
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        let mut h = panel(app);
        h.get_by_label("Fill swatch").click();
        h.run_steps(3);
        // A frame that isn't a text frame: no Apply To.
        assert!(h.query_by_label("Apply To:").is_none());
        // The field on the Tint row (Opacity also reads 100%).
        let row = h.get_by_label("Tint:").rect();
        h.query_all_by(|n| n.role() == egui::accesskit::Role::TextInput && n.value().as_deref() == Some("100%"))
            .find(|n| (n.rect().center().y - row.center().y).abs() < 8.0)
            .expect("the Tint field")
            .click();
        h.run_steps(2);
        h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.event(egui::Event::Text("25".into()));
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let fill = h.state().session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().fill.clone();
        assert_eq!((fill.swatch.as_str(), fill.tint), (CYAN, 0.25), "the tint, on the same swatch");
    }

    #[test]
    fn a_tint_on_several_objects_keeps_each_ones_swatch() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let a = app.run("frame.create", json!({"rect": [72, 72, 200, 200]})).unwrap()["id"].as_u64().unwrap();
        let b = app.run("frame.create", json!({"rect": [220, 72, 300, 200]})).unwrap()["id"].as_u64().unwrap();
        app.run("object.fill", json!({"swatch": CYAN, "ids": [a]})).unwrap();
        app.run("object.fill", json!({"swatch": "[Black]", "ids": [b]})).unwrap();
        app.run("selection.set", json!({"ids": [a, b]})).unwrap();
        let mut h = panel(app);
        h.get_by_label("Fill swatch").click();
        h.run_steps(3);
        let row = h.get_by_label("Tint:").rect();
        h.query_all_by(|n| n.role() == egui::accesskit::Role::TextInput && n.value().as_deref() == Some("100%"))
            .find(|n| (n.rect().center().y - row.center().y).abs() < 8.0)
            .expect("the Tint field")
            .click();
        h.run_steps(2);
        h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.event(egui::Event::Text("25".into()));
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let doc = &h.state().session.active().unwrap().doc;
        let fill = |id: u64| doc.item(pagenor_doc::ids::ItemId(id)).unwrap().fill.clone();
        assert_eq!((fill(a).swatch.as_str(), fill(a).tint), (CYAN, 0.25));
        assert_eq!((fill(b).swatch.as_str(), fill(b).tint), ("[Black]", 0.25), "the second keeps its own swatch");
    }

    #[test]
    fn apply_to_text_colours_a_text_frames_text_not_the_frame() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let r = app.run("frame.create", json!({"rect": [72, 72, 300, 200], "content": "text", "text": "Heading"})).unwrap();
        let (id, story) = (r["id"].as_u64().unwrap(), pagenor_doc::StoryId(r["story"].as_u64().unwrap()));
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        let mut h = panel(app);
        h.get_by_label("Fill swatch").click();
        h.run_steps(3);
        h.get_by_label("Text").click();
        h.run_steps(3);
        h.get_by_label(CYAN).click();
        h.run_steps(3);
        let doc = &h.state().session.active().unwrap().doc;
        assert_eq!(doc.story(story).unwrap().char_format_at(0).over.fill.as_deref(), Some(CYAN), "the text is cyan");
        assert_eq!(doc.item(pagenor_doc::ids::ItemId(id)).unwrap().fill.swatch, "[None]", "the frame isn't");
        // The existing double-click picker follows the chosen text target too.
        assert!(!egui::Popup::is_any_open(&h.ctx), "choosing a swatch closes its popup");
        let pos = h.get_by_label("Fill swatch").rect().center();
        h.run_steps(30);
        for _ in 0..2 {
            h.hover_at(pos);
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            }
            h.run_steps(1);
        }
        let dialog = h.state_mut().ui.dialog.as_mut().expect("colour picker");
        assert!(dialog.b("text"));
        dialog.fields.insert("hex".into(), json!("#123456"));
        let result = crate::dialogs::confirm(h.state_mut()).unwrap();
        let doc = &h.state().session.active().unwrap().doc;
        assert_eq!(doc.story(story).unwrap().char_format_at(0).over.fill.as_deref(), result["swatch"].as_str());
        assert_eq!(doc.item(pagenor_doc::ids::ItemId(id)).unwrap().fill.swatch, "[None]");
    }
    /// Two objects: the Distribute buttons need Use Spacing (the command spreads three or more
    /// otherwise), so they are off until it is ticked, and then spread the two by it.
    #[test]
    fn two_objects_are_distributed_only_by_a_spacing() {
        use egui_kittest::kittest::NodeT;
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let ids: Vec<u64> = [72.0, 300.0]
            .iter()
            .map(|y| app.run("frame.create", json!({"rect": [72.0, *y, 132.0, y + 20.0]})).unwrap()["id"].as_u64().unwrap())
            .collect();
        app.run("selection.set", json!({ "ids": ids })).unwrap();
        let top = |app: &DesignApp, id: u64| app.session.active().unwrap().doc.item(pagenor_doc::ids::ItemId(id)).unwrap().bounds().y0;
        let mut h = panel(app);
        let off = |h: &Harness<'_, DesignApp>, l: &str| h.get_by_label(l).accesskit_node().is_disabled();
        assert!(off(&h, "Distribute top edges") && off(&h, "Distribute vertical space"), "two objects need a spacing");
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("props_distribute_spacing"), (true, 10.0f64)));
        h.run_steps(2);
        assert!(!off(&h, "Distribute vertical space") && off(&h, "Distribute top edges"), "Use Spacing turns its own row on");
        h.get_by_label("Distribute vertical space").click();
        h.run_steps(3);
        assert_eq!(top(h.state(), ids[1]) - top(h.state(), ids[0]), 30.0, "a 10 pt gap between the two");
    }
}

/// Master page controls pin the stable master/page IDs rather than an absolute document-page number.
fn master_page_sections(app: &mut DesignApp, ui: &mut Ui) {
    let Some((page_id, _)) = crate::canvas::viewed_page(app) else { return };
    let Some(st) = app.session.active() else { return };
    let doc = st.doc.clone();
    let Some((si, pi)) = doc.parents.iter().enumerate().find_map(|(si, sp)| sp.pages.iter().position(|p| p.id == page_id).map(|pi| (si, pi))) else {
        return;
    };
    let Some(spread) = doc.parents.get(si) else { return };
    let Some(page) = spread.pages.get(pi) else { return };
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Master Page").strong());
        if ui.button("Back").clicked() {
            app.select_tool("selection");
        }
    });
    ui.separator();
    let names: Vec<_> = spread
        .pages
        .iter()
        .enumerate()
        .map(|(index, page)| match page.side {
            pagenor_doc::PageSide::Left => "Left Master".to_string(),
            pagenor_doc::PageSide::Right => "Right Master".to_string(),
            _ => format!("Master Page {}", index + 1),
        })
        .collect();
    let mut chosen = pi;
    egui::ComboBox::from_id_salt("master_page_side").selected_text(names.get(pi).map_or("", String::as_str)).show_ui(ui, |ui| {
        for (index, name) in names.iter().enumerate() {
            ui.selectable_value(&mut chosen, index, name);
        }
    });
    if chosen != pi {
        if let Err(error) = crate::canvas::go_to_master(app, si, Some(chosen)) {
            app.status(error);
        }
        return;
    }
    section(ui, "Page Size", true);
    let mut size = None;
    for (key, label, value, unit) in
        [("width", "W:", page.width, doc.settings.horizontal_units), ("height", "H:", page.height, doc.settings.vertical_units)]
    {
        ui.horizontal(|ui| {
            ui.label(label);
            if let Some(value) =
                NumField::measure(&format!("master_page_{key}"), Some(value), unit).width(100.0).spinner().range(1.0, 15552.0).show(ui)
            {
                size = Some((key, value));
            }
        });
    }
    if let Some((key, value)) = size {
        let mut params = json!({"parent":spread.id.0,"page":pi});
        params[key] = json!(value);
        let _ = app.run("layout.parentPageSize", params);
    }
    if ui.button("Margins and Columns…").clicked() {
        let _ = app.run("app.masterSettings", json!({"index":si}));
    }
}

/// A UI convenience, keeping exact type.para requests unchanged for scripts and imports.
pub(crate) fn set_drop_cap(app: &mut DesignApp, key: &str, value: u64) {
    let add_character = key == "dropCapLines" && value > 0 && app.session.selection_paras_all(|p| p.drop_cap_chars == 0);
    let attrs = if add_character { json!({key:value,"dropCapChars":1}) } else { json!({key:value}) };
    if app.run("type.para", json!({"attrs":attrs})).is_ok() && add_character {
        app.status(crate::i18n::tr(&app.ui.language, "Characters set to 1").to_owned());
    }
}

/// Shared paragraph direction controls for the panel and the two-row Control bar.
pub(crate) fn paragraph_direction_controls(app: &mut DesignApp, ui: &mut Ui, p: &Value, show_caption: bool) {
    let cur: Align = serde_json::from_value(p["align"].clone()).unwrap_or(Align::Left);
    ui.add_enabled_ui(p.is_object(), |ui| {
        let rtl = p["direction"] == "rightToLeft";
        ui.horizontal(|ui| {
            if show_caption {
                caption(ui, crate::i18n::tr(&app.ui.language, "Direction"));
            }
            for (on, label, dir) in [(!rtl, "Left to Right", "leftToRight"), (rtl, "Right to Left", "rightToLeft")] {
                if ui.selectable_label(on, crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, label))).clicked() && !on {
                    let align = match cur {
                        Align::Left => Align::Right,
                        Align::Right => Align::Left,
                        a => a,
                    };
                    let _ = app.run("type.para", json!({"attrs": {"direction": dir, "align": align}}));
                }
            }
        });
    });
}

#[cfg(test)]
mod direction81_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    #[test]
    fn paragraph_direction_controls_mirror_alignment_and_undo_without_changing_text() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let f = app.run("frame.create", json!({"rect":[36,36,400,300],"content":"text","text":"Text"})).unwrap();
        app.run("text.select", json!({"story":f["story"],"anchor":0,"focus":4})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        let mut h = Harness::builder().with_size(vec2(400.0, 200.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                let attrs = app.run("type.selectionAttrs", json!({})).unwrap();
                paragraph_direction_controls(app, ui, &attrs["para"], true);
            },
            app,
        );
        h.run_steps(3);
        h.get_by_label("Right to Left").click();
        h.run_steps(3);
        let attrs = h.state_mut().run("type.selectionAttrs", json!({})).unwrap();
        assert_eq!(attrs["para"]["direction"], "rightToLeft");
        assert_eq!(attrs["para"]["align"], "right");
        let undo = h.state().session.doc().unwrap().history.undo.len();
        h.get_by_label("Right to Left").click();
        h.run_steps(3);
        assert_eq!(h.state().session.doc().unwrap().history.undo.len(), undo);
        h.state_mut().run("edit.undo", json!({})).unwrap();
        assert_eq!(h.state().session.doc().unwrap().doc, before);
    }
}
