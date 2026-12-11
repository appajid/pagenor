//! File › Print: the pages go to a printer through the system print spooler (craft-print), as PDF.

use serde_json::{Value, json};

use super::str_param;
use super::{CommandSpec, bad, cmd, has_doc};
use crate::{Result, Session};

const MAX_DRIVER_OPTIONS: usize = 400;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "file.printers", "Printers", [], None, "{} → {printers: [names], default, details: [{name, default, twoSided?: bool}]}", super::always, |_, _| Ok(printers())),
        cmd!(query "file.printerOptions", "Printer Options", [], None,
            "{printer: name} → {printer, options: [{key, label, group, default, choices: [{value, label}]}]} (CUPS driver options; empty on other platforms)", super::always, printer_options),
        cmd!(
            noundo "file.print",
            "Print…",
            ["File"],
            Some("Cmd+P"),
            "{printer?, copies?: 1, collate?: true, duplex?: \"default\"|\"off\"|\"longEdge\"|\"shortEdge\", scaling?: \"shrinkToFit\"|\"exact\", grayscale?: false, sequence?: \"all\"|\"odd\"|\"even\" (1-based page positions), reverseOrder?: false, driverOptions?: {ppdKey: value} (CUPS only, max 400), pages?: \"1-3,5\", spreads?, marks?, bleed?, standard?, flatten?, compressImages?, dryRun?: bool (preview without printing)} → {printer, copies, pages, command, bytes, warnings}",
            has_doc,
            print
        ),
    ]
}

fn printers() -> Value {
    let printers = craft_print::printers();
    let default = printers.iter().find(|p| p.default).map(|p| p.name.clone());
    let details: Vec<_> = printers.iter().map(|p| json!({"name": p.name, "default": p.default, "twoSided": p.two_sided})).collect();
    let names: Vec<_> = printers.into_iter().map(|p| p.name).collect();
    json!({"printers": names, "default": default, "details": details})
}

fn printer_options(_s: &mut Session, p: &Value) -> Result<Value> {
    let printer = str_param(p, "printer")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("file.printerOptions", "`printer` must be a non-empty printer name"))?;
    let options: Vec<Value> = craft_print::printer_options(printer)
        .into_iter()
        .map(|opt| {
            let choices: Vec<Value> = opt.choices.into_iter().map(|(value, label)| json!({"value": value, "label": label})).collect();
            json!({
                "key": opt.key,
                "label": opt.label,
                "group": opt.group,
                "default": opt.default,
                "choices": choices,
            })
        })
        .collect();
    Ok(json!({"printer": printer, "options": options}))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageSequence {
    All,
    Odd,
    Even,
}

impl PageSequence {
    fn matches(self, zero_based_page: usize) -> bool {
        match self {
            Self::All => true,
            Self::Odd => zero_based_page.is_multiple_of(2),
            Self::Even => !zero_based_page.is_multiple_of(2),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Odd => "odd",
            Self::Even => "even",
        }
    }
}

pub(super) struct PageOrder {
    sequence: PageSequence,
    reverse_order: bool,
}

fn bool_opt(p: &Value, key: &str, default: bool) -> Result<bool> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(bad("file.print", format!("`{key}` must be a boolean"))),
    }
}

/// Validates a CUPS PPD option through `craft-print`'s own `lp_args` filter so the keyword
/// grammar stays in one place (`craft-print`'s `is_ppd_keyword` is private).
fn craft_print_accepts_driver_option(base_args: &[String], key: &str, value: &str) -> bool {
    let probe = craft_print::Job { options: vec![(key.to_string(), value.to_string())], ..craft_print::Job::default() };
    let expected = format!("{key}={value}");
    let base_count = base_args.iter().filter(|arg| *arg == &expected).count();
    let probe_count = craft_print::lp_args(&probe).into_iter().filter(|arg| arg == &expected).count();
    probe_count > base_count
}

