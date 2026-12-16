# Local upstream adaptations — 16 December 2026

Base: published Pagenor 0.16.0 source `7e67c5b`. Local branch `codex/pagenor-prs-20261216`. The source keeps 0.16.0, native format 9, dependency pins and `unsafe_code = "forbid"`. The installed app/current Mac session, original Developer checkout and Vectnor are untouched. No GitHub publication or local app installation is part of this task.

Review: open, closed and merged requests through #4376, including older updated proposals since the #4045 / 11 December snapshot. There are 309 recent records, comprising 219 individual proposals and integration carriers. Source pins and compatibility decisions are kept with the task evidence. Upstream descriptions and self-reported checks are input to review, not proof of a Pagenor test pass. CJK candidate additions, translations and wholesale shared-framework migrations remain outside this pass.

| Task | PR | Adaptation | State |
| --- | --- | --- | --- |
| P11.79 | [#4216](https://github.com/storytold/designcraft/pull/4216) | Configurable Indent to Here shortcut; protect native text-field/dialog focus | Verified locally |

## P11.79 — #4216

The existing marker menu entry becomes the catalogued UI command `app.insertIndentToHere`, bound to Cmd+Backslash (Ctrl+Backslash on Windows/Linux). It uses the existing `text.insert` command with the original raw marker. Keyboard Shortcuts can rebind or clear it; bare Backslash remains the Line tool. Native menu delivery leaves focused text fields and dialogs alone. This changes no body text unless the user invokes insertion and adds no document format field.

Validation: all seven `cargo xtask ci` gates pass (fmt, workspace/all-target check, Clippy with warnings denied, tests, assets, layers and WASM). Native tests: 3,536 passed, 0 failed, 7 existing skips. The focused regression ran one matching test and passed; it exercises actual key events, the insertion point, one-step undo, rebinding/clearing and native focus ownership. Offscreen `ui_shot` output was inspected: Quick Apply shows the new entry and Cmd+Backslash without clipping. Logs and the image are in the local `pagenor-upstream-20261216` evidence folder; no native GUI/app control was used.
