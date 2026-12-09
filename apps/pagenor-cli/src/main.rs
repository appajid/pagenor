//! Headless Pagenor.
//!
//! ```text
//! pagenor-cli run [--in FILE.pgnr|FILE.idml | --sample] [--cmd ID[=JSON]]... [--page N] [--scale S] [--pdf-options JSON] [--export OUT.png|.jpg|.pdf|.pgnr|.idml|.epub|.pptx|.html|.rtf|.txt] [--all-pages DIR]
//! Export options --page, --scale and --pdf-options apply to the exports that follow them.
//! pagenor-cli commands [FILTER] [--json]   # list commands (JSON), optionally only ids/labels/menus containing FILTER
//! pagenor-cli describe ID          # one command: label, menu, shortcut, parameters
//! pagenor-cli script [FILE|-] [--in FILE | --sample] [--connect PORT] [--save OUT] [--export OUT] [--keep-going]
//!                                      # run a command script (crates/engine/src/script.rs): `$N.path` references
//! pagenor-cli app [--port PORT] COMMAND [JSON]   # run a command in the running app (pagenor --control PORT)
//! pagenor-cli app [--port PORT] --method METHOD [JSON]   # any control-channel method (ui.screenshot, ui.render, …)
//! pagenor-cli mcp [--connect PORT] [--sample]  # MCP server over stdio (docs/mcp.md)
//! pagenor-cli perf [--pages N] [--frames N] [--chars N] [--images N] [--runs N] [--strict]  # budgets on a synthetic stress document
//! pagenor-cli bench FILE [--runs N]  # the same measurements on one document
//! pagenor-cli validate-pdf FILE.pdf    # built-in PDF/X-4 checks
//! pagenor-cli links                   # Discord, website, app page and GitHub links
//! pagenor-cli --version               # print the version
//! ```
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
use std::process::ExitCode;

/// `println!` that ends the program quietly when stdout is closed (`pagenor-cli commands |
/// head`) instead of panicking with "failed printing to stdout: Broken pipe (os error 32)".
macro_rules! outln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        if let Err(e) = writeln!(std::io::stdout(), $($arg)*) {
            $crate::stdout_failed(e);
        }
    }};
}

mod perf;

use pagenor_engine::Session;
use serde_json::{Value, json};

/// Usage for explicit help and invalid commands.
const USAGE: &str = "usage: pagenor-cli run [--in FILE | --sample] [--cmd ID[=JSON]]... [--page N] [--scale S] [--pdf-options JSON] [--export OUT] [--all-pages DIR]\n       pagenor-cli commands [FILTER] [--json]\n       pagenor-cli describe COMMAND\n       pagenor-cli script [FILE|-] [--in FILE | --sample] [--connect PORT] [--save OUT] [--export OUT] [--keep-going]\n       pagenor-cli app [--port PORT] COMMAND [JSON] | --method METHOD [JSON]\n       pagenor-cli mcp [--connect PORT] [--sample]\n       pagenor-cli perf [--pages N] [--runs N] [--strict]\n       pagenor-cli bench FILE [--runs N]\n       pagenor-cli validate-pdf FILE.pdf\n       pagenor-cli links\n       pagenor-cli --version";

fn usage_footer() -> String {
    format!("\nProject: {}  ·  Issues: {}", pagenor_engine::links::GITHUB, pagenor_engine::links::ISSUES)
}

/// stdout went away. A reader that stopped early (a closed pipe) ends the program quietly, as
/// ripgrep does; any other write error is reported.
fn stdout_failed(e: std::io::Error) -> ! {
    if e.kind() == std::io::ErrorKind::BrokenPipe {
        std::process::exit(0);
    }
    eprintln!("pagenor-cli: can't write to stdout: {e}");
    std::process::exit(1);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version" | "-V" | "version") => {
            outln!("pagenor-cli {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("run") => report(run(&args[1..])),
        Some("commands") => report(commands(&args[1..])),
        Some("describe") => report(describe(args.get(1).map(String::as_str))),
        Some("script") => report(script(&args[1..])),
        Some("app") => report(app(&args[1..])),
        Some("mcp") => report(mcp(&args[1..])),
        Some("perf") => report(perf::perf(&args[1..])),
        Some("bench") => report(perf::bench(&args[1..])),
        Some("validate-pdf") => report(validate_pdf(&args[1..])),
        Some("links") => {
            use pagenor_engine::links::*;
            outln!("Project   {GITHUB}\nIssues    {ISSUES}");
            ExitCode::SUCCESS
        }
        Some("--help" | "-h" | "help") => {
            outln!("{USAGE}");
            outln!("{}", usage_footer());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            eprintln!("{}", usage_footer());
            ExitCode::FAILURE
        }
    }
}

