# Local upstream adaptations — 28 December 2026

Base: published Pagenor 0.16.0 source `7e67c5b`. App version 0.16.0, native format 9, dependency pins and `unsafe_code = "forbid"` are unchanged. This pass takes the DesignCraft fixes for lost text, colours, links and files that do not open. Task ids start at P11.84 because P11.79–P11.83 belong to the local pass of 16 December 2026 (`codex/pagenor-prs-20261216`). The two were merged on 29 December 2026.

| Task | PR | Adaptation |
|---|---|---|
| P11.84 | [#4997](https://github.com/storytold/designcraft/pull/4997) | Backspace and Delete keep the text beside a table out of its paragraph (#4989) |
| P11.84 | [#5015](https://github.com/storytold/designcraft/pull/5015) | Cut and Edit › Clear keep the text beside a table out of its paragraph (#5002) |
| P11.85 | [#5059](https://github.com/storytold/designcraft/pull/5059) | fix(engine): renaming or deleting a condition reaches notes and styles (#5055) |
| P11.86 | [#3156](https://github.com/storytold/designcraft/pull/3156) | Layers: Merge Layers moves grouped and anchored objects too |
| P11.87 | [#4882](https://github.com/storytold/designcraft/pull/4882) | Keep unlinked files with different names as separate assets (#4854) |
| P11.88 | [#1935](https://github.com/storytold/designcraft/pull/1935) | Open documents whose items share an id |
| P11.89 | [#5057](https://github.com/storytold/designcraft/pull/5057) | fix(idml): keep conditions whose name has a space on their text (#5054) |
| P11.90 | [#4965](https://github.com/storytold/designcraft/pull/4965) | Books: updates stop when another session changed the book file, and Replace covers one version of it |
| P11.91 | [#2313](https://github.com/storytold/designcraft/pull/2313) | Paste: objects from another document bring the swatches they name (#1743) |
| P11.91 | [#2314](https://github.com/storytold/designcraft/pull/2314) | Paste: text from another document brings the swatches it names (#1743) |
| P11.91 | [#4895](https://github.com/storytold/designcraft/pull/4895) | Copy hyperlinks with duplicated and pasted objects and text (#4855) |
| P11.91 | [#5086](https://github.com/storytold/designcraft/pull/5086) | Copied and dragged text keeps its hyperlinks |
| P11.91 | [#1104](https://github.com/storytold/designcraft/pull/1104) | Keep linked stories connected when placing native pages |
| P11.91 | [#2295](https://github.com/storytold/designcraft/pull/2295) | Text paste gives anchored objects fresh ids (#2284) |
| P11.91 | [#2348](https://github.com/storytold/designcraft/pull/2348) | Copy: a text frame anchored in a copied frame keeps its text |
| P11.91 | [#1161](https://github.com/storytold/designcraft/pull/1161) | Anchored text frames: own stories and ids through copy, paste, duplicate, release and delete |
| P11.91 | [#5048](https://github.com/storytold/designcraft/pull/5048) | Replacing a frame's contents leaves no story threading a missing frame (#1686) |
| P11.91 | [#4630](https://github.com/storytold/designcraft/pull/4630) | Story markers: one marker-kind table, ids kept when text is dragged, reading-order walk through cells |
| P11.92 | [#4623](https://github.com/storytold/designcraft/pull/4623) | Delete Swatch: a swatch in use keeps its colour or takes another swatch (part of #2310) |

## P11.84 — #4997 / #5015

Backspace, Delete, Cut and Clear next to a table no longer join the text beside it to the table's paragraph, where only the table is drawn and the text vanished from the page. Deleting just that return moves the caret and makes no undo step. An empty paragraph beside the table can still go. The same rule holds with tracked changes on.

## P11.85 — #5059

A renamed or deleted condition is also changed in footnotes, endnotes, nested cells, paragraph and character styles, emptied text and the format waiting at the caret. Deleting the last condition of some text does not switch on a condition of its style. Pagenor's staged end-of-text formatting is kept. An older Pagenor test asserted that styles were left out of a rename; it now checks that only the condition's name changes in them.

## P11.86 — #3156

Merging layers moves members of groups and objects anchored in text, cells and notes to the remaining layer, and new objects go there as well. Spreads, parents and stories that hold nothing of the merged layers stay shared with the undo snapshot.

## P11.87 — #4882

Two embedded files with identical bytes but different names stay two assets that share one copy of the bytes in memory. PageMaker import, whose picture names are made up on import, still uses one asset for a repeated picture.

## P11.88 — #1935

Native and legacy files that reuse an object id open: the first object keeps the id, later ones get a fresh one and take their own place in their story's thread. An id at the very top of the range is refused as before instead of overflowing.

## P11.89 — #5057

Condition references in IDML are written with escaped names, so a name with a space or other separator stays one reference on export and import.

## P11.90 — #4965

Update numbering, synchronise styles, add, remove, move and style source refuse to go by a book that another session has changed on disk since it was read, before anything is written. A missing book file does not block an update. Upstream's user-interface part and its replacement token were not taken.

## P11.91 — #2313 / #2314 / #4895 / #5086 / #1104 / #2295 / #2348 / #1161 / #5048 / #4630

Objects and text pasted, placed or dropped into another document bring the swatches they name. Duplicated and pasted objects and text keep their hyperlinks, cut to the copied part; a link to a page number is left out in another document. Pasted text gives anchored objects fresh ids, and anchored text frames keep their own text through copy, paste, release and deletion. Placed Pagenor pages no longer link to an unrelated story. Replacing a frame's contents takes the frame out of its old story's thread. Dragging text keeps hyperlinks on their words and cross-reference targets intact, live captions follow a source anchored in text, and a hyperlink on text in a table cell is refused instead of landing on other text. Pagenor gradient stops hold plain colours, so upstream's gradient-swatch part does not apply. From #4630 only these behaviours were adapted, not its marker framework.

## P11.92 — #4623

`swatch.delete` takes `replaceWith` to give everything that used the swatch another one. Without it, a swatch in use leaves the Swatches panel and stays in the document as an unnamed colour, so nothing changes colour. The result says whether it was in use. Deleting a name that does not exist is now an error.

## Reviewed and not needed

- [#4125](https://github.com/storytold/designcraft/pull/4125): a note reference copied on its own already keeps its note here (`has_usable_empty_text_clipboard`).
- [#4976](https://github.com/storytold/designcraft/pull/4976): Pagenor hyperlinks have no text-anchor destination.
- [#4868](https://github.com/storytold/designcraft/pull/4868): the code it corrects, relative paths for linked files in native documents, does not exist here.

## Validation

All seven `cargo xtask ci` gates passed on the final source with Rust 1.99.0 on Linux: fmt, workspace check, Clippy with warnings denied, tests (3,579 passed, 0 failed, 7 existing skips), assets, layers and WebAssembly. Rust 1.100's Clippy adds a lint that existing `pagenor-textimport` code does not meet; that code is unchanged here. macOS and Windows were not run and no window was opened.

New regressions: table returns, conditions in notes and styles, layer merging, asset names, duplicate ids, IDML conditions, copied and dragged text and objects, native page links, swatch deletion and book conflicts. Two existing tests changed with the behaviour they describe: the condition rename test now expects styles to follow, and the character style test makes its missing swatch directly because `swatch.delete` no longer leaves one.

Merged with P11.79–P11.83: only `text.rs` additions and the project notes conflicted, and both sides were kept. All seven gates passed again on the merged source (3,627 tests passed, 0 failed, 7 existing skips; Rust 1.99.0 on Linux).
