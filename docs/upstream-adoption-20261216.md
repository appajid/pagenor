# Local upstream adaptations — 16 December 2026

Base: published Pagenor 0.16.0 source `7e67c5b`. Local branch `codex/pagenor-prs-20261216`. The source keeps 0.16.0, native format 9, dependency pins and `unsafe_code = "forbid"`. The installed app/current Mac session, original Developer checkout and Vectnor are untouched. No GitHub publication or local app installation is part of this task.

Review: open, closed and merged requests through #4376, including older updated proposals since the #4045 / 11 December snapshot. There are 309 recent records, comprising 219 individual proposals and integration carriers. Source pins and compatibility decisions are kept with the task evidence. Upstream descriptions and self-reported checks are input to review, not proof of a Pagenor test pass. CJK candidate additions, translations and wholesale shared-framework migrations remain outside this pass.

| Task | PR | Adaptation | State |
| --- | --- | --- | --- |
| P11.79 | [#4216](https://github.com/storytold/designcraft/pull/4216) | Configurable Indent to Here shortcut; protect native text-field/dialog focus | Verified locally |
| P11.80 | [#4206](https://github.com/storytold/designcraft/pull/4206) | Point fields accept typed units; Data Merge follows horizontal/vertical ruler units | Verified locally |
| P11.80 | [#4185](https://github.com/storytold/designcraft/pull/4185) | Unlock/Show All respects master-page editing | Verified locally |
| P11.80 | [#4217](https://github.com/storytold/designcraft/pull/4217) | Text-frame gutter, inset and auto-size in the object Control bar | Verified locally |
| P11.80 | [#4129](https://github.com/storytold/designcraft/pull/4129) | Pagenor title-bar mark before Home | Verified locally |
| P11.80 | [#4192](https://github.com/storytold/designcraft/pull/4192) | Flatpak host cursor-theme lookup | Verified locally |
| P11.80 | [#4107](https://github.com/storytold/designcraft/pull/4107) | Footnote Options retains its size across tabs | Verified locally |
| P11.80 | [#4012](https://github.com/storytold/designcraft/pull/4012) | GREP respects case by default | Verified locally |
| P11.80 | [#4130](https://github.com/storytold/designcraft/pull/4130) | Dock Control panel above or below the document; remember preferences/workspaces | Verified locally |
| P11.81 | [#4181](https://github.com/storytold/designcraft/pull/4181) | Option/Alt+Up/Down steps leading | Verified locally |
| P11.81 | [#4203](https://github.com/storytold/designcraft/pull/4203) | Drop-cap Lines defaults to one character when all selected paragraphs have zero | Verified locally |
| P11.81 | [#4249](https://github.com/storytold/designcraft/pull/4249) | Fit the initial Windows/Linux window to its monitor | Verified locally |
| P11.81 | [#4291](https://github.com/storytold/designcraft/pull/4291) | Paragraph direction in Control bar; LRM/RLM insertion | Verified locally |
| P11.82 | [#4230](https://github.com/storytold/designcraft/pull/4230) | Alternating Fills dialog for rows and columns | Verified locally |
| P11.82 | [#4123](https://github.com/storytold/designcraft/pull/4123) | Independent image-grid gaps with Cmd/Ctrl+arrows | Verified locally |
| P11.82 | [#4189](https://github.com/storytold/designcraft/pull/4189) | Explain blocked ruler guides | Verified locally |
| P11.82 | [#4264](https://github.com/storytold/designcraft/pull/4264) | Shared guide span and Normal-mode feedback; separate layer guide-lock flag deferred | Compatible portion verified; separate layer flag deferred |
| P11.83 | [#4152](https://github.com/storytold/designcraft/pull/4152) | Release closed/replaced document compositions | Verified locally |
| P11.83 | [#4191](https://github.com/storytold/designcraft/pull/4191) | Invalidate global composition inputs and repaint | Verified locally |
| P11.83 | [#4011](https://github.com/storytold/designcraft/pull/4011) | Correct image links for relative package destinations | Verified locally |
| P11.83 | [#4004](https://github.com/storytold/designcraft/pull/4004) | Restyle existing footnotes through document options | Verified locally |

## P11.79 — #4216

The existing marker menu entry becomes the catalogued UI command `app.insertIndentToHere`, bound to Cmd+Backslash (Ctrl+Backslash on Windows/Linux). It uses the existing `text.insert` command with the original raw marker. Keyboard Shortcuts can rebind or clear it; bare Backslash remains the Line tool. Native menu delivery leaves focused text fields and dialogs alone. This changes no body text unless the user invokes insertion and adds no document format field.

Validation: all seven `cargo xtask ci` gates pass (fmt, workspace/all-target check, Clippy with warnings denied, tests, assets, layers and WASM). Native tests: 3,536 passed, 0 failed, 7 existing skips. The focused regression ran one matching test and passed; it exercises actual key events, the insertion point, one-step undo, rebinding/clearing and native focus ownership. Offscreen `ui_shot` output was inspected: Quick Apply shows the new entry and Cmd+Backslash without clipping. Logs and the image are in the local `pagenor-upstream-20261216` evidence folder; no native GUI/app control was used.

## P11.80 — compatible UI controls

**#4206 — Point fields accept typed units; Data Merge follows horizontal/vertical ruler units.** Use the existing bounded measurement reader, including picas and other units Pagenor already supports. Keep point storage and existing percentage/angle behavior. Data Merge inset and spacing edits still use data.options and undo.

**#4185 — Unlock/Show All respects master-page editing.** Operate on the existing parent-spread collection while editing masters and on document spreads otherwise. Keep top-level/all-spreads semantics, explicit-id commands and undo.

**#4217 — Text-frame gutter, inset and auto-size in the object Control bar.** Use existing object.textFrameOptions; show mixed values without replacing omitted options. Reject locked layers/items, graphic mixtures and path text. Keep horizontal overflow scrolling and the existing two-row bar.

**#4129 — Pagenor title-bar mark before Home.** Reuse the owner-supplied Pagenor small SVG and existing cached SVG renderer. The decorative mark takes no keyboard focus or action. No upstream icon, new asset or branding change.

**#4192 — Flatpak host cursor-theme lookup.** Add XCURSOR_PATH in both Pagenor manifests without additional filesystem grants. Retain current host/X11/Wayland and sandbox policy. Actual GNOME/Flatpak runtime validation requires Linux; the local manifest contract is tested.

**#4107 — Footnote Options retains its size across tabs.** Use a responsive fixed body footprint and width within the available screen. Keep a scrollbar on smaller windows and stable OK/Cancel. Pagenor Text Frame Options already has one combined form, so no upstream tab framework is introduced.

**#4012 — GREP respects case by default.** Update the engine matcher and Find/Change checkbox/requests consistently. Literal text remains case-insensitive by default. A user checkbox choice or explicit command option wins; inline GREP flags remain supported.

This local group adds synthetic event-driven regressions for typed point lengths, Data Merge axis units and undo, mixed frame controls and undo, stable Footnote Options buttons, Find/Change case defaults, master-page context and Flatpak theme lookup. Offscreen evidence and the final required-gate results are recorded below. No document-format, dependency or version change.

**#4130 — Control panel docking.** Adds the command `window.controlBarDock`, the fixed Control Panel Menu and Preferences › Interface selector through existing egui controls. Bottom placement sits below the status bar. Custom workspaces and UI preferences remember it; older settings default to Top. The control/MCP schema exposes the same action. No document or dependency change. Event-driven tests cover the menu, status/canvas placement, preference and workspace restoration, invalid input and document immutability.

P11.80 validation so far: complete UI library suite passed (782 passed, 0 failed, 1 existing skip) before the final control-input contract regression was added; the long-label frame-options regression also passed separately. Six offscreen images were inspected: top/bottom Control panels, the longest auto-size choice, both Footnote Options tabs and Data Merge axis units. The menu uses the existing painted dots, avoiding a missing font glyph. The typed-unit regression exposed an existing rounded display value being committed on focus loss: numeric editors now commit real edits only, keep full point precision and add one undo entry per edit. Untouched fields and explicit numeric steps keep their exact values. The temporary wide visual example was removed; its source, script, logs and images remain in the local evidence folder. All seven `cargo xtask ci` gates passed: 3,547 native tests passed, 0 failed, 7 existing skips; formatting, workspace/all-target check, Clippy with warnings denied, assets, layers and WASM passed. The final control-input contract test passed in this full run. Linux desktop/Flatpak runtime and Windows execution were not run on this Mac; no release or app installation was performed.

## P11.81 — typography and initial window sizing

**#4181 — Option/Alt+Up/Down steps leading.** Use the existing text formatting targets. Each selected run starts from its own resolved leading; Auto resolves font size and paragraph Auto Leading. Preserve mixed styles, caret formatting, selected empty paragraphs and empty stories, with finite validation and one undo step. Cmd/Ctrl adds the larger 10-point step; Shift-modified navigation stays unchanged.

**#4203 — Drop-cap Lines defaults to one character when all selected paragraphs have zero.** Keep exact type.para/import requests unchanged. Only existing UI fields apply the convenience. The Paragraph panel checks every resolved paragraph the command touches; mixed existing counts are retained. Paragraph Style Options tracks its generated Characters draft so reverting Lines to zero restores the previous draft and manual Characters edits win.

**#4249 — Fit the initial Windows/Linux window to its monitor.** Adapt the behavior using existing egui viewport facts and a single session-only decision. Unknown/invalid monitor geometry waits; maximized/fullscreen windows stay as they are. Use the same conservative desktop-chrome reserve as secondary-window placement rather than claiming an exact OS work area. Never send this maximization on macOS or WASM. No new host framework or dependency.

Native Windows/Linux runtime behavior cannot be executed on this Mac; the initial-fit decision is covered by synthetic viewport tests.

**#4291 — Paragraph direction and Unicode marks.** Pagenor already has paragraph direction in its Paragraph panel. Share that existing command-backed behavior with the two-row Control bar, retaining left/right alignment mirroring, checked state and no-op behavior when the direction is unchanged. Disable it without text attributes. Add explicit Left-to-Right Mark and Right-to-Left Mark menu entries through raw text.insert, preserving the exact U+200E/U+200F characters and undo. This changes no text unless the user invokes it, and adds no story-direction or document-format field.

P11.81 validation: all seven `cargo xtask ci` gates passed. Native tests: 3,559 passed, 0 failed, 7 existing skips. Four targeted leading tests passed; the workspace `81` filter passed 15 tests including eight new scope/UI/window/direction checks and seven existing matches. Final offscreen typography, RTL Control bar and Paragraph Style Options images were inspected. The direction toggles fit their two-row group; alignment mirroring and exact Unicode marks are tested with undo. No native app or document was opened, modified or restarted. Logs and images remain in the local evidence folder.

## P11.82 — table patterns and place-grid spacing

**#4230.** Table › Table Options › Alternating Fills exposes existing row and column patterns, counts, swatches, tints and skipped rows/columns. Fields edit a draft. OK sends only changed directions through one `table.options` call. Private document/table snapshots prevent editable control fields from replacing the target and refuse stale document contents; selection-only changes still apply to the original table. Errors retain the draft. Untouched tints keep their full precision. Cancel and unchanged OK do not add history.

**#4123.** During an image-grid drag, unmodified arrows change rows/columns; Cmd on macOS or Ctrl on other hosts changes independent column/row gaps by the document keyboard increment. Shift multiplies that step by ten. Interactive gaps clamp to 0–10,000 points and reset at the next drag. Preview paths and placement share spread-space geometry, including rotated spreads. Commands retain the uniform gutter option, accept axis overrides and reject malformed/negative/nonfinite values before consuming the place cursor. Contact sheets use the same command geometry. This does not change Frame-tool Gridify.

**#4189, compatible #4264 fixes.** Explain individually locked, layer-locked and inherited master guides in the status bar when a selection-tool press cannot grab them. Hidden guides/layers and Preview/Bleed/Slug/Presentation modes do not report a hidden guide. Objects and selection handles keep priority. Hit testing shares the drawn vertical spread-guide overhang and retains only one candidate even if imported guides overlap. Keep Pagenor's existing bounded master inheritance and per-side guide spans. A separate per-layer Lock Guides property is absent from this document model and remains deferred; this is a partial #4264 adaptation, not a claim that its full layer UI is implemented.

P11.82 focused validation: nine new regressions pass (one engine, one tools and seven UI checks). They cover exact unedited tints, draft commit/cancel/no-op, undo, original-table targeting after selection changes, stale-document refusal, independent grid gaps, rotated preview geometry, invalid command input, guide spans, visible protection reasons and a real canvas press. Offscreen images of the compact dialog, filled table, grid preview/placement and full blocked-guide status message were inspected. The guide fixture keeps inherited and editable guides away from their intersection; editable guides correctly win an overlap. A temporary offscreen example only maps synthetic spread points and exercises a real blocked-guide press; it was removed, with its source/script/logs retained outside the checkout. The existing table.options target reader now accepts the explicit story/table target even after selection changes; its UI command still requires a table selection. No document-format or dependency change. All seven required gates passed: 3,568 native tests passed, 0 failed, 7 existing skips; formatting, workspace/all-target checks, Clippy with warnings denied, assets, layers and WASM passed. Native Windows/Linux execution remains untested on this Mac.

Valid image grids share preview/release geometry. One-image and too-small-grid fallback retain the existing single-image preview/placement behavior; this pass does not add upstream's newer loaded-image context model.

## P11.83 — composition lifetime, metadata, notes and package links

**#4152.** Release unreachable compositions on close, revert and data-preview end; retain open/saved/undo/redo/interaction states. Include Pagenor's plain cross-reference cache and previous buffer; retire the last document's cache so old jobs cannot refill the idle session. No diagnostic API or hot-path history scan.

**#4191.** Hash document-wide composition inputs, including nested note options, condition names and older-base baseline/title dependencies; conservatively repaint on global condition/endnote/stroke/ink/title changes. Keep Pagenor's streaming metadata hasher.

**#4011.** Record absolute image-link identities for relative package/copy destinations while retaining original write paths and OutputRoot's canonical validation, redirect refusal and atomic writes. Use ordinary absolute paths rather than serialize Windows canonical verbatim prefixes.

**#4004.** Apply the Footnote Options paragraph style to existing footnotes, including table cells and notes nested in endnotes. Validate the style, a maximum 64-level traversal and a 64 MiB style-name expansion budget before editing; preserve text and character/paragraph overrides and keep one undo step.

Synthetic regressions check weak-reference release and warm open/undo states, old-job cache isolation, preview/revert release, real cached glyph/layout changes for renamed conditions, endnote affixes, cell notes, baseline settings and File Name variables; global repaint; native/IDML package reopening from relative Unicode/space-containing directories; copy-link undo; existing/nested footnote restyling, override preservation and bounded nesting/allocation refusal. Cache-retention fixtures inspect live weak references without requiring cache reuse after concurrent font-generation changes; production dynamic-font invalidation remains active. Source version, native format, dependency pins and PageMaker text/font behavior remain unchanged. All 15 focused regressions pass (five composition, nine engine and one repaint). All seven required gates passed: formatting, workspace/all-target check, Clippy with warnings denied, tests, assets, layers and WASM. Native tests: 3,583 passed, 0 failed, 7 existing skips. Evidence: P11.83-targeted-r2.log and P11.83-ci.log in the local pagenor-upstream-20261216 folder. No installed app or current session was touched.

## Review decisions and remaining scope

This pass selects 20 full PR adaptations and a compatible portion of #4264. The fetched metadata is wider than this implementation scope. Provisional candidates have not all received a line-by-line source audit or been implemented.

- **#4264:** separate per-layer Lock Guides UI/model remains deferred; compatible guide spans and feedback are implemented.
- **#3992:** dropping reserved private-use text in IDML would conflict with Pagenor's lossless Anu/source-code preservation. A lossless escaping design is required first.
- **#4219:** the newer story-wide optical-margin model is absent here; retain the existing working paragraph controls.
- **#4323/#4328:** object-style panel work depends on missing panel/model capabilities. Do not add shortcuts to a nonexistent panel. #4323 was source checked; #4328 still needs its broader model review.
- **#4199:** Free Transform needs coordinated own-axis/reference-point/shear geometry, not a Selection-tool alias. Deferred after source review.
- **#4237:** Align To and the distribution UI already exist; the nested/rotated-group geometry delta remains for compatibility review.
- Other table/cell-style management, Links sorting/relinking, import, export, print and larger model proposals remain in the evidence-folder queue. They are not claimed as completed by this pass. CJK candidates, translations and wholesale framework migrations remain deferred under the task constraints.

No publication, version bump, installer change or native app restart is included. The tests use synthetic fixtures; they do not claim a new validation of proprietary PageMaker/INDD documents or Windows/Linux desktop runtime behavior.

Final read-only verification: the installed Mac executable SHA-256 still matches the starting baseline. Source remains 0.16.0, native format 9 and unsafe_code = "forbid"; Cargo.toml/Cargo.lock are unchanged from the release base. Five local task commits contain this pass; no GitHub write or native app control was performed.
