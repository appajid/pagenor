# Pagenor development phases

P11.92: local adaptation of upstream #4623: deleting a swatch in use keeps the colour. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.91: local adaptation of upstream #2313 / #2314 / #4895 / #5086 / #1104 / #2295 / #2348 / #1161 / #5048 / #4630: copied and moved content keeps its colours, links, ids and text. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.90: local adaptation of upstream #4965: do not overwrite a book changed in another session. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.89: local adaptation of upstream #5057: IDML conditions with spaces in their names stay on their text. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.88: local adaptation of upstream #1935: open documents in which two objects share an id. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.87: local adaptation of upstream #4882: unlinked files with different names stay separate. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.86: local adaptation of upstream #3156: Merge Layers moves grouped and anchored objects too. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.85: local adaptation of upstream #5059: renaming or deleting a condition reaches notes and styles. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.84: local adaptation of upstream #4997 / #5015: keep text beside a table out of its paragraph. [Scope and verification](docs/upstream-adoption-20261228.md).

P11.83: compatible composition-cache release, global layout invalidation, relative package-link and existing-footnote-style fixes from #4152/#4191/#4011/#4004. All seven local gates passed (3,583 native tests, 0 failures, 7 existing skips); 15 focused regressions passed. [Notes](docs/upstream-adoption-20261216.md).

P11.82: Table Options alternating fills and independent image-grid spacing from #4230/#4123. All seven local gates passed (3,568 native tests, 0 failures, 7 existing skips); offscreen UI inspected. [Notes](docs/upstream-adoption-20261216.md). Current Mac session remains open.

P11.81: local UI adaptations from #4181, #4203, #4249 and #4291: per-run leading shortcuts, safe drop-cap defaults in existing controls, and one-time initial Windows/Linux sizing without Mac/browser maximization, plus shared paragraph-direction controls and Unicode mark insertion. [Scope and validation](docs/upstream-adoption-20261216.md). Current Mac session remains untouched.

P11.80: compatible UI controls from #4206, #4185, #4217, #4129, #4192, #4107, #4012 and #4130: measurement input, master-page visibility context, text-frame controls, Pagenor title-bar mark, Flatpak cursor lookup, stable Footnote Options, GREP case defaults and remembered Control panel docking. Scope and validation are maintained in [the December adoption log](docs/upstream-adoption-20261216.md). Local only; current Mac session remains untouched.

P11.79: local adaptation of #4216 adds the configurable Indent to Here shortcut, preserving native text-field focus and the original raw marker. Validation is recorded in [the December adoption log](docs/upstream-adoption-20261216.md). Current Mac session and installed app remain untouched.

P11.78: prepare **0.16.0** Mac/Windows/Linux distribution from the completed
local editor and publishing work, including P11.56–P11.77. The minor application
version identifies this feature group without replacing published 0.15.1 files.
Native format, dependency pins, PageMaker text/font preservation and Rust layering
remain unchanged. Publication is gated on fresh native quality, package and
Windows install/upgrade checks; the owner's current Mac session stays open.
[Release scope and limits](docs/releases/0.16.0.md).

P11.76: local adaptation of upstream #4006: Checked Text Only, RTF, HTML and reflowable EPUB exports retain generated cross-reference text and composed destination page names, continued list numbers and bullets, including original marker font/style. Share bounded destination/label/visible-text metadata through nested table cells; skip merged followers and preserve unrelated legacy private-use characters, Unicode and source formatting. RTF uses a single-pass transient projection and the existing formatter with streamed resolved runs; HTML/EPUB reuse the existing image/media writer and retain language, RTL and export-tag styling. Budget failures propagate before atomic destination writes, without source edits or silent truncation. Share compact metadata counting with semantic cache eligibility so ordinary books stay eligible for reuse. Retain compatibility String APIs and the existing tagged/fixed-layout paths; no format migration, new font assets or font-embedding framework. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.75: local adaptation of upstream #3743: Fit short text in shaped frames using bounded interior band intersections instead of imposing the external-wrap minimum width on the frame itself. Keep external text-wrap sliver and drop-cap rules intact. Build transient closed outlines through the existing bounded geometry helper; excessive or invalid shape complexity yields overset instead of falling back to a bounding rectangle outside the clipping path. No document-format change. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.74: local adaptation of upstream #3740: Continue default list numbering through non-list paragraphs and tables while retaining explicit restarts and named-list scopes. Share paragraph-label and tracked-deletion rules between composition and cross-reference values, skip genuinely empty/deleted paragraphs, and count named table anchors without emitting labels for them. Preserve PDF list structure and visible continued numbers; source text and document format remain unchanged. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.73: local adaptation of upstream #3738: Table cells inherit the actual host frame's page name, section marker, side and absolute page context, with an explicit ComposeOptions page still taking precedence. Re-layout page-dependent cells and repeated headers for each destination fragment while preserving measured row geometry. Keep page-start constraints local to the cell measurement frame and bound nested dependency walks. No source text or table structure changes. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.72: local adaptation of upstream #2715: Resolve IDML symbol-font bullet glyph IDs through the exact original face and verify the chosen scalar by shaping it back to that glyph. Keep inherited and follow-text font/style behavior, existing Unicode bullets and unrelated private-use characters; missing or ambiguous mappings warn and use • in the text font without changing body text. Load adjacent Document Fonts before parsing under a private scope whose guard transfers to the opened document. Bound face lookups, reverse-cmap candidates and secondary style-definition copies; excessive inherited lookup metadata produces an import warning. The shared import resolver is ready for converted metadata; this does not add missing binary INDD bullet-record extraction. No format migration or font assets added. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.71: verified existing coverage for upstream #4015: Verified existing local implementation e504ac9 (P11.25) against upstream #4015. Native ZIP and legacy JSON loading both repair stale frame threads before validation, preserve all unplaced story text, and derive legacy vertical type from the first surviving owned frame. Grouped, parent-page and anchored frame ownership remains covered. Retain the existing implementation; no duplicate production code or format migration. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.70: local adaptation of upstream #4008: Unify normal and primary autoflow progress tracking, stop stalled or alternating layouts, and count continuing table body rows as forward progress. Preserve original blank pages and frames; remove only newly created empty tail content. A bounded private probe distinguishes impossible fitting from a genuinely exhausted page budget; overset source text stays intact. Already-fitting stories skip tail-cleanup composition when no frames or pages were created. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.69: local adaptation of upstream #3959: Reuse page-independent cross-reference compositions and semantic running-header and destination signatures when their resolved values are unchanged. Keep font scope/generation, section, style, wrapping and nested-variable dependencies; bounded semantic analysis falls back to conservative invalidation for excessive input. No document format change. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.77: local adaptation of upstream #4001: Print and PDF export dialogs gain an exported-sheet preview with previous/next navigation, using the same range, spread, marks, conformance and print-order parsing as export. Native rendering runs on one bounded background worker with debounce, cancellation and stale-result checks; document/font snapshots and textures are released when finished or closed. Preserve the selected sheet during font-only refresh. Budget chosen artwork, including PDF content-box measurements, before decoding or rasterizing; excessive previews report an explicit limitation while export stays available. Browser and book previews show an unavailable hint. Preview never writes the requested output path or submits a print job, and keeps existing PDF progress/completion behavior. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.68: local adaptation of upstream #3949: Remember PDF filenames by canonical native source path, with separate open-document identities for unsaved and virtual sources. Resolve identity after successful source I/O, never during painting. First save transfers an unsaved name; Save As creates a distinct identity. Capture identity when asynchronous export starts, including first-save settlement, so late completion belongs to its source. Retain a bounded session-only file-name cache across close/reopen, and remove closed unsaved names. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.67: local adaptation of upstream #4017: Second document windows choose a monitor-aware initial size and position once per open. The native host supplies monitor bounds in egui points, including scaled and offset displays. Unknown bounds keep platform placement. Since the pinned host has no portable work-area API, placement conservatively reserves space for desktop chrome; it does not claim an exact taskbar or Dock work area. Synthetic monitor and viewport tests cover scaling, offsets, cached placement and reopening. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.66: local adaptation of upstream #4018: Rectangle creation now validates both dimensions, disables OK and blocks Enter while either is invalid. Direct confirmation preserves the dialog and returns an error rather than silently substituting 72 pt. Existing ruler units and explicit measurement suffixes are preserved. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.65: local adaptation of upstream #3997: Live preflight has a persisted application-wide toggle in the Preflight panel and status-bar context menu. Disabling clears cached verdicts and queued checks; an in-progress check may finish but its result is discarded. An atomic worker-lifetime guard prevents overlapping workers during rapid re-enabling. Explicit preflight.run remains available. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.64: local adaptation of upstream #3996: Find/Change gains compact special-character pickers for Text and GREP fields. Decode caret codes once, preserve unknown tokens and Unicode, escape dangling prefixes and replace the selected field text. Bound capture expansion and normalized replacement bytes across the document before committing edits; filtered-out matches do not consume the replacement budget. Preserve existing EOF formatting and undo. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.63: local adaptation of upstream #3758: Text-wrap boundaries are shown as nonprinting canvas outlines in Normal mode when Frame Edges is enabled or the object is selected. Preserve existing composition clearance semantics and document data. Bound offset geometry and per-pane weak-document caches; include inherited masters and anchored objects. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.62: local adaptation of upstream #3993: Selected parallel ruler guides now show their span as W or H in the axis ruler units across Control, Properties and Info. Add bounded transient guide selection, Shift-click highlighting, click-without-move protection, and atomic Delete/undo; object/text/blank-canvas selection clears guide state. Keep object-only commands disabled for guide selections. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.61: local adaptation of upstream #3989: Borderless table cells now retain nonprinting editing boundaries, including merged and RTL cells, nested clipping, inherited masters and anchored tables. Reuse resolved border geometry, cull offscreen content and bound clipping subdivision and nested work; normal-mode Frame Edges controls visibility. Printed and raster artwork retain only actual borders. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.60: local adaptation of upstream #3957: Swatches move before another swatch, into a color group or back to the top level through a single undoable swatch.move command. The UI shows drop markers, keeps special colors pinned, and rejects foreign-document drags. Input types and budgets are validated before mutation; regressions cover ordering, grouping, undo and atomic refusals plus an actual virtual row drag. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.59: local adaptation of upstream #3956: Swatches can be dragged onto an editable canvas object: its visible edge targets the stroke, its interior the fill. Shared stroke geometry follows caps, joins, dashes and arrowheads. Drops respect hidden/locked objects, covering UI and source-document identity, retain selection, and apply through one undoable object command. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.58: local adaptation of upstream #3964: Plain double-clicks on the Zoom and Hand tools invoke the existing Actual Size and Fit Spread commands. Single clicks and modified tool gestures retain their behavior; a virtual full-window regression checks tool selection, unchanged single-click zoom, and command-equivalent double-click results. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.57: local adaptation of upstream #3986: The Character panel exposes independent horizontal and vertical glyph scales as percentages, with presets and accessible names, through the existing type.char command. Stacked rows keep both controls visible in narrow docks; regressions cover independent edits, undo, document-bound drafts and panel bounds. Offscreen rendering confirmed both preset dropdowns fit. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.56: local adaptation of upstream #4045: Shifted punctuation accelerators resolve through physical punctuation positions while logical letters, plain text, AltGr and composition retain their existing routing. Regression cases cover Mac and Control-based platforms. [Scope and verification](docs/upstream-adoption-20261211.md).

