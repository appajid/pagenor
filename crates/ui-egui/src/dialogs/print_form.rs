//! Print options for the existing native spooler; rendering this form never submits a job.
use super::{Dialog, check, combo, pdf_export_params, text_field, translated_combo};
use crate::DesignApp;
use serde_json::{Value, json};

pub(super) fn open(app: &mut DesignApp) {
    let printers = app.session.execute("file.printers", &json!({})).unwrap_or_default();
    let printer = printers["default"].as_str().or_else(|| printers["printers"][0].as_str()).unwrap_or_default();
    app.ui.dialog = Some(Dialog::new(
        "print",
        json!({
            "uid":app.session.active().map(|st|st.uid), "printers":printers["printers"],"printer":printer,
            "copies":1,"collate":true,"duplex":"default","grayscale":false,
            "range":"all","pages":"1","sequence":"all","reverseOrder":false,"spreads":false,
            "scaling":"shrinkToFit","bleed":false,"marksCrop":false,"marksBleed":false,"marksPageInfo":false,
            "marksWeight":"0.25 pt","marksOffset":"6 pt","standard":"none","flatten":"","compressImages":false
        }),
    ));
}

pub(super) fn normalize_marks(d: &mut Dialog) {
    if d.b("marks") {
        if !(d.b("marksCrop") || d.b("marksBleed") || d.b("marksPageInfo")) {
            for key in ["marksCrop", "marksBleed", "marksPageInfo"] {
                d.fields.insert(key.into(), json!(true));
            }
        }
        d.fields.remove("marks");
    }
}

pub(super) fn show(app: &mut DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = app.ui.language.as_str();
    let head = |ui: &mut egui::Ui, title: &str| {
        ui.add_space(5.0);
        crate::rtl::label(ui, egui::RichText::new(crate::i18n::tr(lang, title)).font(crate::theme::semibold(12.0)));
    };
    normalize_marks(d);
    head(ui, "General");
    egui::Grid::new("print_general").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Printer:"));
        let printers: Vec<_> =
            d.fields.get("printers").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        let current = d.s("printer");
        if printers.is_empty() {
            crate::rtl::label(ui, crate::i18n::tr(lang, "System default"));
        } else {
            egui::ComboBox::from_id_salt("printer").selected_text(&current).width(220.0).show_ui(ui, |ui| {
                for p in &printers {
                    if ui.selectable_label(*p == current, p).clicked() {
                        d.fields.insert("printer".into(), json!(p));
                    }
                }
            });
        }
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Copies:"));
        ui.horizontal(|ui| {
            text_field(ui, d, "copies", 50.0);
            check(ui, d, "collate", crate::i18n::tr(lang, "Collate"));
        });
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Pages:"));
        ui.horizontal(|ui| {
            let range = d.s("range");
            if ui.radio(range == "all", crate::i18n::tr(lang, "All")).clicked() {
                d.fields.insert("range".into(), json!("all"));
            }
            if ui.radio(range == "range", crate::i18n::tr(lang, "Range:")).clicked() {
                d.fields.insert("range".into(), json!("range"));
            }
            text_field(ui, d, "pages", 120.0);
        });
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Sequence:"));
        translated_combo(lang, ui, d, "sequence", &[("all", "All"), ("odd", "Odd Pages"), ("even", "Even Pages")]);
        ui.end_row();
    });
    ui.horizontal(|ui| {
        check(ui, d, "reverseOrder", crate::i18n::tr(lang, "Reverse Order"));
        check(ui, d, "spreads", crate::i18n::tr(lang, "Spreads"));
    });
    head(ui, "Setup");
    egui::Grid::new("print_setup").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Scaling:"));
        combo(ui, d, "scaling", &[("shrinkToFit", "Fit oversized sheets"), ("exact", "Original size")]);
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Two-sided:"));
        translated_combo(
            lang,
            ui,
            d,
            "duplex",
            &[("default", "Printer default"), ("off", "Off"), ("longEdge", "Long edge"), ("shortEdge", "Short edge")],
        );
        ui.end_row();
    });
    head(ui, "Marks and Bleeds");
    super::marks_and_bleeds(ui, d, lang);
    head(ui, "Output");
    egui::Grid::new("print_output").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, crate::i18n::tr(lang, "Standard:"));
        translated_combo(lang, ui, d, "standard", &[("none", "None"), ("x4", "PDF/X-4"), ("a2b", "PDF/A-2b")]);
        ui.end_row();
        crate::rtl::label(ui, crate::i18n::tr(lang, "Transparency Flattener:"));
        translated_combo(lang, ui, d, "flatten", &[("", "None"), ("high", "High"), ("medium", "Medium"), ("low", "Low")]);
        ui.end_row();
    });
    ui.horizontal(|ui| {
        check(ui, d, "compressImages", crate::i18n::tr(lang, "Compress images"));
        check(ui, d, "grayscale", crate::i18n::tr(lang, "Grayscale"));
    });
    if !d.s("status").is_empty() {
        crate::rtl::label(ui, d.s("status"));
    }
    let params = params(d);
    crate::output_preview::show(app, ui, d, params);
}