/// `commands [FILTER] [--json]`: the catalogue as JSON, optionally only the entries whose JSON
/// contains FILTER (case-insensitive).
///
/// The output is always JSON. `--json` is accepted because the other Craft CLIs list their
/// catalogue as JSON with it; before, it was taken as a FILTER no command contains, so it printed
/// `[]` and succeeded. Any other option is an error, not an empty list.
fn commands(args: &[String]) -> Result<(), String> {
    let mut filter: Option<String> = None;
    for arg in args {
        match arg.as_str() {
            "--json" => {}
            other if other.starts_with('-') => return Err(format!("unknown option {other}")),
            other => {
                // The first one is the FILTER, as before.
                if filter.is_none() {
                    filter = Some(other.to_lowercase());
                }
            }
        }
    }
    let s = Session::new();
    let list: Vec<Value> = serde_json::to_value(s.commands())
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|c| filter.as_ref().is_none_or(|f| c.to_string().to_lowercase().contains(f.as_str())))
        .collect();
    outln!("{}", serde_json::to_string_pretty(&list).unwrap_or_default());
    Ok(())
}

fn report(r: Result<(), String>) -> ExitCode {
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pagenor-cli: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Expose the exporter-owned PDF/X checks without treating an arbitrary PDF as certified.
fn validate_pdf(args: &[String]) -> Result<(), String> {
    use std::io::Read;
    const LIMIT: u64 = 256 << 20;
    let [path] = args else { return Err("usage: pagenor-cli validate-pdf FILE.pdf".into()) };
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).map_err(|e| format!("{path}: {e}"))?;
    if bytes.len() as u64 > LIMIT {
        return Err(format!("{path}: PDF exceeds the 256 MiB validation limit"));
    }
    let issues = pagenor_pdf::check_pdfx4(&bytes);
    let valid = issues.is_empty();
    let report = json!({"path": path, "standard": "PDF/X-4", "valid": valid, "issues": issues});
    outln!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    if valid { Ok(()) } else { Err(format!("{path} failed the built-in PDF/X-4 checks")) }
}

/// `mcp` (headless, in-process engine) or `mcp --connect PORT|HOST:PORT` (drive a running app
/// started with `pagenor --control PORT`; both processes need `PAGENOR_CONTROL_TOKEN`). JSON-RPC on stdin/stdout; logs on stderr.
fn mcp(args: &[String]) -> Result<(), String> {
    use pagenor_mcp::{Backend, Headless, Remote, Server, control_addr};
    let mut connect: Option<String> = None;
    let mut sample = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--connect" => connect = Some(it.next().cloned().ok_or("--connect needs a port or host:port")?),
            "--sample" => sample = true,
            other => return Err(format!("unknown mcp option `{other}` (usage: pagenor-cli mcp [--connect PORT] [--sample])")),
        }
    }
    let backend: Box<dyn Backend> = match connect {
        Some(c) => {
            let addr = control_addr(&c);
            Box::new(
                Remote::connect(&addr)
                    .map_err(|e| format!("cannot connect to the Pagenor app at {addr}: {e} (start it with `pagenor --control PORT`)"))?,
            )
        }
        None => {
            let mut h = Headless::with_document();
            if sample {
                h.session.execute("file.newSample", &json!({})).map_err(|e| e.to_string())?;
            }
            Box::new(h)
        }
    };
    eprintln!("pagenor-cli: MCP server on stdio ({})", backend.describe());
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    Server::new(backend).serve(stdin.lock(), stdout.lock()).map_err(|e| e.to_string())
}

