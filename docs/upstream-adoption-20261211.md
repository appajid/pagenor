# Local upstream adaptations — 11 December 2026

Base: `301ba3d`. App version 0.15.1; native format 9. UI first; all work is local and leaves the running Mac session untouched. Windows/Linux behavior is covered by portable tests and build checks; native UI validation on those systems remains separate.

| Task | PR | Adaptation | State |
|---|---|---|---|
| P11.56 | [#4045](https://github.com/storytold/designcraft/pull/4045) | fix(ui): adjust key presses through Layout::adjust for non-US layouts (#2409) | Implemented; gates recorded below |
| P11.57 | [#3986](https://github.com/storytold/designcraft/pull/3986) | feat(ui): add horizontal and vertical scale fields to the Character panel (#3963) | Implemented; gates recorded below |
| P11.58 | [#3964](https://github.com/storytold/designcraft/pull/3964) | Double-click the Zoom tool for Actual Size and the Hand tool for Fit Spread | Implemented; gates recorded below |
| P11.59 | [#3956](https://github.com/storytold/designcraft/pull/3956) | Drag a swatch onto an object to fill or stroke it | Implemented; gates recorded below |
| P11.60 | [#3957](https://github.com/storytold/designcraft/pull/3957) | Drag swatches to reorder them in the Swatches list | Implemented; gates recorded below |
| P11.61 | [#3989](https://github.com/storytold/designcraft/pull/3989) | Tables: show non-printing cell gridlines when borders are disabled (#3954) | Implemented; gates recorded below |
| P11.62 | [#3993](https://github.com/storytold/designcraft/pull/3993) | Guides: show distance between selected parallel guides in W/H (#3805) | Implemented; gates recorded below |
| P11.63 | [#3758](https://github.com/storytold/designcraft/pull/3758) | Text wrap: draw visual outline showing offset spread (#3483) | Implemented; gates recorded below |
| P11.64 | [#3996](https://github.com/storytold/designcraft/pull/3996) | Find/Change: add special-character pickers for Find and Change fields (#3231) | Implemented; gates recorded below |
| P11.65 | [#3997](https://github.com/storytold/designcraft/pull/3997) | Preflight: add toggle to disable live background preflight (#3947) | Implemented; gates recorded below |
| P11.66 | [#4018](https://github.com/storytold/designcraft/pull/4018) | Rectangle dialog: keep OK disabled until Width and Height parse | Implemented; gates recorded below |
| P11.67 | [#4017](https://github.com/storytold/designcraft/pull/4017) | Fit New Window inside the screen it opens on | Implemented; gates recorded below |
| P11.68 | [#3949](https://github.com/storytold/designcraft/pull/3949) | fix(export): the remembered PDF name is the file's, not the open's - #3844 | Implemented; gates recorded below |
| P11.69 | [#3959](https://github.com/storytold/designcraft/pull/3959) | Compose cache: keep stories with cross-references and running headers after unrelated edits | Implemented; gates recorded below |
| P11.70 | [#4008](https://github.com/storytold/designcraft/pull/4008) | Autoflow: stop adding pages when the text can't fit anywhere | Implemented; gates recorded below |
| P11.71 | [#4015](https://github.com/storytold/designcraft/pull/4015) | Open documents whose story threads a deleted frame, keeping its text unplaced | Verified existing coverage; gates recorded below |
| P11.72 | [#2715](https://github.com/storytold/designcraft/pull/2715) | IDML import: a bullet stored as a symbol-font glyph opens as its character | Implemented; gates recorded below |
| P11.73 | [#3738](https://github.com/storytold/designcraft/pull/3738) | Tables: a page number in a cell on a document page shows its page, not # (#3730) | Implemented; gates recorded below |
| P11.74 | [#3740](https://github.com/storytold/designcraft/pull/3740) | Lists: numbering carries on past paragraphs and tables outside the list (#3732) | Implemented; gates recorded below |
| P11.75 | [#3743](https://github.com/storytold/designcraft/pull/3743) | Compose: a number in a small round frame is set instead of overset (#3734) | Implemented; gates recorded below |
| P11.76 | [#4006](https://github.com/storytold/designcraft/pull/4006) | EPUB, HTML and text export: keep cross-references and list numbers/bullets | Implemented; gates recorded below |
| P11.77 | [#4001](https://github.com/storytold/designcraft/pull/4001) | feat(print): preview the sheets in Print and Export PDF | Implemented; gates recorded below |

## P11.56 — #4045

Command punctuation accelerators resolve through physical punctuation positions while logical letters, plain text, AltGr and composition retain their existing routing. Regression cases cover Mac and Control-based platforms, raw-key consumption, native-menu fallback, and canvas typing without changing story text.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3437 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.56-ci-verified.log`.

## P11.57 — #3986

The Character panel exposes independent horizontal and vertical glyph scales as percentages, with presets and accessible names, through the existing type.char command. Stacked rows keep both controls usable in narrow docks; virtual editor regressions check independent edits, undo, document-bound drafts and narrow-panel bounds.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3440 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.57-ci-layout.log`.

Visual evidence for P11.57: `P11.57-character.png`, rendered offscreen from synthetic Latin text. Both percentage editors and preset dropdowns fit the dock; ordinary CI remains GPU-independent.

## P11.58 — #3964

Plain double-clicks on the Zoom and Hand tools invoke the existing Actual Size and Fit Spread commands. Single clicks and modified tool gestures retain their behavior; a virtual full-window regression checks tool selection, unchanged single-click zoom, and command-equivalent double-click results.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3441 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.58-ci-verified.log`.

Visual evidence for P11.58: `P11.58-actual-size.png` (100%) and `P11.58-fit-spread.png` (whole spread). These render the command outcomes; the virtual-window regression verifies the pointer double-click bindings.

## P11.59 — #3956

Swatches can be dragged onto an editable canvas object: its visible edge targets the stroke, its interior the fill. Shared stroke geometry follows caps, joins, dashes and arrowheads. Drops respect hidden/locked objects, covering UI and source-document identity, retain selection, and apply through one undoable object command.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3445 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.59-ci-final.log`.

Visual evidence for P11.59: `P11.59-before-drop.png`, `P11.59-after-drop.png`, `P11.59-after-undo.png` from the real egui row drag in `P11.59-shot-drag.jsonl`. The first frame gained the swatch while the second retained selection; one undo restored the original fill. Geometry fixtures explicitly fit their synthetic viewport.

## P11.60 — #3957

Swatches move before another swatch, into a color group or back to the top level through a single undoable swatch.move command. The UI shows drop markers, keeps special colors pinned, and rejects foreign-document drags. Input types and budgets are validated before mutation; regressions cover ordering, grouping, undo and atomic refusals plus an actual virtual row drag.

Offscreen verification: the actual palette drag moves Violet before Drop Blue, and one undo restores Drop Blue / Amber / Violet; screenshots `P11.60-after-order.png` and `P11.60-after-undo.png` were inspected.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3448 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.60-ci-verified.log`.

## P11.61 — #3989

Borderless table cells now retain nonprinting editing boundaries, including merged and RTL cells, nested clipping, inherited masters and anchored tables. Reuse resolved border geometry, cull offscreen content and bound clipping subdivision and nested work; normal-mode Frame Edges controls visibility. Printed and raster artwork retain only actual borders.

Offscreen verification: inspected `P11.61-gridlines-normal.png` and `P11.61-gridlines-preview.png`: all borderless cells show blue boundaries only in Normal mode. The separate partial-border images confirm that real black borders remain in Preview while only missing edges get editing aids.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3452 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.61-ci-final.log`.

## P11.62 — #3993

Selected parallel ruler guides now show their span as W or H in the axis ruler units across Control, Properties and Info. Add bounded transient guide selection, Shift-click highlighting, click-without-move protection, and atomic Delete/undo; object/text/blank-canvas selection clears guide state. Keep object-only commands disabled for guide selections.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3459 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.62-ci-readable.log`.

Offscreen verification: inspected P11.62-guide-width.png and P11.62-guide-height.png; Control and Info show readable 25.4 mm and 1 in values. Properties uses the same read-only measurement helper; it has no editable draft or spinner. Regression coverage includes real Shift-clicks, Delete and Backspace with undo, mixed-selection clearing, page-identity changes and view-scoped interrupted drags. No native app windows or user documents were touched.

## P11.63 — #3758

Text-wrap boundaries are shown as nonprinting canvas outlines in Normal mode when Frame Edges is enabled or the object is selected. Preserve existing composition clearance semantics and document data. Bound offset geometry and per-pane weak-document caches; include inherited masters and anchored objects.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3480 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.63-ci.log`.

Offscreen verification for P11.63: inspected `P11.63-wrap-normal.png` and `P11.63-wrap-preview.png`. The thin outer boundary follows the ellipse with 18 pt clearance in Normal mode and disappears in Preview. Geometry tests cover concavity, holes, open paths and clipping; additional regressions cover bounded subdivision, nested transforms, selection/visibility and document-cache isolation. Composition remains unchanged; the displayed contour is an editing illustration with a finite bounding-box fallback for excessive complexity.

## P11.64 — #3996

Find/Change gains compact special-character pickers for Text and GREP fields. Decode caret codes once, preserve unknown tokens and Unicode, escape dangling prefixes and replace the selected field text. Bound capture expansion and normalized replacement bytes across the document before committing edits; filtered-out matches do not consume the replacement budget. Preserve existing EOF formatting and undo.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3487 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.64-ci-focus.log`.

Offscreen verification for P11.64: inspected `P11.64-find-change.png` and `P11.64-special-picker.png`. Both compact picker buttons fit their field rows, and the complete menu (paragraph/line breaks, tabs, page markers, spaces, dashes, bullet and nonjoiner) fits the synthetic screen. Keyboard and selection behavior is covered separately by the virtual interaction regression. No native app window was opened or replaced.

Interaction verification for P11.64 found and fixed loss of keyboard focus after choosing a token. The editor now remembers its focused selection while the popup owns focus and restores the caret after the menu closes. The unchanged Unicode / Select All / Tab / Escape regression passes both alone and in the complete workspace suite.

## P11.65 — #3997

Live preflight has a persisted application-wide toggle in the Preflight panel and status-bar context menu. Disabling clears cached verdicts and queued checks; an in-progress check may finish but its result is discarded. An atomic worker-lifetime guard prevents overlapping workers during rapid re-enabling. Explicit preflight.run remains available.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3490 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.65-ci.log`.

Offscreen verification for P11.65: inspected `P11.65-preflight-off.png` and `P11.65-preflight-on.png`. The disabled state clears verdict rows and shows Preflight off in both panel and footer; re-enabling restores the checked control and the current green No errors verdict. The controlled-worker regression separately checks cancellation and rapid toggling.

## P11.66 — #4018

Rectangle creation now validates both dimensions, disables OK and blocks Enter while either is invalid. Direct confirmation preserves the dialog and returns an error rather than silently substituting 72 pt. Existing ruler units and explicit measurement suffixes are preserved.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3491 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.66-ci-selector.log`.

Offscreen verification for P11.66: inspected `P11.66-rectangle-invalid.png` and `P11.66-rectangle-valid.png`. Invalid text shows an inline explanation and disabled OK; correcting the width to 2 in enables OK and confirmation creates the frame. The virtual interaction regression separately exercises Enter and direct confirmation refusal.

## P11.67 — #4017

Second document windows choose a monitor-aware initial size and position once per open. The native host supplies monitor bounds in egui points, including scaled and offset displays. Unknown bounds keep platform placement. Since the pinned host has no portable work-area API, placement conservatively reserves space for desktop chrome; it does not claim an exact taskbar or Dock work area. Synthetic monitor and viewport tests cover scaling, offsets, cached placement and reopening.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3493 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.67-ci.log`.

Offscreen verification for P11.67: inspected `P11.67-second-window.png`. The embedded fallback displays the second document canvas, title, rulers and both scrollbars within the synthetic screen. Monitor geometry and one-time initialization are checked separately by pure and virtual-viewport regressions; no native window was opened.

## P11.68 — #3949

Remember PDF filenames by canonical native source path, with separate open-document identities for unsaved and virtual sources. Resolve identity after successful source I/O, never during painting. First save transfers an unsaved name; Save As creates a distinct identity. Capture identity when asynchronous export starts, including first-save settlement, so late completion belongs to its source. Retain a bounded session-only file-name cache across close/reopen, and remove closed unsaved names.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3497 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.68-ci-progress.log`.

Offscreen verification for P11.68: the synthetic save/export/close/reopen sequence completed without errors. `ui.inspect` reports `_pdfFileName: P11.68-chosen-name.pdf` after reopening the source. Inspected `P11.68-pdf-name-reopen.png` for the unchanged export controls; filename suggestions are verified in the inspect log and native I/O regressions, without opening a native save picker. Only task-owned test files were used.

Completion verification for P11.68: the controlled first-save / close-before-completion regression passes both independently (`P11.68-completion-regression.log`) and in the full workspace suite, using the existing progress-aware completion helper. Production progress and completion behavior is preserved.

## P11.77 — #4001

Print and PDF export dialogs gain an exported-sheet preview with previous/next navigation, using the same range, spread, marks, conformance and print-order parsing as export. Native rendering runs on one bounded background worker with debounce, cancellation and stale-result checks; document/font snapshots and textures are released when finished or closed. Preserve the selected sheet during font-only refresh. Budget chosen artwork, including PDF content-box measurements, before decoding or rasterizing; excessive previews report an explicit limitation while export stays available. Browser and book previews show an unavailable hint. Preview never writes the requested output path or submits a print job, and keeps existing PDF progress/completion behavior.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3503 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.77-ci-crops.log`.

Offscreen verification for P11.77: inspected `P11.77-pdf-first.png`, `P11.77-pdf-second.png` and `P11.77-print-even-gray.png`. An actual pointer click advances the PDF preview from Sheet 1 of 3 to Sheet 2 of 3, showing distinct page artwork and crop marks while preserving the custom preset. Even Pages with Reverse and Grayscale produces the second physical page as Sheet 1 of 1 in Print. Controls and footer remain visible. Only synthetic offscreen documents were used; no printer job or native window was opened.

Pipeline verification for P11.77: selected previews pass their budgeted asset set into PDF content-box resolution. A measured-resolver regression proves unselected PDFs are never inspected, selected crops are resolved on a private copy, and ordinary full exports retain their previous all-assets behavior.

Targeted fresh-binary validation also passed both preview UI regressions: virtual PDF/Print navigation and lifecycle/font-refresh behavior, plus controlled worker cancellation and scoped-font lifetime. See `P11.77-preview-regressions-isolated.log`.

## P11.69 — #3959

Reuse page-independent cross-reference compositions and semantic running-header and destination signatures when their resolved values are unchanged. Keep font scope/generation, section, style, wrapping and nested-variable dependencies; bounded semantic analysis falls back to conservative invalidation for excessive input. No document format change.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3507 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.69-ci.log`.

## P11.70 — #4008

Unify normal and primary autoflow progress tracking, stop stalled or alternating layouts, and count continuing table body rows as forward progress. Preserve original blank pages and frames; remove only newly created empty tail content. A bounded private probe distinguishes impossible fitting from a genuinely exhausted page budget; overset source text stays intact. Already-fitting stories skip tail-cleanup composition when no frames or pages were created.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3510 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.70-ci-rebuilt.log`.

## P11.71 — #4015

Verified existing local implementation e504ac9 (P11.25) against upstream #4015. Native ZIP and legacy JSON loading both repair stale frame threads before validation, preserve all unplaced story text, and derive legacy vertical type from the first surviving owned frame. Grouped, parent-page and anchored frame ownership remains covered. Retain the existing implementation; no duplicate production code or format migration.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3510 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.71-ci.log`.

## P11.72 — #2715

Resolve IDML symbol-font bullet glyph IDs through the exact original face and verify the chosen scalar by shaping it back to that glyph. Keep inherited and follow-text font/style behavior, existing Unicode bullets and unrelated private-use characters; missing or ambiguous mappings warn and use • in the text font without changing body text. Load adjacent Document Fonts before parsing under a private scope whose guard transfers to the opened document. Bound face lookups, reverse-cmap candidates and secondary style-definition copies; excessive inherited lookup metadata produces an import warning. The shared import resolver is ready for converted metadata; this does not add missing binary INDD bullet-record extraction. No format migration or font assets added.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3515 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.72-ci.log`.

## P11.73 — #3738

Table cells inherit the actual host frame's page name, section marker, side and absolute page context, with an explicit ComposeOptions page still taking precedence. Re-layout page-dependent cells and repeated headers for each destination fragment while preserving measured row geometry. Keep page-start constraints local to the cell measurement frame and bound nested dependency walks. No source text or table structure changes.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3520 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.73-ci-frame-move.log`.

Integration correction for P11.73: the new moving-table regression exposed an older local early exit when a row was taller than the first empty frame. Continue through the finite remaining columns/frames so a taller destination can receive it; retain overset when no destination fits. Keep the upstream short-frame fixture and all content assertions. The first validation attempt was stopped after the fresh-binary failure (`P11.73-table-page-regressions.log`); corrected gates are recorded below.

Targeted correction verification for P11.73: all five fresh-binary regressions pass unchanged, including the formerly failing short-frame move, repeated headers, spine-side alignment, local page-start constraints and cell footnotes. See `P11.73-table-page-regressions-frame-move.log`.

## P11.74 — #3740

Continue default list numbering through non-list paragraphs and tables while retaining explicit restarts and named-list scopes. Share paragraph-label and tracked-deletion rules between composition and cross-reference values, skip genuinely empty/deleted paragraphs, and count named table anchors without emitting labels for them. Preserve PDF list structure and visible continued numbers; source text and document format remain unchanged.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3522 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.74-ci-restart.log`.

Local API adaptation for P11.74: the restart regression sets `ParaAttrs.start_at` to `Some(Some(7))`, matching Pagenor's explicit-override representation. The initial compile-only attempt is retained as `P11.74-ci.log`; corrected full validation is recorded in this section.

Targeted verification for P11.74: both new numbering regressions and the tagged-PDF visible-number/structure regression pass against fresh binaries. This covers table interruptions, named/deleted/empty paragraphs, explicit restart values, and the continued visible number 2 in separately tagged lists. Evidence: `P11.74-list-regressions.log`.

## P11.75 — #3743

Fit short text in shaped frames using bounded interior band intersections instead of imposing the external-wrap minimum width on the frame itself. Keep external text-wrap sliver and drop-cap rules intact. Build transient closed outlines through the existing bounded geometry helper; excessive or invalid shape complexity yields overset instead of falling back to a bounding rectangle outside the clipping path. No document-format change.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3525 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.75-ci-restart.log`.

Integration refinement for P11.75: use Pagenor's `Shape::Oval` in the two upstream-adapted fixtures. Intersect sorted disjoint interior spans with a linear two-pointer walk, avoiding quadratic work for many separate counters. A third regression verifies hole clipping across the full glyph band and same-direction nonzero winding. The initial compile-only attempt is retained in `P11.75-ci.log`; corrected validation is recorded in this section.

Targeted verification for P11.75: all three fresh-binary regressions pass. A short number fits its round frame while an external-wrap sliver remains blocked; excessive shape complexity yields overset; reversed counter rings keep holes clear across the full glyph band while same-direction rings follow nonzero winding. Evidence: `P11.75-shape-regressions.log`.

Broader verification for P11.75: the entire fresh composition test binary passed early (327 passed / 0 failed / 1 existing ignored, 2.37 seconds), covering ordinary wrap, vertical type, footnotes and tables as well as the three new cases. Evidence: `P11.75-compose-regressions.log`. The full workspace gates remain required before commit.

## P11.76 — #4006

Checked Text Only, RTF, HTML and reflowable EPUB exports retain generated cross-reference text and composed destination page names, continued list numbers and bullets, including original marker font/style. Share bounded destination/label/visible-text metadata through nested table cells; skip merged followers and preserve unrelated legacy private-use characters, Unicode and source formatting. RTF uses a single-pass transient projection and the existing formatter with streamed resolved runs; HTML/EPUB reuse the existing image/media writer and retain language, RTL and export-tag styling. Budget failures propagate before atomic destination writes, without source edits or silent truncation. Share compact metadata counting with semantic cache eligibility so ordinary books stay eligible for reuse. Retain compatibility String APIs and the existing tagged/fixed-layout paths; no format migration, new font assets or font-embedding framework.

Validation: all seven `cargo xtask ci` gates passed (fmt, workspace check, Clippy with warnings denied, 3535 tests passed / 0 failed / 7 ignored, assets, layers and WebAssembly). Local log: `P11.76-ci-restart.log`.

Validation refinement for P11.76: simplify the bounded expansion parser's redundant `Some(...?)` wrapper as required by Clippy. Its `Option<&str>` result and failure behavior remain identical. The first compile/Clippy attempt is retained as `P11.76-ci.log`; corrected full validation is recorded in this section.

The next Clippy pass also removes an unnecessary borrow from the extracted shared HTML-document writer. `xml_text` now receives its existing `&str` directly. The second failed attempt is retained as `P11.76-ci-restart-needless-borrow.log`; no output behavior changes.

Targeted verification for P11.76: all ten new regressions plus the strengthened existing 500-paragraph cache regression pass against fresh production test binaries. Text Only, RTF, HTML and reflowable EPUB retain generated references and labels; marker fonts/private glyphs and nested table text are covered. Engine tests share composed destination page names across formats, preserve the source document, and leave existing destination bytes intact on checked export failures. The real long-document test confirms an unrelated story edit reuses the cached reference-source composition. Evidence: `P11.76-generated-regressions.log`.
