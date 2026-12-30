# Pagenor changelog

## Unreleased

- Keep text beside a table out of its paragraph.
- Renaming or deleting a condition reaches notes and styles.
- Merge Layers moves grouped and anchored objects too.
- Unlinked files with different names stay separate.
- Open documents in which two objects share an id.
- IDML conditions with spaces in their names stay on their text.
- Do not overwrite a book changed in another session.
- Copied and moved content keeps its colours, links, ids and text.
- Deleting a swatch in use keeps the colour.
  [Sources, scope and checks](docs/upstream-adoption-20261228.md).
- Tracking, justification (also of a line with one long word), wrapping and the
  caret no longer split Indic conjuncts, and the Composer menu lists all four composers.
  [Scope](docs/world-ready-composer.md).
- New Plug-ins menu. Its first plug-in, Natural Spacing, evens out wide word gaps
  in justified text by opening the letters a little. [Scope](docs/plugins.md).
- A word wider than its column no longer leaves a blank line beside it.

## 0.16.0 — desktop preview, 2026-12-12

- Package the accumulated local editor and publishing changes, including the
  22 reviewed December items: output-sheet previews, character scale controls,
  swatch drag/reorder, guide measurements, table gridlines, wrap outlines,
  special-character pickers and a live-preflight toggle.
- Improve autoflow, cross-reference cache reuse, destination-page table values,
  continued list numbering, shaped-frame fitting, imported symbol bullets and
  generated text/list labels in text, RTF, HTML and EPUB exports.
- Retain byte-preserving PageMaker import in Mac and Windows packages, Windows
  upgrade/shortcut/Finish behavior, PDF progress/completion, original text/font
  meaning, `.pgnr`, owner icons and native/scoped fonts.
- Advance only the application version for this distribution group. Native
  format, external dependency pins and the unsafe-code prohibition are retained.
- Publish fresh Mac/Windows/Linux packages only after native quality, packaging
  and installer gates pass. Existing releases remain immutable.
  [Release scope, updating and validation limits](docs/releases/0.16.0.md).

## 0.14.1 — desktop preview, 2026-11-11

- Require version-matched release notes before publication and ship software,
  provenance and owner-brand notices inside the Mac GUI bundle.
- Reject QR merge placeholders on standalone generated codes, which would retain
  their old visible path. Apply the same check to QR-generator field binding.
- Preserve valid empty frames, frames containing codes, hyperlink placeholders,
  per-record vector content, unchanged templates and undo/redo.
- Six generated-document regressions cover both entry points and atomic errors.
  All seven gates pass: 3,163 tests, zero failures, seven existing skips and twenty
  WASM packages. Native format 8 and dependencies remain unchanged. Desktop
  packages are published only after native platform and installer gates pass.
- [Source pin, checks and compatibility notes](docs/qr-merge-adoption-20261111.md).