pub(super) fn params(d: &Dialog) -> Result<Value, String> {
    let copies = d
        .n("copies")
        .filter(|n| n.is_finite() && n.fract() == 0.0 && (1.0..=999.0).contains(n))
        .ok_or("Copies must be a whole number between 1 and 999")? as u64;
    let mut d = d.clone();
    normalize_marks(&mut d);
    let mut params = pdf_export_params(&d)?;
    for key in ["tagged", "title", "path", "_pdfFileName"] {
        if let Some(m) = params.as_object_mut() {
            m.remove(key);
        }
    }
    params["printer"] = if d.s("printer").is_empty() { Value::Null } else { json!(d.s("printer")) };
    params["copies"] = json!(copies);
    for key in ["collate", "grayscale", "reverseOrder"] {
        params[key] = json!(d.b(key));
    }
    for (key, default) in [("scaling", "shrinkToFit"), ("sequence", "all"), ("duplex", "default"), ("standard", "none")] {
        params[key] =
            d.fields.get(key).filter(|v| !v.is_null() && !matches!(v, Value::String(s) if s.is_empty())).cloned().unwrap_or_else(|| json!(default));
    }
    if let Some(flatten) = d.fields.get("flatten").filter(|v| !v.is_null() && !matches!(v,Value::String(s) if s.is_empty())) {
        params["flatten"] = flatten.clone();
    } else if let Some(m) = params.as_object_mut() {
        m.remove("flatten");
    }
    if d.s("range") == "all"
        && let Some(m) = params.as_object_mut()
    {
        m.remove("pages");
    }
    Ok(params)
}