impl PageOrder {
    pub(super) fn parse(p: &Value) -> Result<Self> {
        let sequence = match p.get("sequence") {
            None | Some(Value::Null) => PageSequence::All,
            Some(Value::String(s)) => match s.as_str() {
                "all" => PageSequence::All,
                "odd" => PageSequence::Odd,
                "even" => PageSequence::Even,
                _ => return Err(bad("file.print", format!("unknown `sequence` `{s}` (all, odd, even)"))),
            },
            Some(_) => return Err(bad("file.print", "`sequence` must be a string (all, odd, even)")),
        };
        let reverse_order = bool_opt(p, "reverseOrder", false)?;
        Ok(Self { sequence, reverse_order })
    }

    pub(super) fn apply(&self, base: Option<&[usize]>, page_count: usize) -> Result<Option<Vec<usize>>> {
        if base.is_none() && self.sequence == PageSequence::All && !self.reverse_order {
            return Ok(None);
        }
        let mut pages: Vec<usize> = match base {
            Some(list) => list.iter().copied().filter(|&p| self.sequence.matches(p)).collect(),
            None => (0..page_count).filter(|&p| self.sequence.matches(p)).collect(),
        };
        if pages.is_empty() {
            return Err(bad("file.print", format!("no pages match `sequence` \"{}\"", self.sequence.label())));
        }
        if self.reverse_order {
            pages.reverse();
        }
        Ok(Some(pages))
    }
}

fn build_job(p: &Value, title: String, backend: Option<craft_print::Backend>) -> Result<craft_print::Job> {
    let copies = match p.get("copies") {
        None | Some(Value::Null) => 1,
        Some(v) => {
            v.as_u64().filter(|n| (1..=999).contains(n)).ok_or_else(|| bad("file.print", "`copies` must be a whole number between 1 and 999"))? as u32
        }
    };
    let collate = bool_opt(p, "collate", true)?;
    let duplex = match p.get("duplex") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => match s.as_str() {
            "default" => None,
            "off" => Some(craft_print::Duplex::Off),
            "longEdge" => Some(craft_print::Duplex::LongEdge),
            "shortEdge" => Some(craft_print::Duplex::ShortEdge),
            _ => return Err(bad("file.print", format!("unknown `duplex` `{s}` (default, off, longEdge, shortEdge)"))),
        },
        Some(_) => return Err(bad("file.print", "`duplex` must be a string (default, off, longEdge, shortEdge)")),
    };
    let scaling = match p.get("scaling") {
        None | Some(Value::Null) => craft_print::Scaling::ShrinkToFit,
        Some(Value::String(s)) => match s.as_str() {
            "shrinkToFit" => craft_print::Scaling::ShrinkToFit,
            "exact" => craft_print::Scaling::Exact,
            _ => return Err(bad("file.print", format!("unknown `scaling` `{s}` (shrinkToFit, exact)"))),
        },
        Some(_) => return Err(bad("file.print", "`scaling` must be a string (shrinkToFit, exact)")),
    };
    let grayscale = bool_opt(p, "grayscale", false)?;
    let options = match p.get("driverOptions") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Object(map)) => {
            if map.len() > MAX_DRIVER_OPTIONS {
                return Err(bad("file.print", format!("too many `driverOptions` (max {MAX_DRIVER_OPTIONS})")));
            }
            if !map.is_empty() && backend != Some(craft_print::Backend::Cups) {
                return Err(bad("file.print", "`driverOptions` (CUPS PPD options) is only supported on CUPS backends"));
            }
            let base_args = if map.is_empty() { Vec::new() } else { craft_print::lp_args(&craft_print::Job::default()) };
            let mut opts: Vec<(String, String)> = Vec::with_capacity(map.len());
            for (key, value) in map {
                let Some(val) = value.as_str() else {
                    return Err(bad("file.print", format!("`driverOptions.{key}` must be a string")));
                };
                if craft_print::HANDLED_OPTIONS.iter().any(|h| h.eq_ignore_ascii_case(key)) {
                    return Err(bad("file.print", format!("`driverOptions` cannot set `{key}` (use the dedicated print option instead)")));
                }
                if opts.iter().any(|(seen, _)| seen.eq_ignore_ascii_case(key)) {
                    return Err(bad("file.print", format!("duplicate `driverOptions` key `{key}`")));
                }
                if !craft_print_accepts_driver_option(&base_args, key, val) {
                    return Err(bad("file.print", format!("invalid PPD option `{key}={val}`")));
                }
                opts.push((key.clone(), val.to_string()));
            }
            opts
        }
        Some(_) => return Err(bad("file.print", "`driverOptions` must be an object of PPD keyword strings")),
    };
    Ok(craft_print::Job { printer: str_param(p, "printer").map(str::to_string), copies, collate, duplex, scaling, grayscale, title, options })
}

