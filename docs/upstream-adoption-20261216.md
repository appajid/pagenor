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