- Published Mac/Windows/Linux packages after native quality and installer checks.
  All 20 payload downloads match their manifests; source integration is merged.
  [Completed distribution](docs/releases/0.14.1.md#completed-distribution).

## 0.14.0 — local milestone, 2026-11-11

- Recover text from native documents with stale/deleted/foreign frame references.
- Wrap Find Next once from the caret, reveal document/master matches and retain
  Find-field focus when Enter advances the search.
- Select and edit nested group children; drill down on double-click and return to
  the previous tool or parent group with Escape.
- Retain empty-frame fitting through native/IDML saves and apply it on placement.
- Add Keep with Previous to layout, IDML, paragraph styles and Type → Keep Options.
- Keep marks attached across paint changes and preserve kerning/joining across
  feature switches, retaining Pagenor’s native/scoped fonts and Indic input.
- Warn about white/Paper overprint settings on printed objects; existing PDF
  overprint export limitations remain reported.
- Relink or reveal an individual image placement while preserving other uses,
  geometry, undo, async status checks and color/ICC information.
- Native capability 8 protects the new saved settings. Local source only;
  all seven gates pass (3,157 tests, seven existing skips; twenty WASM packages).
  Five offscreen views inspected; Windows/Linux shared-library checks pass.
  [Source pins, checks and limits](docs/queued-adoption-20261111.md).

## 0.13.1 — local fixes, 2026-11-11

- Adapt 33 reviewed fix scopes; preserve existing actual-caret Text Frame Options.
- Fix master-spread Layers contents, Color Picker height/component persistence,
  text-thread endpoints and port cursors, and selected complex-script marks.
- Keep resized pages/masters when Document Setup changes bleed or equivalent units.
- Correct IDML cell insets/orphan anchored stories, RTF header/footer variants,
  signed XLSX/data-merge inputs and scalar custom variables.
- Use compact native JSON; charge failed archive reads; bound nested SVGs, GREP,
  named-font instances, imported style names, table splits and log records.
- Correct small gradient, Lab hue, cross-reference and path bounds/selection cases.
- Keep native format 7, dependency version pins, `.pgnr`, owner icons, scoped fonts
  and inline Indic input. Local only; all seven gates pass (3,089 tests, seven existing skips; twenty WASM
  packages). Three offscreen views inspected; Windows/Linux library compile checks pass.
- [Per-proposal provenance, decisions and limits](docs/upstream-adoption-20261111.md).

## 0.13.0 — local milestone, 2026-10-31

- Adapt 38 reviewed proposal scopes, including six older queued editor items.
- Add formatting Find/Change and bounded GREP, background link checks and richer
  link details, Copy Path, Show in Folder and warning-frame navigation.
- Add document-bound asynchronous native file dialogs and safe deferred Save/Quit.
- Add master-side resizing, page history, World-Ready composer identities,
  Duplicate Layer and independent nested copy identifiers.
- Improve existing-page Autoflow, spanning tables, footnotes and composition caching.
- Add native book TOCs, stale-export checks, chapter reordering, book covers and
  spine resizing; add queued image placement, grids and contact sheets.
- Bound raster decoding/proxy/thumbnail caches, release encoded bytes after closing
  documents, load UI fallback fonts on demand and avoid unchanged recovery writes.
- Advance native capability to 7 while retaining older document reading, `.pgnr`,
  Pagenor icons, Indic input and scoped/lazy fonts.
- All seven local gates pass: 3,053 tests, zero failures, seven existing skips;
  twenty WASM packages and twenty-two inspected offscreen views. Native
  Windows/Linux execution and interactive OS dialog validation remain pending.
- [Source pins, adaptation notes and limits](docs/upstream-adoption-20261031.md).

Version 0.6.0 is a desktop development preview with native Windows/Linux packages
and a universal Mac build. GitHub release notes record the available artifacts,
completed checks and remaining interactive/signing validation.

## 0.6.0 — desktop development preview, 2026-10-12

- Add installed Indic and other interface font fallbacks, refreshing with activated fonts.
- Repair malformed copied note references and isolate live app recovery checkpoints.
- Extend atomic writes to exports, snippets, books, libraries, swatches and MCP/CLI images.
- Preserve fractional placed graphic sizes, same-style paragraph spacing and single-page masters.
- Add optical margin alignment, interactive command search, Presentation shortcuts,
  Option/Alt wheel zoom and corrected centered resize gestures and selection arrows.
- Add expanded font picker, theme favorites, Document Setup presets and explicit mixed-frame edits.
- Add styled Markdown placement, custom IDML wrap paths, ICC registration foundations,
  vector PDF content bounds, RTL extraction fixes and case-insensitive CLI output formats.
- Improve tool cursors, incremental text repaint bounds and document-unit guide/margin dialogs.
- Preserve current owner sessions and inline Indic input while processing canvas events in order.
- Complete the twenty UI-first proposals through #491; record broader-queue and distribution limits. [Change and source notes](docs/pagenor/UPSTREAM_ADOPTION_20261012.md).
- Add native Windows/Linux milestone release builds, MSI installation and file
  association checks, Linux/Flatpak smoke tests and portable HTTPS/path fixtures.
  Fix WiX duplicate legacy-extension registry entries while retaining document icons.
- Correct extended Windows/UNC IDML links and isolate HTTPS fixture trust from
  production. Verify Windows install, file associations/icons, PDF export and
  uninstall on all three architectures, plus native Linux/Flatpak execution.
- Ship matching universal Mac packages; retain signing/interactive validation
  limits. [Distribution evidence](docs/pagenor/DESKTOP_RELEASE_060.md).

## 0.5.2 — local development, 2026-10-11

- Add one/two-column switching to the right panel toolbar, with pinned chevrons
  and a Window menu command. Remember the independent choice in preferences and
  custom workspaces; preserve grouping, scrolling and docking.
  [Right toolbar notes](docs/pagenor/RIGHT_TOOLBAR_COLUMNS.md).

- Expose Master Pages with live thumbnails, direct left/right master editing,
  shared header/footer and current-page-number frames, and page settings dialogs.
- Inherit master guides for drawing/snapping and shared margins/columns by page
  side, including book binding and repagination. Preserve explicit local settings.
- Persist the selected default master for document growth and correct guide/dialog
  targeting while editing masters. Retain native document and master item overrides.
- Preserve the document canvas view when switching to/from masters. Keep the owner’s
  current app session open; local build and validation only.
  [Usage and change notes](docs/pagenor/MASTER_PAGES.md).

## 0.5.1 — local editor usability, 2026-10-11

- Keep the workspace open when the document window's close button is used; close
  the active document with the existing unsaved-changes question and return to
  Welcome after the last document. Explicit Quit retains save-all and shutdown.
- Widen the right-hand panel icon bar to 44 pixels with 32-pixel controls.
- Widen both canvas scrollbars to 16 logical pixels and increase thumb contrast.
- Select table cells with the Arrow tool; drag or Shift-click to extend the range.
  Cmd/Ctrl-click selects the enclosing frame; double-click enters text editing.
- Expose horizontal/vertical cell borders, weight, swatch colour, tint, stroke type,
  gap colour and cell fill in the Table panel, using existing undoable commands.
- Group panel menus and the right-hand icon rail by function. Newly opened panels
  stack vertically; long stacks scroll. Add visible close controls, menu toggles,
  and Arrange Vertically for existing custom docks. The AI Assistant shares the
  vertical dock; existing floating-window preferences remain.
- Raise the bottom status bar from 17 to 28 pixels with larger page navigation
  and error text. Preserve `.pgnr`, branding, inline input and safe Rust layering.
- This is a local development build; native Windows/Linux runtime checks and
  GitHub publication remain milestone work.

## 0.5.0 — local development, 2026-10-11

- Complete the selected 47 non-CJK upstream changes plus two prerequisite changes,
  with pinned source credits and per-change adaptation notes.
- Add shared panel docking, System appearance, canvas scrollbars/context menus,
  layer/object reordering, live frame corners and direct graphic movement.
- Expand paragraph style/local formatting: tabs, borders/shading, list expressions,
  split columns, table stroke gaps/dashes, inherited effects and text-wrap contours.
- Improve grouped/content wrapping, small-cap PDF metadata, RTL extraction, optical
  kerning, No Break justification, terminal paragraph leading and RTL parent pages.
- Deduplicate same-source assets while retaining independent relink paths; compact
  native saves and retain all placed asset uses in links/package output.
- Improve graphics startup/fallback, oversized texture handling, native printing,
  IDML package/font/crop metadata, packaging coverage and Russian captions.
- Preserve `.pgnr` and legacy document compatibility, native format 3, inline Telugu
  input, scoped/lazy system fonts, Welcome/recent documents and distinct owner icons.
- Keep new CJK work and Italian deferred. This local checkpoint is not a published
  or signed/notarized cross-platform release; native Windows/Linux checks remain.

See [per-change notes](docs/pagenor/UPSTREAM_EDITOR_ADOPTION.md).

## 0.4.0 — local development, 2026-10-11

- Add Welcome recent-document thumbnails, File → Open Recent, contextual editor
  tools, About placement and save prompts for every open document on quit.
- Improve custom keyboard/IME text entry on canvas, including inline Telugu
  composition, quick mouse input and manual text threading across pages.
- Add shared font-size presets and separate document icons across the packaging
  targets, preserving the owner’s app icon and `.pgnr`/legacy file compatibility.
- Add New Document preset cards/settings; chapter and numbering-section options;
  Tabs panel and paragraph-style tab controls; bounded page numbering;
  swatch/Glyphs improvements; draggable ruler origin; word/line multi-click selection.
- Preserve native-save metadata and staged-save reliability improvements.
- Adapt the upstream v0.5.0 installer contribution (#131) with Pagenor artwork,
  HiDPI background, reproducible Finder layout and versioned package filenames.
- Audit all 71 upstream v0.6.0 changes and adapt SVG installed/document font
  resolution with scope-aware screen/PDF caches; mixed-gradient export; built-in
  PDF/X-4 CLI checks; missing-image warnings; facing-page merge regressions;
  installed CLI MCP guidance; and tar-only Linux RISC-V cross packaging.
- Keep document format 3, shared Rust architecture and `unsafe_code = "forbid"`.
  Native Windows/Linux matrix and signed/notarized distribution remain milestone
  validation; 0.4.0 is not published by this local update.

## 0.3.0 — 2026-10-10

- Record the accumulated Pagenor work since 0.2.1: lazy native/system font refresh,
  scoped/variable-font resolution, clipboard and recovery reliability, `.pgnr`,
  supplied owner branding/splash, editor/style/PDF controls, advanced data merge,
  typography/threading, INDD subset import, EPS/PowerPoint and reviewed AI edits.
- Retain and audit all 32 inherited application/workflow contributions listed in
  the upstream v0.4.0 release. Adapt distribution/documentation #132/#135
  under the same 0.3.0 version, as requested by the owner.
- Add FreeBSD tar packaging, Flatpak bundles for x86_64/aarch64 and AppImage
  zsync update routing to Pagenor’s repository, plus download/build documentation.
  Package notices include the owner branding rights and bundled-font licences.
  Native package execution and publication remain milestone checks.
- Keep the Rust architecture, unsafe-code prohibition and native document format 3.

See [release audit](docs/pagenor/UPSTREAM_040_AUDIT.md),
[phase evidence](PHASE_STATUS.md) and [version policy](docs/pagenor/VERSIONING.md).