/// The first `--page`, `--scale` or `--pdf-options` with no `--export` or `--all-pages` after it.
/// They apply to the exports that follow them, so one after the last export would do nothing.
fn option_after_last_export(args: &[String]) -> Option<&str> {
    let mut unused = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--page" | "--scale" | "--pdf-options" => {
                unused = unused.or(Some(a.as_str()));
                it.next();
            }
            "--export" | "--all-pages" => {
                unused = None;
                it.next();
            }
            "--in" | "--cmd" => {
                it.next();
            }
            _ => {}
        }
    }
    unused
}

/// What `--export OUT` writes. The extension of `OUT` picks it, in any case.
enum Export {
    /// A page as PNG or JPEG.
    Image,
    Pdf,
    /// The document itself.
    Document,
    /// What this command writes to a `path`.
    Command(&'static str),
}

impl Export {
    /// A name with another extension is an error: it used to get a PNG of the page. One with no
    /// extension still does (`--export /dev/stdout`).
    fn of(out: &str) -> Result<Self, String> {
        let ext = std::path::Path::new(out).extension().and_then(|e| e.to_str()).map(str::to_lowercase);
        Ok(match ext.as_deref() {
            None | Some("png" | "jpg" | "jpeg") => Export::Image,
            Some("pdf") => Export::Pdf,
            Some("pgnr" | "pagenor") => Export::Document,
            Some("idml") => Export::Command("file.exportIdml"),
            Some("pptx") => Export::Command("file.exportPptx"),
            Some("epub") => Export::Command("file.exportEpub"),
            Some("html" | "htm") => Export::Command("file.exportHtml"),
            // The story being edited or of the selected frame.
            Some("rtf" | "txt") => Export::Command("file.exportText"),
            Some(_) => return Err(format!("--export {out}: unknown file type (.png, .jpg, .pdf, .pgnr, .idml, .epub, .html, .rtf, .txt)")),
        })
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let mut checked = args.iter();
    while let Some(option) = checked.next() {
        match option.as_str() {
            "--sample" => {}
            "--in" | "--cmd" | "--page" | "--scale" | "--pdf-options" | "--export" | "--all-pages" => {
                checked.next().ok_or_else(|| format!("{option} needs a value"))?;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    if let Some(opt) = option_after_last_export(args) {
        return Err(format!(
            "{opt} has no --export or --all-pages after it; options apply to the exports that follow them, so put it before its --export"
        ));
    }
    for pair in args.windows(2) {
        if pair[0] == "--export" {
            Export::of(&pair[1])?;
        }
    }
    let mut s = Session::new();
    let mut page = 0usize;
    let mut scale = 1.0f64;
    let mut it = args.iter();
    let mut opened = false;
    let mut pdf_opts = json!({});
    // Earlier --cmd results, for `$N.path` references.
    let mut results: Vec<Value> = Vec::new();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--in" => {
                let p = val()?;
                let report = s.execute("file.open", &json!({"path": p})).map_err(|e| e.to_string())?;
                for warning in report["warnings"].as_array().into_iter().flatten() {
                    if let Some(warning) = warning.as_str() {
                        eprintln!("warning: {warning}");
                    }
                }
                opened = true;
            }
            "--sample" => {
                s.execute("file.newSample", &json!({})).map_err(|e| e.to_string())?;
                opened = true;
            }
            "--cmd" => {
                if !opened {
                    s.execute("file.new", &json!({})).map_err(|e| e.to_string())?;
                    opened = true;
                }
                let c = val()?;
                let (id, p) = c.split_once('=').unwrap_or((&c, "{}"));
                let p: Value = serde_json::from_str(p).map_err(|e| format!("--cmd {id}: {e}"))?;
                let p = pagenor_engine::script::resolve(&p, &results).map_err(|e| format!("--cmd {id}: {e}"))?;
                let r = s.execute(id, &p).map_err(|e| e.to_string())?;
                results.push(r.clone());
                if !r.is_null() {
                    outln!("{}", serde_json::to_string(&r).unwrap_or_default());
                }
            }
            "--page" => page = val()?.parse().map_err(|_| "bad --page")?,
            "--scale" => {
                // 0, a negative value and NaN made a 1×1 image; infinity, "no such page".
                scale = val()?.parse().ok().filter(|s: &f64| s.is_finite() && *s > 0.0).ok_or("bad --scale: expected a positive number")?;
            }
            "--pdf-options" => {
                pdf_opts = serde_json::from_str(&val()?).map_err(|e| format!("--pdf-options: {e}"))?;
                if !pdf_opts.is_object() {
                    return Err("--pdf-options: expected a JSON object".into());
                }
            }
            "--export" => {
                let out = val()?;
                match Export::of(&out)? {
                    Export::Image => export(&mut s, &out, page, scale)?,
                    Export::Pdf => {
                        let mut p = pdf_opts.clone();
                        p["path"] = json!(out);
                        let r = s.execute("file.exportPdf", &p).map_err(|e| e.to_string())?;
                        eprintln!("wrote {out} ({} pages, {} bytes)", r["pages"], r["bytes"]);
                        for w in r["warnings"].as_array().into_iter().flatten() {
                            eprintln!("warning: {}", w.as_str().unwrap_or_default());
                        }
                    }
                    Export::Document => {
                        s.execute("file.saveACopy", &json!({"path": out})).map_err(|e| e.to_string())?;
                        eprintln!("saved {out}");
                    }
                    Export::Command(cmd) => {
                        let r = s.execute(cmd, &json!({"path": out})).map_err(|e| e.to_string())?;
                        eprintln!("wrote {out} ({} bytes)", r["bytes"]);
                        for w in r["warnings"].as_array().into_iter().flatten() {
                            eprintln!("warning: {}", w.as_str().unwrap_or_default());
                        }
                    }
                }
            }
            "--all-pages" => {
                let dir = val()?;
                let n = s.doc().map_err(|e| e.to_string())?.doc.page_count();
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                for p in 0..n {
                    export(&mut s, &format!("{dir}/page-{:03}.png", p + 1), p, scale)?;
                }
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok(())
}

fn export(s: &mut Session, out: &str, page: usize, scale: f64) -> Result<(), String> {
    let st = s.doc().map_err(|e| e.to_string())?;
    let mut r = pagenor_render::Renderer::new();
    let t = std::time::Instant::now();
    let img = r
        .render_page(&st.doc, &s.cache, page, scale, true, &pagenor_render::RenderOptions { printing_only: true, ..Default::default() })
        .ok_or("no such page")?;
    let lower = out.to_ascii_lowercase();
    let bytes = if lower.ends_with(".jpg") || lower.ends_with(".jpeg") { img.to_jpeg(90) } else { img.to_png() };
    pagenor_engine::write_atomic(std::path::Path::new(out), &bytes).map_err(|e| format!("{out}: {e}"))?;
    eprintln!("wrote {out} ({}×{}, {:.1} ms, {} glyphs)", img.width, img.height, t.elapsed().as_secs_f64() * 1000.0, r.stats.glyphs);
    Ok(())
}

/// `describe ID`: one command's documentation.
fn describe(id: Option<&str>) -> Result<(), String> {
    let id = id.ok_or("usage: pagenor-cli describe COMMAND")?;
    let s = Session::new();
    let all = serde_json::to_value(s.commands()).map_err(|e| e.to_string())?;
    let c = all.as_array().and_then(|a| a.iter().find(|c| c["id"] == id)).ok_or_else(|| {
        let near: Vec<String> = all
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["id"].as_str())
            .filter(|c| c.split('.').next() == id.split('.').next())
            .map(str::to_string)
            .collect();
        format!("no command `{id}`{}", if near.is_empty() { String::new() } else { format!(" (similar: {})", near.join(", ")) })
    })?;
    // Enablement depends on a live document and selection: not meaningful here.
    let mut c = c.clone();
    if let Some(o) = c.as_object_mut() {
        o.remove("enabled");
        o.remove("disabled_reason");
    }
    outln!("{}", serde_json::to_string_pretty(&c).unwrap_or_default());
    Ok(())
}

/// `script`: run a command script headless (or in the running app with `--connect`).
fn script(args: &[String]) -> Result<(), String> {
    use pagenor_mcp::{Backend, Headless, Remote, control_addr};
    let mut file: Option<String> = None;
    let mut setup: Vec<(String, Value)> = Vec::new();
    let mut connect: Option<String> = None;
    let mut save: Option<String> = None;
    let mut export: Vec<(Export, String)> = Vec::new();
    let mut keep_going = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--in" => {
                let p = val()?;
                let cmd = if p.to_lowercase().ends_with(".idml") { "file.openIdml" } else { "file.open" };
                setup.push((cmd.into(), json!({"path": p})));
            }
            "--sample" => setup.push(("file.newSample".into(), json!({}))),
            "--connect" => connect = Some(val()?),
            "--save" => save = Some(val()?),
            "--export" => {
                let out = val()?;
                export.push((Export::of(&out)?, out));
            }
            "--keep-going" => keep_going = true,
            f if !f.starts_with("--") && file.is_none() => file = Some(f.to_string()),
            other => return Err(format!("unknown script option `{other}`")),
        }
    }
    let text = match file.as_deref() {
        None | Some("-") => {
            let mut t = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut t).map_err(|e| e.to_string())?;
            t
        }
        Some(f) => std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?,
    };
    let steps = pagenor_engine::script::parse(&text)?;
    let mut backend: Box<dyn Backend> = match &connect {
        Some(c) => {
            let addr = control_addr(c);
            Box::new(
                Remote::connect(&addr)
                    .map_err(|e| format!("cannot connect to the Pagenor app at {addr}: {e} (start it with `pagenor --control PORT`)"))?,
            )
        }
        None => Box::new(Headless::with_document()),
    };
    let b = &mut *backend;
    let exec = |b: &mut dyn Backend, id: &str, p: Value| b.call("engine.execute", json!({"command": id, "params": p}));
    for (c, p) in &setup {
        exec(b, c, p.clone())?;
    }
    let report = if keep_going {
        // Run every step; failures become {"error": …} results.
        let mut results: Vec<Value> = Vec::new();
        let mut failed = None;
        for (i, st) in steps.iter().enumerate() {
            let r = pagenor_engine::script::resolve(&st.params, &results).and_then(|p| exec(b, &st.command, p));
            results.push(r.unwrap_or_else(|e| {
                failed.get_or_insert_with(|| (i, st.command.clone(), e.clone()));
                json!({"error": e, "command": st.command})
            }));
        }
        pagenor_engine::script::Report { results, failed }
    } else {
        pagenor_engine::script::run(&steps, |id, p| exec(b, id, p))
    };
    if report.failed.is_none() {
        if let Some(out) = &save {
            exec(b, "file.saveAs", json!({"path": out}))?;
        }
        for (kind, out) in &export {
            let p = json!({"path": out});
            match kind {
                Export::Image => {
                    b.call("app.export", p)?;
                }
                Export::Pdf => {
                    exec(b, "file.exportPdf", p)?;
                }
                Export::Document => {
                    exec(b, "file.saveACopy", p)?;
                }
                Export::Command(cmd) => {
                    exec(b, cmd, p)?;
                }
            }
        }
    }
    outln!("{}", serde_json::to_string_pretty(&report.to_json()).unwrap_or_default());
    match report.failed {
        Some((i, c, e)) => Err(format!("step {i} ({c}) failed: {e}")),
        None => Ok(()),
    }
}