P11.55: completed local **Exact Mac slices and compatible package smoke checks** on 9 December 2026.
All seven cargo xtask ci gates pass: 3,435 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. The installed app and current Mac session are untouched; no new font/art assets, dependencies, app version or GitHub updates.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.54: completed local **Bounded shared undo history** on 9 December 2026.
All seven cargo xtask ci gates pass: 3,435 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. The installed app and current Mac session are untouched; no new font/art assets, dependencies, app version or GitHub updates.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.53: completed local **Tagged PDF lists and actual-ink table fitting** on 9 December 2026.
All seven cargo xtask ci gates pass: 3,432 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. The installed app and current Mac session are untouched; no new font/art assets, dependencies, app version or GitHub updates.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.52: completed local **Recorded PDF crops and reachable asset references** on 10 December 2026.
All seven cargo xtask ci gates pass: 3,421 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. The installed app and current Mac session are untouched; no new font/art assets, dependencies, app version or GitHub updates.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.51: completed local **JPEG orientation and embedded WMF bitmaps** on 9 December 2026.
All seven cargo xtask ci gates pass: 3,410 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. No installed app, current Mac session, font/assets, dependency, version or GitHub changes.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.50: completed local **Word notes, IDML alt text and EPUB languages** on 9 December 2026.
Footnote/reference styles survive placement and nested style mapping. IDML retains
custom alternatives and decorative flags. EPUB uses declared-language metadata
and paragraph/run tags while preserving source text and ordinary HTML behavior.
Older nested/fixed writer limits remain documented. Ten new regressions pass.
All seven gates pass: 3,393 tests, zero failures, seven existing ignores and twenty
WASM packages. Installed app, current Mac session, version and GitHub remain
unchanged. [Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.49: completed local **Layers group extraction and file-read ordering** on 9 December 2026.
The existing panel can extract ordinary group members while retaining text,
spread transforms and undo. Invalid or locked/special-container sources are
refused atomically. Browser reads retain request order and release cancelled or
failed slots; native opens remain synchronous. Seven new regressions and offscreen
inspection pass. All seven gates pass: 3,383 tests, zero failures, seven existing
ignores and twenty WASM packages. Installed app, current Mac session, version
and GitHub remain unchanged.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.48: completed local **PDF font and missing-glyph diagnostics** on 9 December 2026.
Original composed text is checked before flattening, with printable sheet/ink
visibility, actual fallback names and bounded rendered-character warnings.
Source text remains unchanged. Twelve new regressions and offscreen completion
inspection pass. All seven gates pass: 3,376 tests, zero failures, seven existing
ignores and twenty WASM packages, without compiler warnings. Installed app,
current Mac session, version and GitHub remain unchanged.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.47: completed local **Book PDF export options** on 9 December 2026.
Book-wide ranges reuse PDF settings, preserve chapter font scopes and retain
trim/bleed boxes. One contributing chapter keeps its structure/metadata; explicit
unmergeable options are refused. The separate dialog/save continuation protects
book identity and unrelated open documents. Six new regressions and offscreen
inspection pass. All seven gates pass: 3,364 tests, zero failures, seven existing
ignores and twenty WASM packages. Existing multichapter interactive-annotation
and synchronous-export limits are documented. Installed app, current Mac
session, version and GitHub remain unchanged.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.46: completed local **Print options and page ordering** on 9 December 2026.
Grouped controls expose scaling, collation, duplex, grayscale, odd/even/reverse
order and shared PDF marks/output settings. The existing backend validates
bounded CUPS options and returns PDF report warnings. Eight new regressions and
offscreen form inspection pass. All seven gates pass: 3,358 tests, zero failures,
seven existing ignores and twenty WASM packages. Submission is mocked or dry-run
in tests; native Windows/Linux printers remain untested. Installed app, current
Mac session, version and GitHub remain unchanged.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.45: completed local **export UI feedback and font readiness refresh** on 9 December 2026.
Canvas/SVG caches track catalogue readiness; successful PDF exports remember their
source document's filename independently of metadata. Menu export warnings remain
visible after delivery; explicit options survive transport. Ten new regressions
and offscreen warning/options inspection pass. All seven gates pass: 3,350 tests,
zero failures, seven existing ignores and twenty WASM packages. Installed app,
running Mac session, version and GitHub remain unchanged.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.44: completed local **font resolution and open diagnostics** on 9 December 2026.
Optical-size styles, installed-before-app precedence and legacy alias diagnostics
retain lazy menus and document font scopes. Loaded lookups/controls defer only an
active initial scan; discovery changes invalidate composition and compare face ids.
Opens return missing-font inventories after packaged fonts load, with CLI and UI
warnings. Fourteen new regressions and final offscreen inspection pass. All seven
gates pass: 3,340 tests, zero failures, seven existing ignores and twenty WASM
packages. The remaining UI readiness-only texture transition is queued for P11.45.
Installed app, running Mac session, version and GitHub remain unchanged.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.43: completed local **layer, IDML, automatic-style and merge correctness** on 9 December 2026.
Unused-layer cleanup keeps grouped/anchored content; IDML limits excessive nesting
and round-trips line-style records. Overlapping automatic styles retain independent
attributes. Generated merge documents omit source data, keep their font scope and
preserve multiline field values in body/cells/notes. Twelve new regressions and an
inspected offscreen style render pass. All seven gates pass: 3,326 tests, zero
failures, seven existing ignores and twenty WASM packages. The installed app,
running Mac session, version and GitHub remain unchanged.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.42: completed local **save conflict protection and persistent errors** on 9 December 2026.
Own-file saves verify their exact disk baseline after staging; conflicts preserve
unsaved work and permit different-path Save As. Recovery and guard rollback retain
correct baselines. Native IDML output shares the guard; UID-bound dialogs retain
the original document. Save errors stay visible in the existing alert. Fourteen
new checks and offscreen error/conflict inspection pass. All seven gates pass:
3,314 tests, zero failures, seven existing ignores and twenty WASM packages.
The running Mac app, installed bundle, version and GitHub remain unchanged.
[Scope, limits and checks](docs/upstream-adoption-20261209.md).

P11.41: completed local **Unicode caret and Delete correctness** on 9 December 2026.
Caret movement, forward Delete and word selection retain complete grapheme
clusters; Backspace keeps code-point correction. Ten regressions cover Telugu,
Thai, accents, emoji, byte bounds, undo and unchanged Anu source text. All seven
gates pass: 3,300 tests, zero failures, seven existing ignores and twenty WASM
packages. The running Mac session and installed app remain unchanged.
[Scope and checks](docs/upstream-adoption-20261209.md).

P11.40: completed local **style controls and font-popup anchoring** on 9 December 2026.
Inherited, Auto and fixed leading are distinct, with presets and sparse clears;
font popups stay horizontally attached to their invoking fields. Seven new
interaction checks and offscreen style/menu inspection pass. All seven gates
pass: 3,290 tests, zero failures, seven existing ignores and twenty WASM packages.
The running Mac app, installed bundle and public release remain unchanged.
[Scope and checks](docs/upstream-adoption-20261209.md).

P11.39: completed local **caret viewport following** on 9 December 2026.
A moving text caret scrolls minimally in its focused canvas pane, using the same
geometry as native text services, including inline composition, cells and notes.
Zoom, manual views, inactive panes, document activation and input ownership are
preserved. Nine regressions pass, including clicked repeated-header carets.
All seven gates pass: 3,283 tests, zero failures, seven existing ignores and
twenty WASM packages. Offscreen start/end/manual-pan states were inspected.
The running Mac app, installed bundle and public release remain unchanged.
[Scope and checks](docs/upstream-adoption-20261209.md).

P11.38: completed local **canvas text-view adoption** on 9 December 2026.
Clipped selection highlights track the full view transform and stay pane-local;
text-frame inset and gutter guides use composed geometry, with offscreen
culling and inherited master guides. Pixel, geometry and preservation checks
pass. All seven gates pass: 3,274 tests, zero failures, seven existing ignores
and twenty WASM packages. Five offscreen views were inspected.
The running Mac session and installed app remain unchanged.
[Scope and checks](docs/upstream-adoption-20261209.md).

P11.37: completed local **table-edge selection** on 9 December 2026.
Type-tool edge clicks/drags select rows, columns and whole tables through the
existing non-undoable command. Directional cursors, repeated rows, merged
caret owners, RTL, nested groups and displayed-width scaling are covered by
the adaptation. All seven gates pass: 3,268 tests, zero failures, seven
existing ignores and twenty WASM packages. Nine new engine regressions and
all sixteen cursor bitmaps pass; offscreen selection/cursor views were inspected.
The running Mac app and installed bundle stay open and unchanged.
[Scope and checks](docs/upstream-adoption-20261209.md).

P11.36: completed local **page-management adoption** on 9 December 2026.
Master assignment accepts validated page ranges; the Pages panel separates
selection from navigation and supports multi-page actions with vertical insertion
feedback. Moves and copies preserve page identities/settings, source text,
thread order and single-step undo. Existing single-page Move UI remains intact.
All seven source gates pass: 3,259 tests, zero failures, seven existing ignores
and twenty WASM packages. Six offscreen views were inspected, including
range dialogs, multi-page selection, drag insertion, move and undo.
The running Mac app, installed bundle and public releases remain unchanged.
[Scope and checks](docs/upstream-adoption-20261209.md).

P11.35: local **UI-first upstream adoption** started on 9 December 2026. Editable
status zoom (#3807) supports typed percentages, presets, keyboard stepping and
safe cancel; drafts are isolated by document/master/split pane. Four text-frame
vertical alignment buttons (#3765) support mixed text selections and single-step
undo without geometry changes. Eight new headless interaction checks and two offscreen visual inspections pass.
All seven source gates pass: 3,235 tests, zero failures, 7 existing ignores
and twenty WASM packages. No
installed app, current Mac session, release or GitHub changes.
[Queue, adaptation notes and validation](docs/upstream-adoption-20261209.md).

P11.34: published **Mac/Linux 0.15.1 completion** on 22 November 2026, using the
existing binary tag `ffb3eba058c5` and its passed seven-stage Mac/Windows/Linux
source gates. All six completion jobs pass: source identity, universal Mac, both
native Linux architectures and both Flatpak builds. Finished Mac DMG/app-copy
signatures, both slices, bundled PageMaker text/save-reopen from DMG and CLI ZIP,
helper system dependencies and PDF export pass. Linux package, native AppImage/
update-data/PDF and Flatpak install/CLI checks pass on x86_64 and ARM64. Workflow/
shell/PowerShell/metadata lint and 26 packaging contracts pass. Fourteen packages
are added; all twenty payloads plus the extended manifest have verified public
digests. Windows installer IDs/digests and the tag remain unchanged. The running
Mac session is kept open with no local install or GUI launch. Mac remains ad-hoc
signed without notarization; Linux PageMaker still needs an external helper.
[Release, evidence and limits](docs/releases/0.15.1.md).

P11.33: published **0.15.1 Windows PageMaker patch preview** on 21 November 2026.
All x64/x86/ARM64 MSI and portable packages pass native exact English/high-byte
P65 import, native save/reopen, fresh installation, compiled Finish UI and real
0.14.1 upgrade checks, preserving settings/documents and creating desktop shortcuts.
All seven hosted source gates pass: Mac 3,227 tests / 7 existing ignores, Windows
3,213 / 4, Linux 3,224 / 7; zero failures and twenty WASM packages per host. Rust
1.95 and all 24 packaging contracts pass. Six payloads plus checksums are public;
all seven asset digests and source tag `ffb3eba058c5` are verified. Retains the
bundled converter/source/notices, original text/font meanings without PDF input
or automatic Anu-to-Unicode conversion, and P11.31 PDF export progress. Older
release files and the current Mac session are unchanged. Windows signing and
interactive Windows 10 performance retests remain pending.
[Release, source/build verification and limits](docs/releases/0.15.1.md).

P11.32: local **Windows PageMaker text decoding repair**. Normalize CRLF before
byte-v2 text recognition; reject malformed records and infer only named helper
transport profiles when no explicit profile is supplied. Three regressions fail
before the fix; all four Windows transport/profile checks pass afterwards. Replace
the blank-only installer fixture with original English/high-byte text and exact
Mac/Windows verifier assertions. All seven gates pass: 3,227 tests, zero failures,
seven existing ignores and twenty WASM packages; 24 packaging contracts pass.
The private 5-page and 32-page P65 imports match across LF/CRLF, including all text,
styles, geometry and 47 image assets (only import timestamps differ). Originals,
published installers and the running Mac session are unchanged. New native Windows
package execution remains for the next build. [Evidence and limits](docs/pagemaker-windows-text-20261121.md).

P11.31: local **PDF export progress** work after 0.15.0. Every native interactive
export, including one page, shows actual page progress and finishing/saving phases.
A successful save closes progress and reports PDF export completed; failures retain
options. Snapshot/font lifetime, native background atomic writing, pre-save cancel
and synchronous explicit-path automation are retained. Relevant parts of upstream
#1106/#2990 are adapted; other export proposals are reviewed separately. Local
checks pass: all seven gates, 3,223 tests with zero failures/seven existing ignores,
and twenty WASM packages. Two progress/completion views were inspected; the native
chooser regression fails without its fix. Published installers and the running Mac
session are unchanged. [Behavior, review and validation](docs/pdf-export-progress-20261121.md).

P11.30: published **0.15.0 desktop development preview** on 20 November 2026.
All 0.14.2 Windows installer/updater/PageMaker and performance changes are retained.
The universal Mac app and CLI ZIP now also bundle the PageMaker converter and its
MPL source/notices. All seven hosted quality gates pass on Mac (3,212 tests),
Windows (3,198) and Linux (3,209), with zero failures. All 22 local packaging
contracts pass. Windows x64/x86/ARM64 pass fresh MSI/portable PageMaker and actual
0.14.1 upgrade checks, including Finish UI, shortcuts, settings and saved documents.
Finished Mac DMG/install-copy signatures and packaged converter checks pass; the
published DMG's CLI reopens the owner's 28-page sample without changing the original.
All twenty payload digests match the published checksum manifest (21 assets).
Binary tag: `beb93a754ac4`; verification/publication source: `d6466dc163aa`.
Initial Mac check syntax and Windows verification checkout-order failures are
recorded and corrected. Packages remain unsigned/ad-hoc signed; interactive
Windows/Linux UI and Windows 10 performance retests remain pending. The current
Mac session is unchanged. [Release and evidence](docs/releases/0.15.0.md#completed-distribution).

P11.29: local **0.15.0** adapts thirty compatible upstream proposal scopes
from an open/closed review through #3048: editor/search and table fixes, IDML style
references, safer font/image handling, dialog controls, GPU limits, CLI checks,
eleven Indic pattern languages and native menu image paste, including inline
objects at ordinary text carets. All seven gates pass: 3,212 tests, zero failures,
7 existing ignores and twenty WASM packages; 19 packaging contracts and
eight-library Windows/Linux checks pass. Four offscreen views are inspected.
Native Windows/Linux execution remains pending. Source is local; the running Mac
session and prior tested Windows candidates are retained.
[Source pins, validation, clipboard limits and remaining queue](docs/upstream-adoption-20261120.md).

P11.28: **0.14.2 Windows update candidate verified** (20 November 2026).
All three architectures pass fresh MSI/portable PageMaker and actual 0.14.1 upgrade
checks: success/Finish dialog, desktop shortcut, one installed product and retained
document/settings. Seven local quality gates and 19 packaging checks pass.
Published desktop preview remains **0.14.1**; Windows 10 interactive responsiveness
still needs the affected user's retest. The current Mac session stays open.
See [0.14.2 changes, source pins and verification](docs/releases/0.14.2.md).


P11.27: published **0.14.1 desktop development preview** on 2026-11-11.
All 20 package payloads were downloaded and matched the two official SHA-256
manifests; 22 assets cover universal Mac, Windows x64/x86/ARM64 and Linux
x86_64/ARM64. Hosted seven-gate totals: Mac 3,163 passed / 7 existing ignores,
Windows 3,149 / 4, Linux 3,160 / 7; no failures. Rust 1.95, fifteen packaging
contracts, workflow/shell lint, FreeBSD build/tests, all three MSI installation
checks and both Flatpak checks pass. Mac finished-DMG/install-copy signatures,
icons, ARM64/Intel-under-Rosetta CLI exports and Unicode Telugu rendering pass.
PR #5 integrates the source into main. Packages use tagged source `780a5423bd1e`;
this completion record does not rebuild or replace their immutable binaries.
Windows signing, Mac notarization, interactive Windows/Linux editor testing and
physical-printer checks remain separate. The owner's Mac session is untouched.
[Release, source pins and verification](docs/releases/0.14.1.md#completed-distribution).

P11.26: local **0.14.1** adapts upstream #2581 to reject QR merge placeholders
on standalone generated QR paths. The same validation covers Pagenor's separate
QR-generator binding command. Valid frame-based merges, hyperlinks and undo remain
supported. Native capability stays 8. Two regressions fail before the correction;
all six new regressions and all seven workspace gates pass afterwards: 3,163 tests,
zero failures, seven existing skips and twenty WASM packages. Windows/Linux six-library
checks pass; full engine checks need missing C cross-compilers, and native execution
remains pending. The installed Mac app stays at 0.14.0; no session changes
or publication.
[Source pin, checks and compatibility notes](docs/qr-merge-adoption-20261111.md).

P11.25: local **0.14.0** adapts eleven queued source scopes: damaged-document
frame recovery, Find Next wrapping/reveal/Enter, nested-group selection and text
entry, empty-frame fitting, Keep with Previous, shaping across paint/feature
changes, white/Paper overprint warnings and per-placement image relinking.
Native capability 8 retains the new fitting/paragraph settings. Preserves scoped
fonts, inline Indic input, left/right masters, `.pgnr`, owner icons, async dialogs,
link status checks and color/ICC metadata. All seven gates pass: 3,157 tests,
zero failures, seven existing skips; twenty WASM packages. Five offscreen views
are inspected; Windows/Linux shared-library checks pass.
Local source only; no install or publication. Native Windows/Linux execution
remains pending. [Source pins, checks and limits](docs/queued-adoption-20261111.md).

P11.24: local **0.13.1** adapts 33 compatible upstream fix scopes from the
11 November review through #2578. Fixes master-aware Layers rows, Color Picker
sizing/state, thread ports, selected Indic marks, IDML cell insets/orphan stories,
RTF/XLSX imports, compact native saves, SVG/GREP/font-instance bounds and table/data
merge validation. Retains Pagenor's actual-caret Text Frame Options workflow,
scoped/live fonts and native format 7. All seven gates pass: 3,089 tests, zero failures, seven existing skips; twenty
WASM packages. Three offscreen views are inspected; Windows/Linux core library
compile checks pass.
No install, upload, publication or new test release bundle. The installed app and
original user files remain unchanged. Native Windows/Linux execution remains pending.
[Source pins, compatibility decisions and deferred scopes](docs/upstream-adoption-20261111.md).

Current source: **0.14.2**, Windows update candidate verified (P11.28). Published desktop preview: **0.14.1** (P11.27; verified native distribution). The installed Mac app remains **0.14.0**, preserving the owner's current session.
0.6.0 and v0.3.0 packages remain intact.

P11.23: local **0.13.0** adapts 38 reviewed upstream proposal scopes through
  #2086, including the six older queued items. Adds formatting Find/Change, native
  asynchronous dialogs, Links controls, master-side sizing and page history,
  spanning tables/footnotes, book-wide TOCs and covers, multi-image placement,
  demand-loaded UI fonts, variable-instance identities, image proxies and owned
  thumbnails. Retains Indic input, lazy/scoped fonts, `.pgnr`, owner icons and
  left/right masters. Native format advances to 7 for composer/TOC metadata.
  All seven workspace gates pass: 3,053 tests, zero failures, seven existing skips;
  twenty WASM packages. Twenty-two synthetic offscreen views were inspected. Native Windows/Linux execution and publication
  remain pending. The owner's app session and Vectnor remain untouched.
  [Per-proposal source pins, safeguards and scope](docs/upstream-adoption-20261031.md).

P11.22: local **0.12.0** adapts five queued upstream proposals: Layers inline
  object renaming, shared page/left-right-master navigation, dedicated Insert Pages,
  safe master deletion and linked paragraph border/shading controls. Native format 6
  and external dependency pins stay unchanged. All seven workspace gates pass: 2,907 tests, zero failures, 7 existing skips; twenty WASM packages. 8 synthetic offscreen views are inspected.
  Native Windows/Linux execution and publication remain pending.
  [Source pins, safeguards and remaining queue](docs/pagenor/UPSTREAM_ADOPTION_0120.md).

P11.21: local **0.11.0** reviews 186 updated open/closed upstream PR records
  through #1573 and checks 38 candidate/revised scopes: twenty supply adaptations,
  eight are covered, one has no matching control and nine remain queued. Improves
  appearance/Tools preferences, Effects chips and accessible angle dials, multi-item
  wrap/distribution/image labels, dashed strokes and underlined tabs, export overset
  diagnostics, IDML style names and page/table/link/anchor validation. Native format
  6 and external dependency pins stay unchanged. All seven workspace gates pass: 2,894 tests, zero failures, seven existing skips; twenty WASM packages. Six synthetic offscreen views are inspected.
  Native Windows/Linux execution and publication remain pending.
  [Source pins and compatibility choices](docs/pagenor/UPSTREAM_ADOPTION_0110.md).

P11.20: local **0.10.0** screens 476 updated upstream PR records through #1463
  and inspects 68 candidates: 49 supply compatible adaptations, two are covered,
  one has no matching input path and sixteen remain queued. Adds paper presets,
  remembered units, Properties wrap/distribution/fitting controls, swatch ink/mode
  columns, style-preview persistence, angle dials and safer import/export inputs.
  Retains inline Indic IME, scoped/lazy fonts, explicit book masters, EOF/default
  formatting, grouped panels and native format 6. All seven gates pass: 2,875
  tests, zero failures, 7 existing ignores; twenty WASM packages. Seven offscreen
  views are inspected; the separate local Mac GUI/CLI build/report follows the commit.
  Native Windows/Linux execution and publication remain pending.
  [Source pins, adaptation choices and queued work](docs/pagenor/UPSTREAM_ADOPTION_0100.md).

P11.19 adapts 22 new upstream proposals and incremental #325 after reviewing
25 new proposals and two older heads through #1081. Pages/master options, page
Properties, transactional style previews, redefinition/summary, Typography groups,
table row kinds, local Color Theme, Color Picker and saved new-shape defaults join
compatible reliability fixes. Native format 6 reads prior documents and guards
against silent loss in older readers. All seven gates pass: 2,815 tests, zero
failures, 7 existing ignores; twenty WASM packages. Six offscreen views and a
separate optimized local Mac GUI/CLI bundle are verified. Native Windows/Linux
execution and publication remain pending; the owner session stays open.
[Per-PR pins, preserved policies and limits](docs/pagenor/UPSTREAM_ADOPTION_090.md).

P11.18 updates the older PR queue before newer proposals. Sixteen source proposals
supply compatible changes, eleven are already covered and three are deferred or
excluded. Effects, SVG paste, text fitting, content handles and portable settings
join bounded font previews and parser/MCP/IDML/EOF reliability changes.
All seven workspace gates pass: 2,768 tests, zero failures, 7 existing ignores;
twenty WASM packages. Offscreen inspection covers the Effects dialog/panel,
editable SVG paste and New Document presets. A separate optimized local macOS
arm64 app includes the matching CLI. Strict/deep ad-hoc signature verification,
version/icon checks and a four-page synthetic CLI PDF export pass. Native
Windows/Linux execution and publication remain pending. The current owner app
session is left open.
[Per-PR pins, preserved policies and limits](docs/pagenor/UPSTREAM_OLDER_080.md).

P11.17 adapts 26 compatible upstream corrections from the open/closed review
through #1054. Page/spread navigation, palette visibility and tint entry join
import/text/transaction reliability and bounded parser/archive/preference/table
inputs. Source pins, per-change decisions and deferred proposals are in
[the adoption log](docs/pagenor/UPSTREAM_ADOPTION_073.md). All seven gates pass:
2,684 tests, zero failures, seven existing ignores; twenty WASM packages.
Offscreen UI inspection passes. A separate optimized Mac bundle includes the
matching CLI; native Windows/Linux execution and publication remain pending.
Owner app sessions stay open. The older Anupama tables are not applied to the
pending Anu6/Anu7 Unicode-conversion work.

P11.16 implements nineteen compatible upstream corrections from the open/closed
review through #748. Complete source pins and deferred/covered dispositions are
in [the adoption log](docs/pagenor/UPSTREAM_ADOPTION_072.md). All seven gates pass:
2,647 tests, zero failures, seven existing skips; twenty WASM packages. Native
Mac and offscreen UI inspection pass. A local optimized Mac app includes the
matching CLI; native Windows/Linux checks for this patch and remote publication
remain pending.

P11.13 completes all 26 new selected proposals and six incremental updates.
All seven gates pass: 2,574 tests, zero failures, seven existing ignores; twenty
WASM packages. Native 0.7.0 Mac UI inspection covers saved EOF typing and Print
scaling, in addition to the earlier UI/graphics/split-view checks. Native format 5
reads prior documents; older apps reject the new capability rather than lose it.
Mac/Windows/Linux quality and Rust 1.95 gates pass. All desktop packages are
published and their 20 payload checksums verified; all three Windows installer
checks and both Linux/Flatpak native checks passed. Signing/notarization and
interactive Windows/Linux/printer validation remain open.
[Implementation notes](docs/pagenor/UPSTREAM_ADOPTION_070.md) and
[distribution tracker](docs/pagenor/DESKTOP_RELEASE_070.md).

P11.12 completes native Windows x64/x86/ARM64 MSI/portable and Linux x86_64/ARM64
AppImage/Debian/RPM/tar/Flatpak builds. Windows installation, architecture,
document associations/icons, installed CLI export and uninstall passed for all
three architectures. Linux/Flatpak native CLI execution passed on both.
All seven local Mac and native Windows/Linux quality gates passed; Rust 1.95
checks passed. A test-only Mac OpenSSL compatibility follow-up changes no
production binaries; its hosted validation is tracked separately.
Matching universal Mac DMG/CLI packages passed signature and ARM CLI checks.
Windows signing, Mac notarization, native Intel Mac GUI and interactive
Windows/Linux editor/printer validation remain open. Default-branch integration
is in PR #3; release binaries use the verified tagged build-branch commit.
[Distribution notes and run evidence](docs/pagenor/DESKTOP_RELEASE_060.md).

P11.11 completes the twenty UI-first proposals through #491, with compatible later
reliability/publishing fixes. The implementation batch passes all seven gates
(2,306 tests passed, seven ignored; twenty WASM packages), native Mac UI inspection
and Windows/Linux font/composition/tool compile checks. Broader Affinity/master-panel/
titlebar work remains open; native desktop distribution is recorded in P11.12.
[Implementation and provenance](docs/pagenor/UPSTREAM_ADOPTION_20261012.md).

P11.10 adds experimental PageMaker 6.5/7 opening through the optional installed
`pmd2raw` helper, recovering editable native pages/text frames. Ramsha has five
pages/five frames; a PMD sample has nine pages/31 frames. Full-fidelity graphics,
threading/layers and legacy Unicode mapping remain open.
[Scope and evidence](docs/pagenor/PAGEMAKER_IMPORT.md).

P11.9 adds colour mode and selected-image ICC profile details to Links, using
stored image headers and preserving preview/source distinctions. Shared Rust
queries retain document/undo state. [Notes](docs/pagenor/LINKS_COLOR_INFO.md).

P11.8 makes the bottom-bar error count/indicator open the live Preflight panel,
and connects Window → Output → Preflight to the same details. Issue selection
and page navigation are retained. [Notes](docs/pagenor/PREFLIGHT_STATUS.md).

P11.7 restores portfolio INDD images and the source layer stack, including empty
user layers, and preserves multi-column count/gutter. The owner-file probe
retains 22 pages, 57 image placements, six user layers and all used story text.
Exact typography, master artwork and effects remain reader-subset limits.
[Portfolio evidence](docs/pagenor/INDD_PORTFOLIO.md).

P11.6 corrects INDD multi-leaf/mixed-encoding text recovery, font-style alias
precedence, paragraph spacing/justification and default page labels. The owner
file retains all 34 stored pages, 33 linked frames and all story text without
missing glyphs. Exact pagination remains unfinished: 31 populated frames versus
33 in the source PDF. All seven gates pass (1,898 tests, six existing ignores;
20 WASM packages). [Recovery evidence](docs/pagenor/INDD_RECOVERY.md).

P11.5 adds local IDML/INDD Indic import corrections on the existing 0.5.2 baseline:
language labels, whole-cluster fallback and bounded Unicode/style-run decoding.
All seven local gates pass (1,889 tests, six existing ignores; 20 WASM packages).
Both importers pass a real installed Telugu-font render/native-round-trip probe
and exact PDF Unicode extraction, including joiners. Real-source compatibility
and native Windows/Linux execution remain separate validation requirements.
Importers remain built-in Rust modules using the shared text engine. See
[the import notes](docs/pagenor/INDIC_IMPORTS.md) for validation and remaining limits.
PageMaker/Anu legacy-font mapping awaits the owner's font/sample; no new format
support or phase completion is claimed.

Updated: 2026-10-12. Source: Appaji Ambarisha’s `Pagenor_Development_Phases.docx`.
This tracker records verified work against the supplied roadmap. Existing features
in `ROADMAP.md` are implementation history, not proof that a phase exit gate passes.

P00.9 audits upstream v0.6.0: 45 changes already covered, 7 adapted, 16 still
pending and 3 deferred/out of scope. All seven gates pass (1,548 tests, 3 ignored;
20 WASM packages), plus 12 packaging contracts. The v0.6.0 adoption is not
complete. [Audit and next items](docs/pagenor/UPSTREAM_060_AUDIT.md).

P11 completes the selected non-CJK queue (47 proposals plus #295/#298 prerequisites),
with per-change provenance and adaptation notes. All seven `cargo xtask ci` gates pass: 1,856 tests passed, 6 ignored, no failures; 20 WASM packages. The 12 packaging contracts, ShellCheck and actionlint pass. The local macOS app is built and inspected separately. Windows/Linux native GUI and printing execution, signed/notarized distribution and GitHub publication remain milestone work.
[Completed local queue](docs/pagenor/UPSTREAM_EDITOR_ADOPTION.md). The earlier
v0.6.0 audit is historical; #295/#297/#298 are now completed, leaving 13 of its
previously pending changes outside this queue. No entire roadmap phase is declared complete.

P11.1 continues editor usability with visible scrolling, Arrow table selection,
cell borders, functional/closable vertical panels and a larger bottom bar.
[Local change notes](docs/pagenor/EDITOR_USABILITY.md).

P11.2 corrects document-window closing to return to Welcome and widens the right
panel icon bar. [Welcome maintenance notes](docs/pagenor/WELCOME_RECENT_DOCUMENTS.md).

P11.3 makes existing master pages usable for shared content, guides, page numbers,
headers/footers and side-specific margins/columns. Left/right masters repeat on
matching book pages; a chosen default persists for document growth. Existing local
page overrides are retained. All seven gates pass (1,875 tests passed, 6 ignored; 20 WASM packages), plus
12 packaging contracts. A separate macOS arm64 build preserves the running
session. [Master-page notes](docs/pagenor/MASTER_PAGES.md).

P11.4 adds an independent one/two-column right toolbar switch, remembered in
preferences and custom workspaces, with the same grouped panels and scrolling.
All seven local gates pass (1,878 tests, six ignored; 20 WASM packages).
One/two-column renders and a separate macOS build were checked.
[Right toolbar notes](docs/pagenor/RIGHT_TOOLBAR_COLUMNS.md).

Owner workflow: make and test changes locally on macOS, keeping the shared code
compatible with Windows/Linux and WASM. Publish to GitHub and run the native
macOS/Windows/Linux matrix at a completed milestone; routine task commits stay
local. On 2026-10-10 the owner additionally authorized publishing the current
0.3.0 development preview and source to GitHub; native package and phase exit
gates remain open. A task completion does not by itself complete a roadmap milestone.

| Phase | Priority | Work | Status / evidence |
|---|---|---|---|
| 00 | P0 | Repository, security and provenance | In progress. P00.8 audits all 34 upstream v0.4.0 release-note changes and records the accumulated application checkpoint as 0.3.0. The 32 inherited application/workflow changes remain; #132/#135 distribution work is adapted in P10.2, completing source coverage of all 34 listed items while keeping version 0.3.0 per the owner. [Per-item audit](docs/pagenor/UPSTREAM_040_AUDIT.md). Local quality baseline and CI setup: [report](docs/pagenor/PHASE_00_REPORT.md). P00.2 triages 53 upstream PRs and adapts selected reliability changes from 12 with pinned provenance; [review decisions](docs/pagenor/UPSTREAM_REVIEW.md). P00.3 adds upstream #154 for bounded native/Office imports and matching save limits, with error propagation that preserves files/recovery; [policy and scope](docs/pagenor/IMPORT_LIMITS.md). P00.4 adapts the package portion of #155 for portable filenames, redirect refusal and staged individual files, with preflight/preparation before writes; [scope](docs/pagenor/PACKAGE_OUTPUT.md). Full local gate for P00.4: 916 passed, 3 ignored; 17 WASM packages. P00.5 adapts upstream #151 with authenticated desktop/CLI/MCP control, bounded requests/UI queue and no replay after lost replies. All seven local gates pass: 1,262 tests, 3 ignored; 20 WASM packages. Native Windows/Linux execution remains a milestone check; [scope and evidence](docs/pagenor/CONTROL_HARDENING.md). Windows/Linux strict UI-library Clippy checks pass locally; native platform execution remains separate. P00.6 adapts upstream #122 with bounded desktop diagnostics and rotating files; control tokens stay outside file logs and existing recovery hooks remain. All seven local gates pass: 1,282 tests, 3 ignored; 20 WASM packages. Logger-only production strict Clippy passes for Windows/Linux; native execution remains a milestone check. [Logging scope](docs/pagenor/DESKTOP_LOGGING.md). P00.7 adapts the performance idea from now-withdrawn #172 using iterative batched frame lookup, preserving embedded frames/font scope/cache semantics. Four regressions and equivalent-output synthetic warm-cache measurements pass (11.68× at 1,000 pages with 50 frames/story). All seven local gates pass: 1,286 tests, 3 ignored; 20 WASM packages. Windows/Linux document/composition library strict Clippy and the macOS executable build pass; native platform execution remains a milestone check. [Lookup scope](docs/pagenor/COMPOSITION_LOOKUP.md). Own repository and local remote are configured. Remote CI passed macOS, Linux, Rust 1.95, packaging lint and FreeBSD. Windows exposed a path-separator assertion in the data-merge test; the assertion now compares paths and awaits its rerun. Private-repository branch protection and release supply-chain checks remain open. |
| 01 | P0 | Font discovery and catalogue | In progress. Core Text paths, all SFNT extensions, lazy named instances and duplicate handling implemented. Host comparison covered by tests; Diagnostics/rescan commands and automatic native refresh are implemented and pass the local gate. Windows registry and Linux/FreeBSD Fontconfig adapters are implemented (P01.2); cross-target compile and strict Clippy checks pass. Native Linux adapter tests passed. P01.3 removes stale loaded families/styles from the picker while preserving rendering/document handles. P01.4 fixes newly discovered style/instance resolution and supplements Core Text collections with PostScript-name discovery; hidden-path/extensionless-file coverage passes locally. P01.5 adds lazy Core Text table access for native fonts without readable files, with withdrawal/reactivation cache tests. P01.6 fixes lazy replacement of loaded installed files, including collection/style changes, identical-byte reuse and stale loader rejection. P01.7 makes forced/manual rescans invalidate unchanged native identities for lazy reload, preserving existing handles and rejecting stale requests. P01.8 adds bounded polling revalidation for unchanged native identities, including menu/table changes and recovered access. P01.9 aligns missing-style diagnostics with lookup normalization and custom base styles; independent macOS inventory coverage finds all 272 SFNT families, with two legacy non-SFNT families unsupported. P01.10 aligns Unicode family lookup/deduplication with menu grouping and preserves document precedence through composition. P00.2 shares searchable pickers and omits dot-prefixed families from the menu per the owner’s updated preference; backend lookup remains available. Adobe/dongle activation validation was removed from scope by the owner on 2026-10-09; it was not performed. Notification-driven detection and Windows/Linux memory-font adapters remain open. Cross-platform native validation is deferred to the next milestone; Font Book activation lifecycle remains open. |
| 02 | P0 | Clipboard, input and document reliability | In progress. P02.12 adds macOS Finder-tag/xattr/ACL and Unix ownership preservation before replacement; Linux copies visible xattrs/ACLs through safe descriptor APIs. Metadata errors retain the previous save. Four regressions and all seven gates pass (1,488 tests, 3 ignored; 20 WASM packages); native tagged/ACL Save retains exact metadata and saves the edit. Writer-only Windows/Linux strict Clippy passes. Windows extended metadata and native Windows/Linux execution remain open. [Scope and evidence](docs/pagenor/NATIVE_SAVE_METADATA.md). P02.11 stages/syncs native Save/Save As/Save a Copy before replacement (PG-0217), preserving last saved bytes on partial-write failure and current document/recovery state on refusal. Five regressions, all seven gates (1,484 tests, 3 ignored; 20 WASM packages) and native read-only failure/retry with cleared error pass. Extended file metadata (PG-0218) and native Windows/Linux execution remain open. [Save safety evidence](docs/pagenor/NATIVE_SAVE_SAFETY.md). P02.10 fixes PG-0216 with a Quit-only native macOS release fallback and same-pass text checkpointing before save/recovery. Three regressions (one failing before), all seven gates (1,479 tests, 3 ignored; 20 WASM packages), native first Cmd+Q during ABC-India dead-key input, Cancel/resumed typing and Save/Quit pass. Version remains 0.3.0; native Windows/Linux and broader input-method checks remain open. [Quit behavior and evidence](docs/pagenor/QUIT_SHORTCUTS.md). P02.9 fixes the tracked macOS input callback teardown locally: approved close disables canvas input, and safe AppKit deactivation retains windows through event-loop shutdown. Two new regressions (one failing before), all seven gates (1,476 tests, 3 ignored; 20 WASM packages), native save/cancel/resumed typing and saved-window Close with unfinished ABC-India input pass. Native Windows/Linux and broader input-method execution remain milestone checks. [Shutdown behavior and evidence](docs/pagenor/NATIVE_INPUT_SHUTDOWN.md). P02.8 removes the separate composition preview box and renders unfinished text in the paragraph at the selected font/size without changing the live document. Two new regressions and all seven gates pass (1,473 tests, 3 ignored; 20 WASM packages). The owner confirmed physical VariType typing stays in the line in the rebuilt Mac bundle. Native Windows/Linux/browser checks remain open; the separately observed native Quit callback failure (PG-0215) is addressed by P02.9. P02.7 enables shared native canvas composition/commits without language filtering, with ephemeral rendered preedit and existing command-backed editing/undo. Nine new regressions and all seven gates pass (1,471 tests, 3 ignored; 20 WASM packages). Native macOS ordinary typing and continuous Varitype Telugu entry were inspected after correcting a reproduced per-paint focus-reset failure; native Windows/Linux/browser execution remains pending. [Behavior and evidence](docs/pagenor/KEYBOARD_INPUT.md). P02.1 fixes duplicate external/plain paste undo/journal entries and restores pre-edit selection; Unicode/formatting, replay, host-bridge and CPU UI probes pass. P02.2 retains recovery snapshots across reopen and prevents reused runtime IDs from overwriting pending entries (PG-0203); multiple-entry/failure/retry/cleanup and fresh-process tests pass. P02.3 fixes stale checkpoints after clean undo (PG-0204) and oversized intervals disabling timed saves (PG-0205); seven UI tests, real-time headless scenarios and inspected failure/retry images pass. P02.4 adds final recovery on desktop quit/root close (PG-0206), cancels closing on failure and retries cleanup errors; seven UI tests, six isolated processes and inspected CPU images pass. P02.5 fixes menu/control Copy/Cut missing OS clipboard output (PG-0207); four UI tests and actual bidirectional TextEdit/native Pagenor transfer pass. Native fixture control quit, fresh native recovery and inspected native screenshot pass. P02.6 defaults new native saves/copies/packages/downloads to `.pgnr`, preserves legacy `.pagenor` reading and saved paths, and updates shared routing/platform metadata. Six new regressions and actual macOS suffixless Save/Open pass. Local gate: 854 passed, 3 ignored; 16 WASM packages, Mac bundle and Windows/Linux strict UI-library checks pass. Native installer/file-association testing remains in the milestone matrix. P00.2 ports upstream unsaved-close confirmation, focused macOS Edit routing and typed generic dialogs without replacing recovery ownership. Headless interaction regressions pass; direct native accelerator and browser execution remain unverified. Earlier direct-launch AppKit timeout is recorded; the desktop-launched clipboard fixture now processes frames. Other application transfers, native menu/keyboard delivery, live timer/failure/OS-exit coverage, actual storage failures and native platform matrices remain open. |
| 03 | P0 | Indic corpus and font presets | Planned. Requires stable font discovery, versioned fixtures and font licence/size review. |
| 04 | P0 | Script-aware fallback and composite fonts | In progress. P04.1 adapts #126/#129 composite/generated-label resolution, localized aliases, coverage and nested-object/preflight handling, plus repeated missing-font replacement. Metadata remains bounded, shared and lazy; live catalogue refresh, cached rendering and document precedence are retained. Local gate: 1,157 passed, 3 ignored; 17 WASM packages. Inspected CPU dialogs and pointer replacement/undo/Done pass; Windows/Linux strict UI-library Clippy checks pass. This is partial supporting work; Indic/script corpus gates remain pending. Adobe/dongle validation was removed from scope by the owner on 2026-10-09. |
| 05 | P0 | Indic editing and shaping | Planned. Cluster-safe editing and independent shaping comparisons required. |
| 06 | P1 | Indic composition and language support | Planned. |
| 07 | P1 | Professional typography and page tools | In progress. P07.5 adapts #347 explicit triple-click APIs and Select Line while retaining richer canvas multi-click and quick native input. Final #341–347 integration passes all seven gates: 1,536 tests, 3 ignored; 20 WASM packages. Word/line renders and native temporary-file numbering/Tabs/ruler/selection checks pass; final 0.3.0 bundle installed locally with separate icons. Documents/Codex native font-folder probing stalled; OS/filesystem cause remains unresolved and recorded. Windows/Linux native execution remains pending. 0.3.0, local only. [Details](docs/pagenor/MULTICLICK_SELECTION.md). P07.4 adapts #346 start-page bounds and iterative/saturating page numbering, with hostile-file label safeguards. Final #341–347 integration passes all seven gates: 1,536 tests, 3 ignored, including the additional label safeguard. 0.3.0, local only. P07.3 adapts #343 Tabs commands, panel and style ruler, writer validation and native/IDML repair. All seven gates pass: 1,524 tests, 3 ignored; 20 WASM packages; rendered UI inspected. Version remains 0.3.0, local only. [Details](docs/pagenor/TAB_STOPS.md). P07.2 adapts upstream #341 chapter numbering for documents/books and section-prefix validation. All seven gates pass: 1,507 tests, 3 ignored; 20 WASM packages. Open-document synchronization and safe book writes are covered. Version remains 0.3.0; IDML chapter mapping and native Windows/Linux execution remain separate. [Details](docs/pagenor/CHAPTER_NUMBERING.md). P07.1 adapts the dependent #83/#84/#81/#106/#96 typography/layout group: drop caps/selection, first baselines, wrap/defaults, threading/snapping, family style linking and text/frame formatting, kerning and empty-paragraph mark formatting. Version-2 migration pins prior paragraph defaults using indexed bounded style walks; Pagenor clipboard/recovery and document-scoped fonts remain. Full local gate: 1,118 passed, 3 ignored; 17 WASM packages. CPU panel/layout inspection and Windows/Linux strict UI-library Clippy checks are recorded with the group. Native platform/browser execution and Indic exit gates remain separate. |
| 08 | P1 | Import, export and print | In progress. P08.1 adapts #150/#170 EPS source/previews, Links relinking and editable PowerPoint backend/options/warnings. Bounded actual reads/export structure, atomic relink preparation, document fonts and native migration remain. New saves use format 3. All seven local gates pass: 1,207 tests, 3 ignored, 18 WASM packages; Windows/Linux strict UI-library Clippy checks pass. Inspected CPU dialogs/Links and pointer option changes produce editable slide XML. PostScript interpretation, native PowerPoint compatibility and native platform/browser execution remain milestone checks. P08.2 adds #98 INDD subset Open/Place with visible limitations and bounded conversion. All seven local gates pass: 1,220 tests, 3 ignored, 19 WASM packages; Windows/Linux strict UI-library Clippy checks pass. CPU warning/layout inspection uses a synthetic fixture; real-file compatibility remains unverified. AI supporting feature integration continues locally. |
| 09 | P1 | UI, accessibility and performance | In progress. P09.15 adapts #345 draggable ruler origin/reset, per-pane drag state and single-click preservation. Inspected renders and all seven gates pass: 1,528 tests, 3 ignored; 20 WASM packages. 0.3.0, local only. P09.14 adapts #344 swatch hover/width and Glyphs grid clearance. Two render-geometry regressions, inspected renders and all seven gates pass: 1,526 tests, 3 ignored; 20 WASM packages. 0.3.0, local only. P09.13 adapts #342 numbering window with atomic apply and one-step undo. All seven gates pass: 1,510 tests, 3 ignored; 20 WASM packages. Normal/small/RTL action visibility and rendered window inspected. Version remains 0.3.0; work stays local. [Details](docs/pagenor/NUMBERING_SECTION_OPTIONS.md). P09.12 adapts open upstream #325 with New Document preset tabs/cards, detailed settings and reusable engine presets. Popup Enter/Escape/layering, retained failed Create details, input bounds and persistence have regression coverage. All seven gates pass: 1,500 tests, 3 ignored; 20 WASM packages. Native macOS A4 creation/Save and Recent recall after app restart pass. Version remains 0.3.0 and changes stay local; native Windows/Linux execution remains a milestone check. [Behavior and validation](docs/pagenor/NEW_DOCUMENT_PRESETS.md). P09.11 adds shared font-size presets across the top bar, Character/Properties panels and floating text bar with custom entry preserved. Separate document artwork and corrected native small-icon encoding are packaged for macOS, Windows and Linux. All seven gates pass: 1,474 tests, 3 ignored; 20 WASM packages; eight packaging contracts pass. Native top/Character dropdowns, fresh/original document artwork and Login Items app artwork are verified together; the bundle is installed locally in Applications. Version remains 0.3.0 and changes stay local. [Behavior and validation](docs/pagenor/FONT_SIZE_DOCUMENT_ICONS.md). P09.10 moves About below the right-side artwork and adds matching recent-document preview tiles with a bounded background PNG cache. Four new regressions and all seven local gates pass: 1,462 tests, 3 ignored; 20 WASM packages. Native macOS previews and About interaction pass; Windows/Linux execution remains separate. Version remains 0.3.0; changes stay local. P09.9 adds Welcome Recent Documents and File → Open Recent, hides editor tools/panels on Home, and prompts to save each modified/never-saved document before quitting. Eleven new regressions and all seven local gates pass: 1,458 tests, 3 ignored; 20 WASM packages. Native macOS Welcome, restart persistence, restored editor controls and native recent-file menu inspection pass; Windows/Linux native execution remains separate. Version stays 0.3.0; changes stay local. [Behavior and validation](docs/pagenor/WELCOME_RECENT_DOCUMENTS.md). P09.8 fixes quick canvas clicks/drags. Four UI regressions and all seven local gates pass: 1,447 tests, 3 ignored; 20 WASM packages. Actual macOS drawing, paste, manual threading across pages and `.pgnr` saving pass in the rebuilt development app; native Windows/Linux remain unverified. [Cause and steps](docs/pagenor/MANUAL_TEXT_FLOW.md). P09.7 adapts 23 new proposals across UI, compatibility and multipage composition. All seven local gates pass: 1,443 tests, 3 ignored; 20 WASM packages. CPU UI and interaction/undo/import regressions pass; version remains 0.3.0 and changes stay local. Native Windows/Linux execution remains separate. [Scope and pinned provenance](docs/pagenor/UPSTREAM_EDITOR_PUBLISHING.md). P09.6 completes ten selected UI proposals sequentially. All seven local gates pass: 1,308 tests, 3 ignored; 20 WASM packages. Inspected CPU UI/pointer and interaction/undo regressions pass; native Windows/Linux/browser execution remains separate. Italian #218 is deferred. [Behavior and evidence](docs/pagenor/EDITOR_UI_UPDATES.md). P09.2 adapts nine upstream editor UI proposals with command-backed controls, richer style editors/deletion and stable asynchronous import targets. Full local gate: 972 passed, 3 ignored; 17 WASM packages. Rebuilt macOS UI inspection covers branding, two control rows and character-style sections. P09.3 adds advanced data-merge backends and panel controls from #109/#125, with bounded input/formula/grid/transfer handling. Full local gate: 1,022 passed, 3 ignored; 17 WASM packages. CPU source/grid/scrolled-control inspection and UI command/undo interactions pass. Windows/Linux strict UI-library Clippy checks pass; native execution remains separate. P09.4 adds #128/#118 RTL table defaults/controls, binding story defaults, PDF/A images and typing/story/page contracts. Full local gate: 1,167 passed, 3 ignored; 17 WASM packages. Inspected CPU pointer direction and undo pass, as do Windows/Linux strict UI-library Clippy checks. P09.5 adapts closed #54 with AI transport/credential services, persisted review records and docked/floating review/settings UI. Full local gate: 1,249 passed, 3 ignored; 20 WASM packages. CPU pointer review/undo and native save/reopen/report checks pass. Offline review, bounds and cancellation are tested; live account sign-in/inference and native Windows/Linux credential integration remain unverified. New TLS dependencies require Windows/Linux C cross-compilers absent on this Mac. Native drag delivery and browser execution remain separate validation gaps. Partial branding evidence (P09.1): shared desktop launch splash uses the supplied artwork, independent of whether documents are open/recovered. Two timing/document/recovery tests, inspected CPU renders and an actual macOS splash-to-welcome transition pass; full local gate is 848 passed, 3 ignored, with 16 WASM packages and Windows/Linux strict UI-library checks passing. The phase's broader UI/accessibility/performance gates and native Windows/Linux validation remain planned. |
| 10 | P1 | Cross-platform distribution | P10.3 adapts upstream #131 with owner-branded HiDPI DMG artwork and reproducible Finder layout; local version advances to 0.4.0 with owner authorization. All seven gates pass (1,536 tests, 3 ignored; 20 WASM packages), nine packaging contracts and ShellCheck pass. The layout allows newer Finder tab/path/status bars without changing user preferences. No new GitHub publication. P09.11 packages the supplied document icon independently of app artwork for macOS, Windows and Linux and corrects small ICNS decoding. Apple-native regression and eight packaging contracts pass; native Windows/Linux installation/display remains a milestone check. P10.2 adapts FreeBSD tar packaging, x86_64/aarch64 Flatpak bundles, AppImage zsync and owner download documentation from #132/#135. Version stays 0.3.0. All seven local gates pass (1,308 tests, 3 ignored; 20 WASM packages), plus eight synthetic packaging contracts, ShellCheck and actionlint. Actual new-package creation/install/execution and signing remain milestone-host checks; no publication. [Procedure](docs/releasing.md). Partial local development evidence (P10.1): current macOS executable is bundled with the owner icon through `packaging/macos/dev.sh`; Finder display, native launch, independent macOS icon decoding, signature and CLI version pass. Rebuilding a running bundle is refused. Native macOS, Windows and Linux CI starts in Phase 00; Windows ARM64 unsigned MSI build/install/architecture/CLI-version/uninstall smoke passed in run 37776034034. Release packaging breadth, GUI/file-open, installation and signing gates remain open. |
| 11 | P1 | Public beta and 1.0 | Planned. |
| 12 | P2 | Post-1.0 improvements | Planned. |

Milestones: M0 = 00–02; Indic Alpha = 03–05; Publishing Alpha = 06–08;
Beta = 09–10; 1.0 = 11. No milestone is complete yet.

Next: continue the local Phase 02 native menu/keyboard delivery, other application
clipboard transfers, and live timer/failure/OS-exit and storage matrix, followed by
Phase 00 release checks. Adobe/dongle activation validation is no longer a
pending task or milestone requirement, per the owner’s 2026-10-09 instruction.
Font Book deactivation evidence remains open. Run
the native platform matrix when publishing the next completed milestone. The
Indic corpus remains planned until its font/reliability prerequisites are met.
Open findings and their completion evidence belong in [the issue register](docs/pagenor/ISSUES.md).

All platforms retain the shared Rust core and `unsafe_code = "forbid"`.
New platform discovery belongs behind native adapters; document font scopes,
family/style grouping and lazy font data must remain intact. WASM remains a build gate.

P11.13 progress (12 October 2026): first eight queue items are implemented locally,
including the six related UI adaptations. The UI group passes all seven gates
(2,322 tests, no failures, seven ignored; twenty WASM packages) and native visual
inspection in an isolated synthetic QA profile. The rest of the queue remains in
progress; published 0.6.0 packages and the owner's running session remain intact.

P11.13 graphics group: #519, #528, #550 and #561 are complete. All seven gates
pass with 2,337 tests, no failures and seven ignored; twenty WASM packages. Native
inspection verifies content transforms, tight selection bounds and normal/inverted
saved masks. Native format 4 retains clipping paths and reads prior formats. Twelve
queue items are now complete; color/font and remaining publishing work continues.

P11.13 color/font group (#551, #520, #521, #548, #560): all seven gates passed,
2,345 tests/zero failures/seven ignored, twenty WASM packages. Seventeen queue items
are complete. Table-cell text color, validated swatches, returned object IDs, scoped/lazy
PostScript SVG lookup and exact IDML family/inherited-style handling are recorded in
UPSTREAM_ADOPTION_070.md; the remaining publishing/reliability work continues.

P11.13 import/composition group (#529, #523, #559, #562, #563): all seven gates
pass, 2,359 tests/zero failures/seven ignored; twenty WASM packages. Twenty-two
queue items are complete. Pagenor retains rich contour/side/graphic wrapping and
its anchored text/group support; synthetic wrap/cycle/cache/damage regressions pass.
Owner's running document session remains untouched.

P11.13 paragraph/decoration group (#522, #538, #539): all seven gates passed,
2,361 tests, zero failures, seven ignored; twenty WASM packages. Twenty-five queue
items are complete. Scripts/notes/cells share line-ending normalization; capitalized
settings control uppercase hyphenation; native underline pixels are continuous.
A section-marker edit regression additionally covers neighbor anchored-wrap caches.

P11.13 incremental UI/reflow group (#459, #478, #468, #473): all seven gates pass,
2,383 tests/zero failures/seven ignored; twenty WASM packages. Twenty-nine queue
items are complete. Native split-pane/scrollbar and layout-target screenshots were
inspected. Left/right masters remain independent by default; existing IME, clipboard,
validation and shutdown paths remain. Only synthetic QA documents were used.


P11.14 (13 October 2026): PageMaker high-byte loss reproduced in all three helper
outputs. Unmodified MPL-2.0 libpagemaker built with unsigned char recovers 25,865
source bytes. Rust decoding and native round-trip regressions pass. Anu 7 source/font
version is owner-confirmed. Original Type 1 encoding/outlines in twelve private
document-scoped fonts now display text with owner-reported 99% accuracy.
Four shared-story groups now flow once through 31 frames on five recovered pages.
All five embedded TIFFs render (including palette TIFF) and survive native reopen.
All seven gates pass: 2,582 tests/zero failures/seven ignored, twenty WASM packages.
Separate genuine-file round trip and native visual inspection pass; original text/runs,
image payloads and helper item order are retained. Exact layout/metrics, missing fonts
and native Windows/Linux helper execution remain open.
Local 0.7.0 work, preserving the current session and published releases;
[notes](docs/pagenor/PAGEMAKER_LEGACY_BYTES.md).


P11.15 (13 October 2026), local 0.7.1: the owner confirms the original P65 has
28 pages, so the earlier five-page record is partial. Read all referenced page
containers and verify source/emitted counts; expose sourcePages/pageCountVerified.
V2 hex transport restores the original terminal 0xE8 vowel byte lost through the
helper's UTF-8 interface. Accept absent bitmap continuation and bounded 16 MiB
graphic events, while retaining existing stream/pixel/text limits. Preserve one
zero-height source text frame unchanged, with layout/native-reopen regressions.
The new copy has 28 pages, 169 frames, 110 stories, 53 embedded TIFFs and twenty-two
private source font families. Source hash, image payload hashes and helper item
order are verified. All seven gates pass: 2,586 tests/zero failures/seven ignored;
twenty WASM packages. All 28 native pages render; first/last and the corrected
contents line are inspected. Existing documents/fonts/app sessions remain intact.
Native Windows/Linux helper execution and public release remain pending;
[notes](docs/pagenor/PAGEMAKER_COMPLETE_IMPORT_071.md).
