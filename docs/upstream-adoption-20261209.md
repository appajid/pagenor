# Upstream adoption — 9–10 December 2026

Status: compatible reviewed adaptations complete locally. UI changes were implemented first. Base e468ebc; branch codex/upstream-20261209. No GitHub upload or app installation. The running Mac session is untouched.

Build/test work lives on the attached Lacie 5TB drive because the startup disk began with only about 3.6 GiB free; available space varies during builds. Only task-owned build cache/output is created there. Test fixtures use a task-owned internal temporary directory: the external APFS volume has owners disabled, which makes the existing GID-preservation test inapplicable there. That test passes unchanged on the internal filesystem. No volume settings or save code were changed.

## Queue

| PR | Current decision | Implementation status |
| --- | --- | --- |
| [#3938](https://github.com/storytold/designcraft/pull/3938) | Applicable menu warnings; batch dialogs absent | Implemented / validated — P11.45 |
| [#3935](https://github.com/storytold/designcraft/pull/3935) | PDF font and missing-glyph diagnostics | Implemented / validated — P11.48 |
| [#3453](https://github.com/storytold/designcraft/pull/3453) | PDF font and missing-glyph diagnostics | Implemented / validated — P11.48 |
| [#3895](https://github.com/storytold/designcraft/pull/3895) | Dependency-led PDF/X follow-up | Deferred |
| [#3892](https://github.com/storytold/designcraft/pull/3892) | IDML robustness | Implemented / validated — P11.43 |
| [#3481](https://github.com/storytold/designcraft/pull/3481) | Save conflict protection | Implemented / validated — P11.42 |
| [#3155](https://github.com/storytold/designcraft/pull/3155) | Substantially covered by independent implementation | Covered / no direct change |
| [#3402](https://github.com/storytold/designcraft/pull/3402) | Not a direct Pagenor fix | Covered / no direct change |
| [#3425](https://github.com/storytold/designcraft/pull/3425) | Validate existing error presentation | Implemented / validated — P11.42 |
| [#3143](https://github.com/storytold/designcraft/pull/3143) | Architecture-dependent overlap | Deferred |
| [#3403](https://github.com/storytold/designcraft/pull/3403) | PDF image fidelity | Implemented / validated — P11.51 |
| [#3790](https://github.com/storytold/designcraft/pull/3790) | Dependency-led PDF/X follow-up | Deferred |
| [#3756](https://github.com/storytold/designcraft/pull/3756) | Tagged PDF lists and separate labels/bodies | Implemented / validated — P11.53 |
| [#3814](https://github.com/storytold/designcraft/pull/3814) | Apply masters to page ranges | Implemented / validated — P11.36 |
| [#3767](https://github.com/storytold/designcraft/pull/3767) | Pages selection and active badge | Implemented / validated — P11.36 |
| [#3768](https://github.com/storytold/designcraft/pull/3768) | Pages move/copy drag feedback | Implemented / validated — P11.36 |
| [#3765](https://github.com/storytold/designcraft/pull/3765) | Vertical text-frame alignment | Implemented / validated — P11.35 |
| [#3807](https://github.com/storytold/designcraft/pull/3807) | Editable zoom controls | Implemented / validated — P11.35 |
| [#3818](https://github.com/storytold/designcraft/pull/3818) | Table edge selection and cursors | Implemented / validated — P11.37 |
| [#3356](https://github.com/storytold/designcraft/pull/3356) | Frame column and inset guides | Implemented / validated — P11.38 |
| [#3355](https://github.com/storytold/designcraft/pull/3355) | Font popup anchors | Implemented / validated — P11.40 |
| [#3451](https://github.com/storytold/designcraft/pull/3451) | Minimal caret-follow scrolling | Implemented / validated — P11.39 |
| [#3828](https://github.com/storytold/designcraft/pull/3828) | Not a direct Pagenor fix | Covered / no direct change |
| [#3353](https://github.com/storytold/designcraft/pull/3353) | Font/import/export diagnostics | Implemented / validated — P11.44 |
| [#3389](https://github.com/storytold/designcraft/pull/3389) | Font/import/export diagnostics | Implemented / validated — P11.44 |
| [#3459](https://github.com/storytold/designcraft/pull/3459) | Font, composition and texture refresh | Implemented / validated — P11.44–P11.45 |
| [#3404](https://github.com/storytold/designcraft/pull/3404) | Substantially covered | Covered / no direct change |
| [#3326](https://github.com/storytold/designcraft/pull/3326) | Unicode correctness | Implemented / validated — P11.41 |
| [#3755](https://github.com/storytold/designcraft/pull/3755) | Not a direct Pagenor fix | Covered / no direct change |
| [#3810](https://github.com/storytold/designcraft/pull/3810) | Composition correctness | Implemented / validated — P11.43 |
| [#3274](https://github.com/storytold/designcraft/pull/3274) | Applicable source document UID binding | Applicable UID binding covered / validated — P11.42 |
| [#3275](https://github.com/storytold/designcraft/pull/3275) | Ordered browser file reads; native opens already synchronous | Implemented / validated — P11.49 |
| [#3812](https://github.com/storytold/designcraft/pull/3812) | IDML alt/decorative round-trip | Implemented / validated — P11.50 |
| [#3394](https://github.com/storytold/designcraft/pull/3394) | Line-style repeat records | Implemented / validated — P11.43 |
| [#3753](https://github.com/storytold/designcraft/pull/3753) | Word footnote style/reference preservation | Implemented / validated — P11.50 |
| [#3900](https://github.com/storytold/designcraft/pull/3900) | Defer framework migration | Deferred |
| [#3248](https://github.com/storytold/designcraft/pull/3248) | Defer framework migration | Deferred |
| [#3682](https://github.com/storytold/designcraft/pull/3682) | Defer framework migration | Deferred |
| [#3844](https://github.com/storytold/designcraft/pull/3844) | Per-document PDF filename memory | Implemented / validated — P11.45 |
| [#3739](https://github.com/storytold/designcraft/pull/3739) | Shared Book PDF options | Implemented / validated — P11.47 |
| [#3884](https://github.com/storytold/designcraft/pull/3884) | EPUB declared-language metadata and root-story markup | Implemented / validated — P11.50 |
| [#3748](https://github.com/storytold/designcraft/pull/3748) | Recorded PDF content-crop bounds | Implemented / validated — P11.52 |
| [#2923](https://github.com/storytold/designcraft/pull/2923) | IDML WMF bitmap diagnostics | Implemented / validated — P11.51 |
| [#3065](https://github.com/storytold/designcraft/pull/3065) | Merge formatting and private/source records | Implemented / validated — P11.43 |
| [#3164](https://github.com/storytold/designcraft/pull/3164) | Multiline merge insertion | Implemented / validated — P11.43 |
| [#3478](https://github.com/storytold/designcraft/pull/3478) | Shared bounded history; document-container migration deferred | Partial / validated — P11.54; container migration deferred |
| [#3149](https://github.com/storytold/designcraft/pull/3149) | WMF raster extraction | Implemented / validated — P11.51 |
| [#3105](https://github.com/storytold/designcraft/pull/3105) | JPEG EXIF placement | Implemented / validated — P11.51 |
| [#3797](https://github.com/storytold/designcraft/pull/3797) | Mac thin slices and cross-architecture smoke checks | Implemented / validated — P11.55 |
| [#3354](https://github.com/storytold/designcraft/pull/3354) | Reachable asset traversal; Object Layer Options model absent | Partial / validated — P11.52; layer options deferred |
| [#3460](https://github.com/storytold/designcraft/pull/3460) | Layers group extraction | Implemented / validated — P11.49 |
| [#3184](https://github.com/storytold/designcraft/pull/3184) | Layer data preservation | Implemented / validated — P11.43 |
| [#3537](https://github.com/storytold/designcraft/pull/3537) | Print backend and grouped options | Implemented / validated — P11.46 |
| [#3704](https://github.com/storytold/designcraft/pull/3704) | Print backend and grouped options | Implemented / validated — P11.46 |
| [#3242](https://github.com/storytold/designcraft/pull/3242) | 1 GiB limit depends on absent streaming linked storage | Deferred — retain bounded embedded reads |
| [#3769](https://github.com/storytold/designcraft/pull/3769) | Requires matching PDF cluster/source ownership | Deferred — preserve existing export behavior |
| [#1150](https://github.com/storytold/designcraft/pull/1150) | Existing mark/lam-alif joining and cluster behavior | Covered / existing regressions validated |
| [#1152](https://github.com/storytold/designcraft/pull/1152) | Preserve default Unicode shaping/bidi; explicit compatibility mode needs design | Deferred — incompatible default behavior |
| [#1154](https://github.com/storytold/designcraft/pull/1154) | Table actual-ink fitting and stable alignment | Implemented / validated — P11.53 |
| [#1443](https://github.com/storytold/designcraft/pull/1443) | Separate native PageMaker evaluation | Deferred |
| [#2278](https://github.com/storytold/designcraft/pull/2278) | Already covered in Pagenor | Covered / no direct change |
| [#1826](https://github.com/storytold/designcraft/pull/1826) | Already covered in Pagenor | Covered / no direct change |
| [#2730](https://github.com/storytold/designcraft/pull/2730) | Already covered in Pagenor | Covered / no direct change |
| [#2731](https://github.com/storytold/designcraft/pull/2731) | Already covered in Pagenor | Covered / no direct change |
| [#2672](https://github.com/storytold/designcraft/pull/2672) | Font/import/export diagnostics | Implemented / validated — P11.44 |
| [#1969](https://github.com/storytold/designcraft/pull/1969) | Already covered in Pagenor | Covered / no direct change |
| [#3337](https://github.com/storytold/designcraft/pull/3337) | Inherited, Auto and point-valued style fields | Implemented / validated — P11.40 |
| [#3254](https://github.com/storytold/designcraft/pull/3254) | Text selection after scrolling | Implemented / validated — P11.38 |
| [#3020](https://github.com/storytold/designcraft/pull/3020) | Font/import/export diagnostics | Implemented / validated — P11.44 |

## Batch 1 — P11.35

Implemented: editable zoom (#3807) followed by vertical justification controls (#3765), adapted into the pinned egui UI. Zoom drafts are isolated by document/master/split pane; malformed and nonfinite values are refused, valid values clamp to 5–4000%, and Escape cancels without reaching canvas shortcuts. Presets and keyboard actions use the existing view command.

Four original procedural icons apply Top, Center, Bottom and Justify through `object.textFrameOptions`. Mixed text selections are supported, locked/nontext selections are disabled, already-active buttons do not add undo entries, and geometry stays unchanged.

Eight new headless interaction regressions pass (26 tests in the upstream-filtered UI run); the offscreen 1440×900 / 2× render was inspected, showing the editable zoom and all four alignment icons fitting their existing bars. All seven `cargo xtask ci` gates pass: 3,235 tests, zero failures, 7 existing ignores and twenty WASM packages. Ownership-capable local fixtures resolve the initial external-volume metadata failure without any save-code change. The open zoom menu and centered text were also rendered and inspected. No installed app or release changes.

Exact authors and source heads for this completed batch are recorded in `PAGENOR_UPSTREAM.md`.

Next: #3814 master-page range dialog, followed by #3767/#3768 Pages panel selection and drag feedback. The remaining rows above stay pending until their own adaptation, tests and provenance are recorded.


## Batch 2 — P11.36

Implemented and validated: #3814 master-page range dialog, #3767 Pages panel selection, and #3768 insertion feedback.

The master dialog and strict range handling pass six new tests through the engine, normal UI and control channel. Invalid ranges retain the draft; switching documents is refused; normal application is one undo step and leaves future-page master defaults unchanged. The context menu uses the target page’s master, and long contiguous selections are compressed into ranges.

Page selection is transient, document-scoped and keyed by stable page ids. Single clicks select; double clicks navigate; Shift extends and Command/Control toggles. Bulk master, delete and page-size actions use the selection. Group moves preserve source items/text/geometry and numbered sections, with atomic bounds checking, undo/redo and no-op handling. Unsupported moves through non-shuffling multi-page spreads are refused. Page-edge insertion gaps use vertical blue indicators; stale and cross-document drag payloads are refused.

Targeted page checks pass, including real pointer dragging, rapid double clicks, bulk master/delete/size/copy, selected-master defaults, document isolation, one-based legacy Move UI compatibility, source preservation and undo/redo. A final document-order normalization regression for reverse/overlapping range input is included in the seven-stage run.

Spread copying now implements `atEnd`, single-spread drag destinations, and multiple spread selection. Page settings, master assignment, guide positions and object offsets follow each copied page even across facing-spread boundaries. One shared story map preserves threads and source frame order across spreads; private-use legacy text is copied unchanged. Source page selection remains stable through copying and undo. As before, copying only part of a threaded story retains the full story in the copied thread; exact visible-text slicing is not introduced. The existing single-page Move dialog remains available without panel selection; selection-aware Move gets guarded range/destination controls.

The first full seven-stage run passes (3,258 tests, zero failures, seven existing ignores; twenty WASM packages). Visual inspection found a control-channel default that differed from menu-driven master assignment; the shared constructor now uses the same selected pages, with a new regression. Dialog help no longer suggests page positions outside short documents. The final seven-stage run passes: 3,259 tests, zero failures, seven existing ignores and twenty WASM packages. Six refreshed offscreen views were inspected: selection, both range dialogs, vertical drag indicator, moved pages and undo. The master range now reads `2-3, 5` for that selection in both interfaces. No app installation, relaunch or GitHub changes.


## Batch 3 — P11.37

Implemented and validated: #3818 table-edge selection. The Type tool selects logical columns
from the top edge, rows from the start edge (right for RTL), and the whole table
from the top/start corner. Drag and Shift extend selections, including repeated
header/footer bands in continued frames. Merged cells retain an owner-cell caret.
Original procedural arrows follow the displayed inward direction.

Pagenor uses its existing non-undoable `table.select` command for each selection
change. It does not open a document-mutating preview transaction: Escape ends
the drag and retains selection, while later document edits remain independently
undoable. Tool state is cleared on document/master-view changes, so repeated
item ids in another document cannot continue the old drag. Indic inline input
and the existing Arrow tool table editing path remain intact.

The adaptation includes displayed-width normalization when composition shrinks
a table, nested group transforms, and separate normal-axis hit tolerances for
nonuniformly scaled frames. It scans only the pointer's spread, shares composed
stories within a hit test, bounds group recursion and refuses nonfinite or
singular geometry. Explicit table-selection frames must actually display the
target table. Synthetic pointer, source preservation, undo, RTL, merge, group,
repeat-row, transform and malformed-geometry checks pass (nine new tests).

All seven `cargo xtask ci` gates pass: 3,268 tests, zero failures, seven existing
ignores and twenty WASM packages. The existing cursor rasterization check now
covers all sixteen glyphs at 1× and 2×, with valid hotspots. Seven offscreen
views were rendered; column, row and whole-table selection/cursor views were
inspected and highlight exactly their intended cells. The white triangular
pointer beside each custom glyph is added by `egui_kittest::Harness::render`;
the production painted-cursor path requests `CursorIcon::None`. No installed
app, current Mac session, version, GitHub or release change.


## Batch 4 — P11.38

Implemented and validated, one adaptation at a time: #3254 scroll-correct clipped text
selection highlighting, followed by #3356 text-frame inset and column guides.

The highlight cache now includes the complete canvas-to-texture transform,
master mode and pane identity, preserving Pagenor's existing darkening policy.
The pixel regression checks exact vertical translation and horizontal translation
within one antialiasing channel level when both ends stay clipped to an unchanged
viewport, plus reuse when stationary. The one-level allowance retains Pagenor’s
translucent (alpha 160) highlight; cache refresh remains mandatory after scrolling.

Inset and gutter guides use the composer's actual columns, sort RTL columns by
position, follow group/vertical transforms, and remain canvas chrome. Plain
single-column frames, path text and disabled frame edges have no extra guides.
Offscreen frames are rejected before composition; inherited master guides use
paler dotted strokes with each page's offset and bounded group traversal.
Source content, selection and undo are unchanged by painting. Six new regressions
cover those behaviours. All seven source gates pass: 3,274 tests, zero failures, seven existing ignores
and twenty WASM packages. Five offscreen views were rendered and inspected:
normal guides, hidden frame edges, Preview, and selection before/after a
middle-button pan. The final guide scene fits its frame and has no preflight
errors. Current Mac session, installed app, version and GitHub remain unchanged.


## Batch 5 — P11.39

Implemented and validated: #3451 caret following. After canvas input, a changed moving end of
the text selection scrolls only enough to show its full caret line with a small
margin. The view keeps its zoom and rotation. Manual scrolling, anchor-only
Select All, reactivated documents/master views and inactive panes keep their
positions. Fields, dialogs, popups, unfocused windows and frame drawing retain
their input ownership. Overset carets and selected cell ranges do not pan.

The geometry helper is shared with native text-service positioning and retains
Pagenor's private inline-composition preview. It resolves body, cell and note
carets through the existing composer and group/vertical transforms. It performs
no document edit, text normalization or history operation. Nine new regressions
cover viewport movement, split/document isolation, rotation/vertical geometry,
overset/cell/note handling, focus guards, inline Telugu composition/commit/undo,
actual canvas ArrowDown input, repeated headers using their clicked frame,
and invalid/overflowing view math. Direct tests initialize a focused egui frame.
The selected repeated header/footer occurrence is shared by caret painting,
native text services and scrolling, so a continued table keeps its clicked
frame. All seven gates pass: 3,283 tests, zero failures, seven existing ignores
and twenty WASM packages. Four offscreen views were rendered: story start,
story end, a manual pan and return to start. The start/end/manual states were
inspected, including retention of the manual view. Current Mac session,
installed app, version and GitHub remain unchanged.

## Batch 6 — P11.40

Implemented sequentially: #3337 sparse style controls, then #3355 font-popup anchoring.
The shared character/paragraph/find-format leading editor distinguishes inherited
(—), Auto and fixed point values. Its presets include Auto and explicit sparse
Clear; keyboard Enter/Escape belong to the menu. Sparse choice/style clears are
labelled, an independently specified Italic style survives clearing the family,
and unknown explicit choices retain their value display. Existing numeric fields
already commit on focus loss; same-frame OK and incomplete arithmetic regressions
validate that path without replacing it.

Pagenor retains its pinned egui shell. The font-popup regression reproduced a
right-panel menu detaching to the left under default side-placement alternatives.
The popup now gets its bounded width before placement and chooses above/below
alignments. The menu body uses that width. Existing search, filters, previews,
style expansion, document font scopes and keyboard ownership remain intact.

Seven new interaction tests cover leading states/clears, paragraph Auto,
independent family/style clearing, incomplete numeric expressions, same-frame OK,
and all three real font fields at 1440×900 and 900×560. All seven source gates pass:
3,290 tests, zero failures, seven existing ignores and twenty WASM packages.
Offscreen point/Auto/inherited leading, open presets and the Control bar,
contextual bar and Properties font menus were inspected. Exact source heads and
authors are recorded in PAGENOR_UPSTREAM.md. No installed app, running Mac
session, version, GitHub or release change.

## Batch 7 — P11.41

Implemented #3326 in Pagenor's existing text command module. Logical caret
movement and forward Delete use extended grapheme boundaries in the whole
story; the cursor reads around its position rather than segmenting a long prefix.
Word movement and double-click selection keep attached marks with their word.
Backspace deliberately retains code-point correction. Structural markers remain
individually forward-editable. Byte offsets are clamped to UTF-8 boundaries.
No source text is normalized or converted.

Ten regressions pass: six adapted upstream cases plus Telugu/accents/emoji,
whole-text regional-indicator context, malformed byte offsets, marked-word and
emoji double clicks, and Telugu deletion/undo/redo with unchanged Anu private-use
and Latin source bytes. All seven gates pass: 3,300 tests, zero failures, seven
existing ignores and twenty WASM packages. The current Mac session, installed
app, version and GitHub remain unchanged.

## Batch 8 — P11.42

Implemented #3481 stale own-file saves, followed by #3425 persistent save errors.
A transient SHA-256 baseline records exact native bytes opened or last written.
After the existing atomic writer stages bytes/metadata and flushes, a bounded,
streaming read checks the own destination before persistence. Save, same-file
Save As/Copy and native IDML output share this guard. Canonical/dot/symlink/hard-link
aliases are checked; ambiguous deleted case aliases are conservative on Mac and
Windows. Different-path Save As retains explicit replacement and rescues work.
Foreign IDML/INDD/PageMaker imports continue to start untitled and never acquire
the source file as their native save destination.

A refusal retains disk bytes, document allocation, path, dirty state and undo.
Recovery carries the verified baseline; older checkpoints without one require
Reopen/Revert or a different-path Save As. Checkpoint suppression includes the
baseline so Save a Copy over the own file refreshes recovery metadata. Sharing
an own-file baseline with guard snapshots preserves successful local writes across
later command rollback; different-path Save As keeps independent baselines.
Existing ownership, ACLs, xattrs, permissions and symlink semantics remain in the
atomic writer. This is optimistic detection, not cross-process exclusion; a
writer racing final verification/rename can still win that window. The two new
direct dependencies (sha2 and same-file) were already locked; no package version
or document codec changed.

The existing generic UID-bound file-dialog continuation covers the applicable
#3274 scenario: actual IDML export tests switch documents and close/reuse the
original index before answering. Pagenor has no upstream IDML compatibility-loss
confirmation flow to port. Native UI IDML output now uses the guarded engine
writer; the browser retains its download writer. Save and IDML write errors stay
in the existing persistent alert, with a filename heading and readable reason.
Quit retains its prior confirmation/retry path.

Fourteen new regressions pass: ten engine cases cover competing writers, copies,
aliases, deletion, staging-time changes, recovery and rollback; four UI cases
cover UID-bound output, a closed origin, native IDML conflict presentation and
persistent save failures. The first Revert fixture incorrectly used a clean
document; it was corrected to exercise actual unsaved work. The IDML alert branch
was then completed and the final source revision fully rerun. All seven gates
pass: 3,314 tests, zero failures, seven existing ignores and twenty WASM packages.
Offscreen filesystem-error and stale-save alerts were inspected, with the source
work still open behind them. Current Mac session, installed app, version and
GitHub remain unchanged.

## Batch 9 — P11.43

Adapted in sequence: #3184 unused-layer preservation, #3892 bounded IDML nesting,
#3394 InDesign line-style records, #3810 overlapping automatic character styles,
#3065 generated-merge privacy and #3164 merge-field line breaks.

Unused-layer discovery traverses inactive group states and anchored items in body,
cell, footnote and endnote stories. Deletion keeps a valid active layer and remains
undoable. IDML conversion prunes excessive nested tables/footnotes (8), page items
(32) or generic elements (96) with a bounded warning before recursive conversion;
ordinary wrappers and sibling notes survive. The existing XML parser budget remains.
A synthetic 1 MiB thread validates the import limits. Graphic-layer override trees
are absent from this importer and are not introduced here. Line styles read real
`AllLineStyles` records and the legacy spelling; unmodelled repeat rules are omitted.
Export writes the standard name and an explicit nonrepeat marker.

Automatic styles combine all covering rules in application order; later explicit
attributes override earlier ones without losing independent attributes. Explicit
text formatting remains authoritative. A boundary sweep avoids scanning every rule
for every text segment. A 20,000-match regression and inspected offscreen render
show the symbol retaining its underline, magenta colour and raised baseline.

Generated merge documents discard linked source paths, raw rows, unused columns,
excluded records and placeholders while retaining the template identity for remerge.
The original template keeps its data. Generated documents also retain ownership of
their document-font scope after the template closes. Inserted text values normalize
CRLF/CR/LF to forced line breaks, including typed fields in cells and notes, while
preserving field formatting and unknown markers. This does not normalize source
rows or PageMaker content; image/QR/link values retain their own paths.

Twelve new regressions cover these behaviours. The IDML grouped-style fixture was
corrected to its imported `Text/Body` name; an existing merge assertion now checks
intentional removal of generated source data. All seven `cargo xtask ci` gates pass: 3,326 tests, zero failures, seven
existing ignores and twenty WASM packages. No installed app, current Mac session, version or GitHub changes.

## Batch 10 — P11.44

Adapted sequentially: #3353 imported optical-size names, #3389 installed-source
precedence, #2672 legacy-family substitution reporting, #3459 initial-scan latency
and composition invalidation, and #3020 missing-font open results.

Optical-size styles retain their imported label, named weight and other axes;
only a real opsz axis is accepted. Optical Text/Display qualifiers are supported
without confusing width qualifiers with styles. Malformed, nonfinite and nested
optical prefixes do not recursively resolve. Existing custom-axis base-style
availability remains unchanged. The newer upstream WWS-pair model is absent and
is not introduced in this adaptation.

Pagenor deduplicates discovery metadata before loading, so installed-before-app
precedence applies at that step too, as well as family and fallback file order.
Regular/named, optical and custom-instance lookups can upgrade an app copy after
a preferred installed copy appears; existing layout handles remain valid. Document-local precedence remains.
Alias resolution reports another face as a style substitute without loading every
canonical menu face. Loaded exact/nearest faces and the style lists painted by text controls no longer
wait for an unfinished initial scan. Composition/index signatures capture discovery generation/readiness
before drawing; damage compares stable face ids. Existing host texture invalidation
is retained. Upstream's newer style-attempt/CMYK viewport cache architecture is not
ported into this older renderer.

Successful native, IDML and byte-based opens add `missingFonts`, including requested
and substitute identities and character counts, after document-font loading. One
bounded summary names at most six fonts and preserves earlier import warnings.
Known fonts add no warning. The CLI prints open warnings to stderr. Existing Open
Recent/Find Font handling already shares the normal open path. Its offscreen view
was inspected with the new summary visible and unchanged source text behind it.

The initial synthetic CLI/visual setup needed an explicit text selection before
applying its missing font; the corrected fixture uses the returned story reference.
A warm-upgrade regression found an earlier face-construction filter that also
needed the preferred-source rule; it is corrected. Optical labels additionally
verify that the requested family names the resolved face. A task-owned incremental
UI linker-cache failure was resolved by clearing only that generated cache. The
next full run reached tests and exposed a shared-global-font assumption in an old
cache-reuse fixture. That fixture now runs in an isolated child test process with
stable font discovery, retaining every original reuse/invalidation assertion. No
production workaround, test skip or broader cache deletion was used. The complete font suite passes (119 tests), including the three earlier lazy
canonical-style/localized-alias regressions. Optional reads are deferred only while
an initial scan is actually in flight; synchronous lazy discovery remains available
when none has started. Both entry points reset the in-flight flag on completion or
unwinding. Alias classification follows document/loaded/catalogue style preference
using metadata and preserves localized lookup laziness.

All seven `cargo xtask ci` gates pass: 3,340 tests, zero failures, seven existing
ignores and twenty WASM packages. Fourteen new regressions pass. The final offscreen
warning was inspected with the full synthetic text selected: one missing family,
the substitute face and unchanged text. Native Windows/Linux execution and optional
craft-fonts glyph fixtures are not claimed. No app/session/version/GitHub changes.

The remaining #3459 UI readiness-only canvas/SVG texture transition is queued for
the next UI batch. Its prepared adaptation and two-pane regression are outside
the repository until this validated batch is committed.


## Batch 11 — P11.45

Completed #3459's UI/render readiness follow-up, followed by #3844 PDF filename
memory and the applicable menu-warning scope of #3938. A catalogue readiness-only
transition invalidates shown and pending canvas output in both panes before
collection, refreshes Find Font state, and changes SVG text cache keys even if
the generation was already published. Raster keys remain independent of fonts.

PDF filename suggestions are session-only and keyed by the source document's
stable UID. Only successful writes/downloads update them. Automation titles win;
the normal GUI carries a private filename hint separately from document metadata.
Cancel/failure retains the last name, asynchronous completion uses its original
source, and closed documents cannot be resurrected. IDML/HTML exports leave these
names alone. No document content or native codec changes.

Successful menu exports preserve their warning reports, show the filename and
warning list in the existing alert, and report the warning count in the status
bar. Failed delivery shows no success/warnings alert. The shared transport retains
explicit export parameters, including tagged-text format, and supports the existing
browser download service. PDF completion retains its progress/completion UI.
Upstream's newer batch-layout/version export dialogs do not exist here and are
not introduced for this warning fix. Missing-font summary grammar is corrected.

Ten new regressions pass. All seven source gates pass: 3,350 tests, zero failures,
seven existing ignores and twenty WASM packages. Final PowerPoint-warning and PDF
options views were rendered offscreen and inspected; real synthetic output bytes
and native/browser picker continuations are checked by tests. No installed app,
running Mac session, version, GitHub, fonts, assets or Craft UI changes.


## Batch 12 — P11.46

Implemented #3537 print job options, then #3704's grouped Print form, against
the already-pinned craft-print API. No library or frontend migration. Collation,
duplex, grayscale, scaling, odd/even page positions and reverse order are forwarded
through the existing spooler. CUPS driver options have a 400-entry cap, use the
backend's keyword grammar, and reject reserved/case-duplicate keys or use on other
backends. `file.printerOptions` exposes the existing driver-option query. Invalid
job settings are rejected before PDF generation/submission. Copies are whole
numbers from 1–999. Existing default scaling and printer-default duplex remain.

Print now uses the shared PDF report path, retaining supported conformance, image
compression, flattening, marks/bleed and warning behavior. The returned page count
is the actual exported sheet count. A stray path cannot cause an export write.
The General, Setup, Marks and Bleeds, and Output groups fit the existing dialog.
Print/PDF share their marks fields and measure validation. Legacy `marks: true`
expands once, so unchecking individual marks sticks. Numeric/boolean flattener
values retain their types; empty choices use defaults. Errors keep the draft; a
changed source document is refused. Success/warnings retain print-specific status.
No unsupported PDF/X-1a choice or driver-properties frontend is introduced.

Eight new regressions pass, including real checkbox/cancel input and PDF MediaBox
checks for page order. All submission tests are mocked or dry runs; no real print
job is sent. All seven gates pass: 3,358 tests, zero failures, seven existing ignores
and twenty WASM packages. Offscreen default/selected/cancelled views are generated
and the selected form is inspected with all groups fitting. Native Windows/Linux
printer execution and printer hardware remain untested in this local Mac pass.
Installed app, running Mac session, version, GitHub, fonts and assets are unchanged.


## Batch 13 — P11.47

Implemented #3739 using Pagenor's shared PDF report/options and pinned egui dialog.
The Book panel opens a distinct Book PDF dialog with the same preset, range,
compression, bleed/marks, flattening and supported conformance/tagging controls.
Ranges count positions through the whole book. Book export has its own book
identity and dialog id; a delayed save response refuses a changed/closed book,
uses application binding and keeps unrelated document activation/preferences
and per-document filename memory intact. Cancel and invalid fields retain drafts.

The backend rejects unknown options, duplicate/oversized inputs and unsaved open
chapters. It maps book-wide ranges into chapter-local pages in book order, preserves
source files, loads/owns each chapter's private font scope through rendering, and
prefixes chapter warnings. All-page selection avoids a whole-book page-index
allocation. PDF parts retain existing bounded inputs/output, and sizes are read
from one PDF parse per part. The existing vector merger now carries trim/bleed
boxes through normalized page transforms. A single contributing chapter bypasses
the merger, retaining its tagging, standard, author/view metadata and artwork.

Explicit options the multichapter merger cannot preserve are refused before a
write. The UI explains the one-chapter requirement for tagging and standards.
Page transitions lost on merging are reported. The existing merger also does not
carry interactive annotations, and Book export remains synchronous; no broader
interactive-PDF merger or new worker framework is claimed.

Six new tests pass, including rendered comparisons of two chapters whose private
fonts share a family name but contain different glyphs. Their scopes close after
export and do not become globally available. Actual PDF trim/bleed dimensions,
metadata/structure, source-file preservation, error/cancel and delayed-answer
guards are verified. All seven gates pass: 3,364 tests, zero failures, seven existing
ignores and twenty WASM packages. Default/selected/return Book views are rendered
offscreen; the selected form is inspected with all fields fitting. The synthetic
range export produces two pages while an unrelated open document stays active.
Installed app, running Mac session, version, GitHub and font installation are
unchanged. No fonts/assets or document-codec changes.


## Batch 14 — P11.48

Implemented #3453 and #3935 against the existing PDF report pipeline. Export
waits for the initial font catalogue metadata on its worker, then examines the
original composed source before transparency flattening/rasterization. Missing
families and requested styles report the actual fallback. Visible missing glyphs
report rendered characters/codepoints, including generated note labels. Warnings
are deduplicated, bounded to twenty displayed characters per face and 512 entries,
and use requested style data retained in transient RunStyle, without model/codec
changes. No source text, legacy Anu private-use meaning or font bytes are changed.

The scan uses the writer's sheet/spread/bleed areas and considers printable layers,
masters, groups, clipped/pasted content, notes, cells, anchors and type on a path.
Ink bounds, transforms and paint determine visibility; hidden, nonprinting,
unpainted and overset-only text do not produce warnings. Type-on-path rendering
and diagnostics share the same glyph-transform visitor. Complex clipping remains
conservatively bounded by rectangles; no general clipping solver is introduced.

Twelve new regressions pass, including automatic/GREP styles, missing font/style,
legacy aliases, generated labels, source preservation, bounded diagnostics and
actual transparency rasterization. A fixture initially placed one unbreakable
word outside the page; it now wraps in a large frame and asserts no overset,
retaining all original warning assertions. The final flattening test asserts the
flattening warning, so it verifies actual rasterization. Native-only Book helper
imports/fields are cfg-guarded to keep the web build warning-free.

All seven cargo xtask ci gates pass: 3,376 tests, zero failures, seven existing
ignores and twenty WASM packages, with no compiler warnings. The offscreen export
completion and unchanged-source views were inspected; the alert identifies both
the substituted family and U+10FFFD. The first visual script used a wrong synthetic
story id; the corrected script reran successfully and retained the real assertions.
No installed app, Mac session, fonts/assets, dependency, version or GitHub changes.


## Batch 15 — P11.49

Implemented #3460's group extraction in the existing egui Layers panel first,
then #3275's applicable browser read ordering. No frontend or native background-open
framework is migrated. Native opens in this Pagenor base are already synchronous.

An ordinary group member can be dragged onto a layer or above/below a top-level
object. Reordering inside its own group still works; dropping into another group's
contents is refused. The existing selection-square action still moves the whole
group. The backend requires an explicit boolean extract option, siblings on one
spread, editable sources and ordinary group ancestors. Locked ancestors/layers,
pasted-into frames and multi-state containers cannot lose their content this way.
A private candidate preserves spread transforms, source stacking, text stories and
legacy private-use bytes, validates the destination, then commits one undo step.
An invalid destination leaves the document/history unchanged; empty groups remain.

Browser file reads keep their existing captured ImportRequest purpose/target.
One shared queue retains request order across picker and dropped-file reads, while
reads may finish independently. Failed/cancelled slots release later completions;
duplicate/stale completions are ignored. Delivery happens under the queue lock to
prevent a later completion overtaking the released batch. Native asynchronous
queue/repeated-path promotion behavior is not imported into the synchronous host.

Seven new regressions pass: three engine extraction controls (nested transforms,
source order/text, locks, special containers, atomic errors, undo/redo), two real
offscreen Layers drag tests, and two ordering/cancellation/duplicate-completion
controls. All seven gates pass: 3,383 tests, zero failures, seven existing ignores
and twenty WASM packages, without compiler warnings. The targeted seven-test
Layers suite also passes. Before/extracted/undo panel views were rendered offscreen
and inspected. No installed app, current Mac session, fonts/assets, model/codec,
dependency, version or GitHub changes.


## Batch 16 — P11.50

Implemented the applicable #3753 Word-note paths, followed by #3812 IDML
accessibility metadata and #3884 EPUB declared-language output. Existing formats,
Rust architecture, import budgets and pinned libraries are retained.

Word import keeps styles used only in footnotes and their based-on definitions,
plus local reference-run formatting. Placement style maps, automatic conflict
renames and Remove Styles recurse through notes, endnotes and cells with a depth
bound. Renaming leaves source runs intact so Markdown emphasis behavior remains.
Unicode text is preserved; the existing DOCX table-to-plain-row behavior and absent
Word endnote parser are not replaced by a larger import subsystem.

IDML reads/writes custom alt text and decorative/artifact flags on frames and groups,
including object-style inheritance and item overrides, using fields PDF already
honors. Unset records are omitted, custom text survives alongside an artifact flag,
and unsupported XMP-derived alternatives produce an explicit import warning.

EPUB defaults to the majority declared language of exported root-story text, counting
Unicode characters rather than UTF-8 bytes and excluding deleted/hidden/excluded
content. Explicit BCP 47 language options retain their validation and take precedence.
Paragraphs and runs receive lang/xml:lang attributes where they differ. Display
language names use the existing document normalizer; font/script guessing is not
introduced. Ordinary HTML output keeps its old behavior. Fixed-layout EPUB gets
matching package/page root language metadata. Its flattened text and the older
writer's absent nested-story output do not gain the newer per-run/nested writer.

Ten new regressions pass: four Word/placement controls including a cell endnote,
two IDML inheritance/round-trip controls, and four EPUB language/markup/source
preservation controls. The seven newly linked import/export tests also pass in a
direct focused run; three placement controls pass in the full engine suite. A test
registration script needed an older module directory created, and linting required
EPUB's now-empty default to be derived; both are corrected. All seven final gates
pass: 3,393 tests, zero failures, seven existing ignores and twenty WASM packages,
without compiler warnings. No installed app, running Mac session, font/assets,
document-codec, dependency, version or GitHub changes.


## Batch 17 — P11.51

JPEGs use their EXIF orientation consistently for canvas/clipboard pixels, display
sizes and density axes. PDF applies the matching image-space transform while
retaining the exact original JPEG stream, including when image compression is
requested. No JPEG recompression or new colour conversion is introduced. One
bounded marker walker handles orientation and resolution, stops at image data,
and refuses malformed/truncated segments; pinned image decoders are retained.

Embedded WMF import can extract a readable BMP, JPEG or PNG bitmap using Rust,
without platform GDI or a new dependency. Bounds are 64 MiB input, four million
decoded pixels, eight candidate decodes and 100,000 records. Unsupported/vector
records are not rendered; partial results and absent supported bitmaps warn.
The old IDML MIME sniffer now recognizes BMP and reads its header dimensions.
Linked WMFs and full vector WMF interpretation remain outside this change.

Seventeen new regressions pass: eleven WMF decoder controls, two JPEG raster/
metadata controls, two original-DCT/PDF-transform controls and two WMF IDML
integration controls. Initial integration failures exposed the missing BMP sniff
and a test selecting an unrelated JPEG in the shared fixture; both are corrected
without weakening the pixel, geometry, MIME or warning assertions. Direct WMF,
PDF and IDML runs pass. An independent Pillow oracle checks all eight EXIF
orientations through actual placement, canvas, PDF export and PDF re-rendering:
64 corner samples match exactly (maximum channel error zero). The final comparison
was inspected and the export returned one page without warnings.

All seven cargo xtask ci gates pass: 3,410 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. No installed app, current Mac session, font/assets, dependency, version or GitHub changes.


## Batch 18 — P11.52

Adapted #3748's recorded PDF Bounding Box crops in the existing asset, IDML,
rendering and link paths. Import retains raw page user-space bounds; rendering
uses them only for content crops while they lie on the page and contain the
actual drawing. Invalid, outside or stale bounds fall back to measured content.
Cache and asset/import deduplication keys distinguish different recorded crops
of the same source. Relink measures the replacement; Update retains valid bounds.
Scaled graphic clipping/wrap outlines keep their world geometry on IDML export
and reimport. Legacy IDML export derives missing recorded bounds in a private
view and reports unreadable source positions, including in package reports.

The optional metadata defaults when absent. Native format revision 9 prevents
older readers from silently discarding recorded bounds; format 8 and older
files still load. The application version remains unchanged during this local
development pass. Newly saved format 9 files require a build that supports it.
Existing source PDFs, document text and private fonts are preserved.

Also adapted #3354's independent asset traversal correction: excessive nesting
no longer stops visits to later reachable siblings. Pruning remains conservative
when traversal is incomplete. Its Object Layer Options fields/UI are absent in
this Pagenor base and remain deferred; no layer metadata is invented or erased.

Eleven new regressions cover padding/stale/malformed bounds, rotated pages and
nonzero origins, shared-byte cache isolation, update/relink, native compatibility,
IDML positions/clips/wrap, legacy export warnings, optional metadata/deduplication
and reachable sibling traversal with conservative source retention. Existing
fully enumerated synthetic Asset fixtures were updated for the optional field.
Compatibility fixtures use the model's actual camelCase keys and assert removal;
a disallowed test-only unreachable macro was replaced by a checked match.

The offscreen proof preserves the 80 x 120 pt artwork and all 40 pt padding through
IDML and PDF. IDML is pixel-identical and retains the original PDF bytes and raw
bounds. PDF re-render differences are confined to one-pixel antialiasing edges;
interiors, padding and geometry match. The annotated comparison was inspected.

Build verification spans 9–10 December. Compiler scratch and ordinary test
fixtures now use the external drive; only engine unit tests use the internal
filesystem for the unchanged group-ownership regression. A task-only Cargo
runner restores Rust's library path after the macOS shell clears it. Lower build
and test concurrency limits memory pressure. Old inactive generated caches were
cleaned under the user's earlier authorization; old installer caches were moved
with verified checksums and preserved links. Source, app bundles, current session,
documents and final outputs were preserved; Vectnor was excluded.

All seven cargo xtask ci gates pass: 3,421 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. The installed app and current Mac session are untouched; no new font/art assets, dependencies, app version or GitHub updates.

## Mark-paint compatibility decision

#3769 is deferred after checking the older writer. `shape_segment` gives a source
cluster's length only to its first glyph; continuations have length zero. PDF
`run_text` retains its previous-source state only inside one paint run, then uses
the reverse cmap for a continuation separated by another paint. Retaining normal
clusters across new style cuts therefore needs matching source ownership or
correctly scoped ActualText. This is a source-level compatibility finding, not an
end-to-end PDF reproduction. Nested public tagged sections can panic in pinned
Krilla; empty Unicode mappings can also fail strict validation. The broader newer
writer is not migrated for this proposal. Existing #1150 mark/lam-alif/joining
behavior remains. Six standalone exploratory mapping controls do not establish
product integration coverage, and that prototype is not applied.


## Batch 19 — P11.53

Adapted #3756 to the pinned PDF writer: generated bullets and numbering have
separate Lbl and LBody tags inside LI/L. Nested levels, explicit restarts and list
names retain hierarchy and ordering; heading export tags take precedence. Empty
non-list paragraphs, tables and intervening content split lists without changing
source text. Threaded stories share one logical list across pages. No new tagging
framework, anchor/hyperlink model or library version is introduced.

Adapted #1154 cell-height fitting to actual painted glyph bounds, round text
stroke joins, underline/strike bars including tabs, inline objects and owned
paragraph rules/shading/borders. A separate font extent preserves shared baselines
for centered/bottom cells. Footnotes and their separator remain measured with
full note bounds; exact-height rows mark overset and suppress decorations belonging
to hidden paragraphs. Existing insets, row constraints and source text remain.
The newer Shatai/stroke-behind-fill/rule-baseline models are absent in this base
and are not invented by this adaptation.

Eleven new regressions cover five tagged-list structures and six table controls:
cap height, stroke/tab ink, paragraph rules/no-paint, shared baseline alignment,
overset decoration cleanup and Unicode footnote/source preservation.

Synthetic regression swatches use the actual built-in Black swatch constant; the
public-command proof uses [Black] and [Paper]. The initial fixture's unrecognized
unbracketed names were corrected before accepting any visual result.

The same synthetic table was rendered with the preceding and updated offscreen
harnesses, exported as PDF and re-rendered. Before, its border ended at y=219 and
the rule/underline reached y=231 (12 px below). Updated canvas and PDF both put
the border at y=229 and the deepest ink at y=228. Public commands, preflight and
one-page export all succeed with no warnings. The annotated comparison was
inspected. Test documents and fonts are synthetic; the installed app is untouched.

All seven cargo xtask ci gates pass: 3,432 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. The installed app and current Mac session are untouched; no new font/art assets, dependencies, app version or GitHub updates.


## Batch 20 — P11.54

Adapted the undo-history copy cost from #3478 with bounded shared chunks. Each
chunk holds at most 64 shared entries; command rollback retains the existing
outer Arc snapshots. Appends and oldest-entry eviction copy only chunk references
rather than all history entries. Undo/redo pops clone at most one shared entry.
Evicted source documents are released as soon as rollback snapshots expire.
No document item/story collection, command semantics, serialization, save-conflict
baseline or panic-recovery protocol is replaced.

Three new controls compare 12,000 branching operations/snapshots with a Vec model,
count entry clones, and count released documents through 250 full-history evictions.
Existing nested-command, undo/redo, history-limit and panic rollback controls run
with the shared stack. The broader upstream persistent ItemList/StoryMap and
post-edit cache rewrite is deferred: this older base retains its document
containers and no-panic contract. This is a partial adaptation, not a claim that
all frame.create work is linear.

Integration checking identified grouped scripts' truncate operation. The shared
stack now drops whole newer chunks and copies only a bounded partial tail, with
no entry clones. The random model, clone counter and lifetime controls also cover
truncation, truncation beyond the current length, emptying, and rollback snapshot
retention. Existing script-run grouping tests verify the public caller.

Two existing canvas snapshot helpers accept the shared history type instead of a
flat slice; they still serialize and compare every label, source document and
selection. Their assertions are unchanged. Initial integration checks caught
these type annotations before the test build, and the full gate is rerun.

The actual history module's three controls were also compiled directly, with only
a dummy default entry type for isolation: all pass in 0.03 s, including the new
truncation branches. This checks the live production module, not copied stack
logic, while the complete engine/UI integration build continues.

With the full build idle, the same synthetic CLI workload was timed before and
after (debug-profile Mac build, three runs per size, median seconds, nice 10).
The first 125-frame process is cold-start warmup and is excluded from comparisons.
Every run asserts exactly N+1 completed commands and no failure.

| Frames | Before (s) | After (s) |
| --- | --- | --- |
| 250 | 0.011865 | 0.012030 |
| 500 | 0.021431 | 0.016748 |
| 1000 | 0.047700 | 0.032396 |
| 1500 | 0.093998 | 0.055982 |

At 1,500 frames this is about 40% less elapsed time; the smallest size is within
measurement noise. These are headless Mac command timings, not desktop/Windows
latency measurements. Larger document-container work remains unaltered, so no
claim of fully linear frame creation or a whole-app speedup is made.

All seven cargo xtask ci gates pass: 3,435 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. The installed app and current Mac session are untouched; no new font/art assets, dependencies, app version or GitHub updates.


## Batch 21 — P11.55

Adapted #3797 into side-effect-free macOS packaging helpers. Single-architecture
builds are copied as thin binaries; universal builds merge both inputs. The exact
sorted lipo architecture set must match the requested target before signing.
CLI smoke checks run natively when compatible, use Rosetta for Intel-on-ARM when
available, and explicitly warn when the host cannot run the requested architecture.
Failures from an executable CLI remain failures, never successful skips.

Synthetic tests cover exact/missing/extra architecture slices, single-copy versus
universal merge, native and universal execution, both cross-architecture skip
paths, Rosetta execution, and propagation of version-command failure. The helper
contracts are included in the existing release-package test entry point. Existing
PageMaker helper staging, owner app/document icons, signatures and legal notices
remain in the package path. No installer, disk image, signing/notarization request,
installation, publication or running-app action is performed by these tests.

Packaging-only Python tests use an isolated, temporary YAML reader with a pinned
wheel hash; this is not a runtime or repository dependency. Shell syntax is checked
for both scripts. Native Windows/Linux GUI operation is not claimed by local Mac
source tests; their packaging contracts and shared Rust/WASM paths are checked.

Both bash syntax checks pass. The three new architecture controls pass, and the
complete release-package suite passes all 27 tests, including its wrapper for
those controls. Windows setup/converter/association checks, Linux/Flatpak routing
and bounded staging, and the Mac owner-icon/PageMaker staging contracts remain.
The suite exposed an existing fixture that put a Python interpreter path containing
spaces directly in shebangs. Quoted shell launchers now dispatch those mock Python
scripts without recursively invoking the builder substitute. The focused Mac
staging test and full suite pass afterward; no package assertions were removed.
Shellcheck is unavailable on this host and is not claimed as a completed check.

All seven cargo xtask ci gates pass: 3,435 tests, zero failures, 7 existing ignores and twenty WASM packages, without compiler warnings. The installed app and current Mac session are untouched; no new font/art assets, dependencies, app version or GitHub updates.

## Queue closeout

Queue disposition for the pinned review snapshot (through #3943).
#1150: existing mark/lam-alif, tracking and cluster regressions already implement the proposed behavior; no duplicate shaping patch.
#1152: not adopted. It deliberately makes non-World-Ready text unjoined and ignores bidi, and changes the IDML default to that mode. Pagenor keeps its Unicode/Indic-friendly default shaping. A future explicit compatibility mode needs an independent document policy and UI design.
#3242: not adopted. The larger limit relies on streaming Storage::Linked data, absent from this base. Raising a fully embedded read budget to 1 GiB would increase memory pressure. Existing bounded reads and linked-asset behavior are retained.
#3354: independent reachable-sibling traversal fix adopted. Object Layer Options requires absent GraphicLayerOptions model/render/import/export/UI; no invented layer records.
#3478: history-copy bottleneck adapted and benchmarked; broader persistent item/story container and cache migration remains outside this bounded port.
#3769: deferred after pinned PDF source-ownership analysis; standalone paint mapping prototypes do not establish safe PDF integration. Existing #1150 preserved.
#3797: architecture exactness/smoke compatibility adapted and synthetic package contracts tested.
#3895/#3790: dependency-led PDF/X changes need matching writer versions; preserve pinned libraries and existing export contract.
#3900/#3248/#3682: Craft UI/framework migration replaces working frontend and pinned libraries; not cherry-picked as UI fixes.
#3143: newer proxy-image architecture is absent; retain existing bounded image path.
#1443: alternative native PageMaker reader needs an independent corpus comparison of byte preservation, fonts, layout and images across versions/platforms. Keep the verified raw-byte V2 helper required by the owner rather than silently replacing it.

All 69 proposals in the pinned review snapshot have an explicit disposition. No
pending adaptation is silently reported as complete. Native Windows/Linux GUI
operation and real signing/notarization were not exercised on this Mac; shared
Rust/WASM and synthetic package contracts were checked. This work changes local
source only: version 0.15.1, installed app, current session and GitHub stay unchanged.
The format-9 compatibility guard from P11.52 remains documented above.