fn print(s: &mut Session, p: &Value) -> Result<Value> {
    #[cfg(target_arch = "wasm32")]
    {
        let page_count = s.doc()?.doc.page_count();
        let opts = super::export::options(p, page_count)?;
        PageOrder::parse(p)?.apply(opts.pages.as_deref(), page_count)?;
        build_job(p, String::new(), craft_print::backend())?;
        Err(bad("file.print", "printing isn't available on the web: export a PDF and print it"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    print_with(s, p, craft_print::submit)
}

#[cfg(not(target_arch = "wasm32"))]
fn print_with(
    s: &mut Session,
    p: &Value,
    submit: impl FnOnce(&[u8], &craft_print::Job) -> std::result::Result<String, craft_print::Error>,
) -> Result<Value> {
    print_with_backend(s, p, craft_print::backend(), submit)
}

#[cfg(not(target_arch = "wasm32"))]
fn print_with_backend(
    s: &mut Session,
    p: &Value,
    backend: Option<craft_print::Backend>,
    submit: impl FnOnce(&[u8], &craft_print::Job) -> std::result::Result<String, craft_print::Error>,
) -> Result<Value> {
    let d = &s.doc()?.doc;
    let page_count = d.page_count();
    let opts = super::export::options(p, page_count)?;
    let job = build_job(p, d.title.clone(), backend)?;
    let ordered = PageOrder::parse(p)?.apply(opts.pages.as_deref(), page_count)?;
    let mut params = p.clone();
    if let Some(pages) = ordered {
        params["pages"] = json!(pages.iter().map(|page| page.saturating_add(1)).collect::<Vec<_>>());
    }
    let dry = bool_opt(p, "dryRun", false)?;
    let command = craft_print::command_preview(&job).map_err(|e| bad("file.print", e.to_string()))?;
    // Use the same settings, warnings and transformed artwork as PDF export. It only
    // returns bytes; a stray path in print parameters cannot write an unrelated file.
    let report = super::export::pdf_export_report(s, &params, &mut |_| true)?;
    let out = json!({"printer": job.printer, "copies": job.copies, "pages": report.pages, "command": command, "bytes": report.bytes.len(), "warnings": report.warnings});
    if !dry {
        submit(&report.bytes, &job).map_err(|e| bad("file.print", e.to_string()))?;
    }
    Ok(out)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn print_builds_the_spool_command() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 4})).unwrap();
        let r = s.execute("file.print", &json!({"printer": "Office", "copies": 2, "pages": "2-3", "dryRun": true})).unwrap();
        assert_eq!(r["pages"], 2);
        let command: Vec<&str> = r["command"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        if craft_print::backend() == Some(craft_print::Backend::Cups) {
            assert_eq!(&command[..5], ["lp", "-d", "Office", "-n", "2"]);
            assert!(command.contains(&"print-scaling=auto-fit"));
            assert!(!command.iter().any(|a| a.starts_with("sides=")));
        } else {
            assert_eq!(command[0], "powershell");
        }
        assert!(r["bytes"].as_u64().unwrap() > 500);
        assert!(s.execute("file.print", &json!({"pages": "9", "dryRun": true})).is_err());
        assert!(s.execute("file.printers", &json!({})).unwrap()["printers"].is_array());
    }

    #[test]
    fn print_exact_size_and_invalid_scaling_are_explicit() {
        let mut s = Session::new();
        s.execute("file.new", &json!({})).unwrap();
        print_with(&mut s, &json!({"scaling": "exact"}), |_, job| {
            assert_eq!(job.scaling, craft_print::Scaling::Exact);
            assert_eq!(job.duplex, None);
            Ok("synthetic exact-size job".into())
        })
        .unwrap();
        let mut submitted = false;
        assert!(
            print_with(&mut s, &json!({"scaling": "invalid"}), |_, _| {
                submitted = true;
                Ok(String::new())
            })
            .is_err()
        );
        assert!(!submitted);
    }

    #[test]
    fn print_submits_the_selected_export_and_reports_refusal() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages": 4})).unwrap();
        let params = json!({"printer": "Office (east)", "copies": 2, "pages": "2-3", "marks": true, "bleed": true});
        let expected = {
            let d = &s.doc().unwrap().doc;
            let options = super::super::export::options(&params, d.page_count()).unwrap();
            pagenor_pdf::export_pdf(&super::super::interchange::with_pdf_boxes(d), &s.cache, &options).unwrap()
        };
        let r = print_with(&mut s, &params, |pdf, job| {
            // The production export options and full bytes reach the shared spooler boundary.
            assert_eq!(pdf, expected);
            assert!(pdf.starts_with(b"%PDF-"));
            assert_eq!(job.printer.as_deref(), Some("Office (east)"));
            assert_eq!(job.copies, 2);
            assert_eq!(job.duplex, None);
            assert_eq!(job.scaling, craft_print::Scaling::ShrinkToFit);
            assert!(!job.title.is_empty());
            Ok("request id is Office-1".into())
        })
        .unwrap();
        assert_eq!(r["pages"], 2);
        let refusal = print_with(&mut s, &params, |_, _| Err(craft_print::Error::Spool("printer offline".into()))).unwrap_err();
        assert!(refusal.to_string().contains("printer offline"));
        print_with(&mut s, &json!({"dryRun": true}), |_, _| panic!("dry runs must not spool")).unwrap();
        assert!(print_with(&mut s, &json!({"pages": "9"}), |_, _| panic!("invalid ranges must not spool")).is_err());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod upstream_options_tests {
    use super::*;
    #[allow(clippy::unwrap_used)]
    fn session() -> Session {
        let mut s = Session::new();
        s.execute("file.new", &json!({"pages":5,"width":200,"height":200,"facingPages":false})).unwrap();
        s
    }
    #[test]
    fn job_options_reach_submit_and_source_stays_unchanged() {
        let mut s = session();
        let doc = s.doc().unwrap().doc.clone();
        let result=print_with_backend(&mut s,&json!({"copies":3,"collate":false,"duplex":"shortEdge","scaling":"exact","grayscale":true,"driverOptions":{"InputSlot":"Tray2"},"pages":"1-3","sequence":"odd","reverseOrder":true}),Some(craft_print::Backend::Cups),|pdf,job|{
            assert_eq!(job.copies,3);assert!(!job.collate);assert!(job.grayscale);
            assert_eq!(job.duplex,Some(craft_print::Duplex::ShortEdge));assert_eq!(job.scaling,craft_print::Scaling::Exact);
            assert_eq!(job.options,vec![("InputSlot".into(),"Tray2".into())]);assert_eq!(pagenor_render::pdf_page_count(pdf),Some(2));Ok("mock job".into())
        }).unwrap();
        assert_eq!(result["pages"], 2);
        assert!(result["warnings"].is_array());
        assert!(std::sync::Arc::ptr_eq(&doc, &s.doc().unwrap().doc));
        assert_eq!(build_job(&json!({}), "Default".into(), None).unwrap().duplex, None);
    }
    #[test]
    fn invalid_job_options_are_refused_before_export_or_submit() {
        let mut s = session();
        let too_many: serde_json::Map<String, Value> = (0..=400).map(|i| (format!("Option{i}"), json!("Value"))).collect();
        for p in [
            json!({"copies":0}),
            json!({"copies":1.5}),
            json!({"copies":1000}),
            json!({"copies":"two"}),
            json!({"collate":"yes"}),
            json!({"grayscale":1}),
            json!({"reverseOrder":1}),
            json!({"dryRun":"yes"}),
            json!({"duplex":"bad"}),
            json!({"sequence":"bad"}),
            json!({"scaling":false}),
            json!({"driverOptions":[]}),
            json!({"driverOptions":{"DuPlEx":"Off"}}),
            json!({"driverOptions":{"InputSlot":"Tray 2"}}),
            json!({"driverOptions":{"InputSlot":"Tray2","inputslot":"Tray3"}}),
            json!({"driverOptions":{"InputSlot":true}}),
            json!({"driverOptions":too_many}),
        ] {
            let result = print_with_backend(&mut s, &p, Some(craft_print::Backend::Cups), |_, _| panic!("invalid input cannot spool"));
            assert!(result.is_err(), "{p}: {result:?}");
        }
        assert!(build_job(&json!({"driverOptions":{"InputSlot":"Tray2"}}), "".into(), Some(craft_print::Backend::WindowsPdf)).is_err());
        assert!(build_job(&json!({"driverOptions":{"InputSlot":"Tray2"}}), "".into(), None).is_err());
        let allowed: serde_json::Map<String, Value> = (0..400).map(|i| (format!("Option{i}"), json!("Value"))).collect();
        assert_eq!(build_job(&json!({"driverOptions":allowed}), "".into(), Some(craft_print::Backend::Cups)).unwrap().options.len(), 400);
        assert!(s.execute("file.printerOptions", &json!({"printer":" "})).is_err());
    }
    #[test]
    fn odd_even_and_reverse_apply_to_original_page_positions() {
        let mut s = session();
        for (i, height) in [200, 210, 220, 230, 240].into_iter().enumerate() {
            s.execute("layout.pageSize", &json!({"pages":[i+1],"height":height})).unwrap();
        }
        for (p, heights) in
            [(json!({"pages":"2-5","sequence":"odd","reverseOrder":true}), vec![240.0, 220.0]), (json!({"sequence":"even"}), vec![210.0, 230.0])]
        {
            print_with_backend(&mut s, &p, Some(craft_print::Backend::Cups), |pdf, _| {
                assert_eq!(pagenor_render::pdf_page_count(pdf), Some(heights.len()));
                for (i, h) in heights.iter().enumerate() {
                    assert!((pagenor_render::pdf_page_size(pdf, i).unwrap().1 - h).abs() < 0.01);
                }
                Ok("mock".into())
            })
            .unwrap();
        }
        assert!(print_with(&mut s, &json!({"pages":"2","sequence":"odd","dryRun":true}), |_, _| panic!("empty range cannot spool")).is_err());
        let r = print_with(&mut s, &json!({"spreads":true,"dryRun":true}), |_, _| panic!("dry run cannot spool")).unwrap();
        assert_eq!(r["pages"], 5);
    }
    #[test]
    fn print_uses_pdf_report_warnings_and_output_options() {
        let mut s = session();
        s.execute("frame.create", &json!({"rect":[0,0,20,20],"content":"text","text":"Overset text. ".repeat(100)})).unwrap();
        let p = json!({"pages":"1","marks":{"crop":true,"weight":0.5,"offset":8},"bleed":true,"compressImages":true,"flatten":"medium","title":"Print report"});
        let report = super::super::export::pdf_export_report(&s, &p, &mut |_| true).unwrap();
        let out = print_with(&mut s, &p, |pdf, _| {
            assert_eq!(pdf, report.bytes);
            Ok("mock".into())
        })
        .unwrap();
        assert!(!out["warnings"].as_array().unwrap().is_empty());
        assert_eq!(out["warnings"], json!(report.warnings));
        assert_eq!(out["pages"], report.pages);
    }
}