pub(super) fn confirm(app: &mut DesignApp, d: Dialog) -> Result<Value, String> {
    let result = (|| {
        if let Some(uid) = d.fields.get("uid").and_then(Value::as_u64)
            && app.session.active().map(|st| st.uid) != Some(uid)
        {
            return Err("The original document is no longer active".into());
        }
        let params = params(&d)?;
        let r = app.run("file.print", params)?;
        let warnings = crate::export_warnings::show(app, "", &r);
        if warnings && let Some(dialog) = &mut app.ui.dialog {
            dialog.fields.insert("title".into(), json!("Print Warnings"));
        }
        let suffix = if warnings { " (see print warnings)" } else { "" };
        app.status(format!("Sent {} page(s) to {}{suffix}", r["pages"], r["printer"].as_str().unwrap_or("the default printer")));
        Ok(r)
    })();
    if let Err(e) = &result {
        let mut d = d;
        d.fields.insert("status".into(), json!(e));
        app.ui.dialog = Some(d);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> DesignApp {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages":4})).unwrap();
        open(&mut app);
        app
    }
    #[test]
    fn print_options_forward_the_draft_without_changing_pdf_preferences() {
        let mut app = app();
        let defaults = app.ui.pdf_export.clone();
        let d = app.ui.dialog.as_mut().unwrap();
        for (key, value) in [
            ("range", json!("range")),
            ("pages", json!("1-3")),
            ("copies", json!("2")),
            ("sequence", json!("odd")),
            ("reverseOrder", json!(true)),
            ("scaling", json!("exact")),
            ("duplex", json!("longEdge")),
            ("grayscale", json!(true)),
            ("collate", json!(false)),
            ("bleed", json!(true)),
            ("marksCrop", json!(true)),
            ("marksWeight", json!("0.5 pt")),
            ("marksOffset", json!("8 pt")),
            ("flatten", json!("medium")),
            ("compressImages", json!(true)),
        ] {
            d.fields.insert(key.into(), value);
        }
        let mut p = params(d).unwrap();
        assert_eq!(p["marks"], json!({"crop":true,"bleed":false,"pageInfo":false,"weight":0.5,"offset":8.0}));
        assert_eq!(p["copies"], 2);
        assert_eq!(p["pages"], "1-3");
        assert_eq!(p["scaling"], "exact");
        assert_eq!(p["duplex"], "longEdge");
        assert_eq!(p["collate"], false);
        assert_eq!(p["grayscale"], true);
        p["dryRun"] = json!(true);
        let r = app.run("file.print", p).unwrap();
        assert_eq!(r["pages"], 2);
        assert_eq!(app.ui.pdf_export, defaults);
    }
    #[test]
    fn invalid_draft_or_changed_source_retains_print_options_without_spooling() {
        for (key, value) in [("copies", json!("1.5")), ("copies", json!("1000")), ("marksWeight", json!("abc")), ("marksOffset", json!("-1 pt"))] {
            let mut app = app();
            app.ui.dialog.as_mut().unwrap().fields.insert(key.into(), value.clone());
            assert!(super::super::confirm(&mut app).is_err());
            let d = app.ui.dialog.as_ref().unwrap();
            assert_eq!(d.fields[key], value);
            assert!(!d.s("status").is_empty());
        }
        let mut app = app();
        app.run("file.new", json!({})).unwrap();
        assert!(super::super::confirm(&mut app).unwrap_err().contains("original document"));
        assert!(app.ui.dialog.is_some());
    }
    #[test]
    fn explicit_non_string_flatteners_survive_and_empty_choices_use_defaults() {
        let mut app = app();
        for flatten in [json!(150), json!(true), json!(false)] {
            let d = app.ui.dialog.as_mut().unwrap();
            d.fields.insert("flatten".into(), flatten.clone());
            d.fields.insert("standard".into(), Value::Null);
            d.fields.insert("sequence".into(), json!(""));
            let mut p = params(d).unwrap();
            assert_eq!(p["flatten"], flatten);
            assert_eq!(p["standard"], "none");
            assert_eq!(p["sequence"], "all");
            p["dryRun"] = json!(true);
            app.run("file.print", p).unwrap();
        }
    }
    #[test]
    fn legacy_marks_expand_and_can_be_unchecked_in_the_real_form() {
        use egui_kittest::kittest::Queryable;
        let mut app = app();
        app.ui.dialog.as_mut().unwrap().fields.insert("marks".into(), json!(true));
        assert_eq!(params(app.ui.dialog.as_ref().unwrap()).unwrap()["marks"]["crop"], true);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut DesignApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.input_mut().max_texture_side = Some(8192);
        h.run_steps(6);
        assert!(!h.state().ui.dialog.as_ref().unwrap().b("marks"));
        for label in ["Crop Marks", "Bleed Marks", "Page Information"] {
            h.get_by_label(label).click();
            h.run_steps(3);
        }
        let p = params(h.state().ui.dialog.as_ref().unwrap()).unwrap();
        assert_eq!(p["marks"]["crop"], false);
        assert_eq!(p["marks"]["bleed"], false);
        assert_eq!(p["marks"]["pageInfo"], false);
        h.get_by_label("Cancel").click();
        h.run_steps(3);
        assert!(h.state().ui.dialog.is_none());
    }
}