/// `app`: one command or control-channel method in the running app.
fn app(args: &[String]) -> Result<(), String> {
    use pagenor_mcp::{Backend, Remote, control_addr};
    let mut port = "7979".to_string();
    let mut method: Option<String> = None;
    let mut rest: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--port" | "--connect" => port = it.next().cloned().ok_or("--port needs a value")?,
            "--method" => method = Some(it.next().cloned().ok_or("--method needs a value")?),
            _ => rest.push(a.clone()),
        }
    }
    let addr = control_addr(&port);
    let mut r =
        Remote::connect(&addr).map_err(|e| format!("cannot connect to the Pagenor app at {addr}: {e} (start it with `pagenor --control {port}`)"))?;
    let json_arg =
        |s: Option<&String>| -> Result<Value, String> { s.map_or(Ok(json!({})), |t| serde_json::from_str(t).map_err(|e| format!("bad JSON: {e}"))) };
    let out = match method {
        Some(m) => r.call(&m, json_arg(rest.first())?)?,
        None => {
            let cmd = rest.first().ok_or("usage: pagenor-cli app [--port PORT] COMMAND [JSON]")?;
            r.call("engine.execute", json!({"command": cmd, "params": json_arg(rest.get(1))?}))?
        }
    };
    outln!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    Ok(())
}
