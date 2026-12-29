# Pagenor upstream provenance

Pagenor is an independent derivative of DesignCraft.

Initial upstream DesignCraft revision:
`f4a4c9709b7c552800f15ba3d1f0f68dd75fa165`

Original DesignCraft copyright:
Copyright (c) 2026 ArtCraft Team and the DesignCraft contributors.

The upstream software is available under MIT OR Apache-2.0. Pagenor retains
the applicable original copyright, licence, attribution, and third-party
licence notices.

The ArtCraft and DesignCraft names are referenced here only to identify the
origin of the upstream work. Pagenor does not use ArtCraft trademarks as its
product identity.

## Reviewed upstream adaptations — P00.2 (2026-10-09)

The following MIT OR Apache-2.0 upstream contributions were adapted locally.
Pagenor retains the original licences and copyright notices. Author logins identify
source contributions and do not alter the generated contributor registry. Changes
use Pagenor product identifiers and preserve its current font/recovery architecture
and `.pgnr` naming. These are selected patches, not a whole-branch merge.

| PR | Source author | Inspected head revision | Adaptation |
|---|---|---|---|
| [#168](https://github.com/storytold/designcraft/pull/168) | @DWAA1660 | `412962d9f8eb5bb913d07254bca6ea2035a20137` | Windows DX12 default and explicit backend overrides; Pagenor troubleshooting. |
| [#152](https://github.com/storytold/designcraft/pull/152) | @skylartaylor | `6a53d95895e5a1de1ac2d95b6d3bd77508cab61d` | Separate export text/attribute/story/CSS contexts and normalize language/MIME metadata. |
| [#149](https://github.com/storytold/designcraft/pull/149) | @jahala | `c63ca54227d72a5a4e030ad028de1beb3f2d512d` | UTF-16 surrogate pairs in RTF/Tagged Text and round trips. |
| [#147](https://github.com/storytold/designcraft/pull/147) | @jahala | `1ed206642f4a0a55592d355107a03abf53b93678` | Validate deferred raster decodes before writing PDF; skip damaged images. |
| [#146](https://github.com/storytold/designcraft/pull/146) | @jahala | `c84eb56258af9908957f38ee2f2cb67ba709e1aa` | Unsaved-close modal for menu/shortcut/tab; current UID/recovery flow and .pgnr test path. |
| [#143](https://github.com/storytold/designcraft/pull/143) | @aiongg | `7d064f268e6893f814c91988c41432287b44a10d` | Font-menu portion only: search/favourites/keyboard shared across fields; dot-family filter is UI only. Existing task-bar position behavior retained. |
| [#137](https://github.com/storytold/designcraft/pull/137) | @jahala | `7c739feb6f7ad903fa7bc6e2132a68c1cc11f107` | Bound guide/column counts and checked step-repeat multiplication. |
| [#127](https://github.com/storytold/designcraft/pull/127) | @aiongg | `67c05eb22c40af59fd07b76939a2ac5c41191406` | Reject unused export options; clarify byte-offset/MCP contracts; preserve Pagenor usage and links. |
| [#120](https://github.com/storytold/designcraft/pull/120) | @skylartaylor | `bae5a92dbbf2731504e9ce2b639a0511fdcbc7da` | Preserve typed JSON values in generic command dialogs. |
| [#117](https://github.com/storytold/designcraft/pull/117) | @skylartaylor | `8662526736d8ee0c08ac61c472fac6fd5c8b317b` | Browser-safe Print, decoded startup flags and canonical MIME; retain .pgnr and legacy naming. |
| [#115](https://github.com/storytold/designcraft/pull/115) | @IHAGI-c | `36000e75f558da674b6f593af29b79cf6e565b93` | No-break hyphenation guard and regression. |
| [#111](https://github.com/storytold/designcraft/pull/111) | @aiongg | `ed3e8ba8c3921ae104cf3b2731650fa9fb89a825` | Forward macOS native Edit commands to focused fields; preserve document commands otherwise. |

## Bounded import/save adaptation — P00.3 (2026-10-09)

Adapted [upstream #154](https://github.com/storytold/designcraft/pull/154), by
@skylartaylor, at inspected head `9cb07a99641c432653a386e5f3e0eb3b8e88b160`.
All 14 source-file blob identities match the pinned head. The MIT OR Apache-2.0
licences and original copyright remain applicable.

The port adds the standalone L0 `pagenor-archive` preflight, native format and
DOCX/XLSX input/output budgets, linear bounded style inheritance and the shared
quick-xml 0.41 compatibility change. Pagenor preserves `.pgnr`/legacy reading,
current MIME, document-font scopes and owned recovery checkpoints.

Local additions reject multiple XML roots, budget padded Word-table cells,
reject duplicate ZIP entries/ambiguous asset IDs, account for actual cumulative
native reads and compare future format versions without narrowing. The engine
now propagates serialization errors through save/copy/serialize/snippet/book/
package callers; failed save preparation leaves live relative paths and saved
state unchanged. No package-path rewrite or IDML archive/resource confinement
from #155/#156 is implied. See [limits and scope](docs/pagenor/IMPORT_LIMITS.md).

## Package output adaptation — P00.4 (2026-10-09)

Adapted the package-output portion of [upstream #155](https://github.com/storytold/designcraft/pull/155),
by @skylartaylor, at inspected head `9809a9b386b9254c18e847a0771cf1eb9b970acf`.
The live PR head was verified and all six changed-file blob identities match the
pinned snapshot. Original MIT OR Apache-2.0 licences/copyright remain applicable.
The guide and descendant-aware step-repeat portions are not adopted by this task.

The port uses portable Unicode filenames, redirect checks and staged individual
file replacement. Pagenor retains `.pgnr`, fallible serialization, document font
scopes and native/memory font reporting. Local additions preflight required output
paths, prepare exports before file writes, check existing redirected ancestors
iteratively, preserve short extensions when truncating names and reserve suffix
space. Folder-wide rollback, hostile concurrent directory renaming and general
Save atomicity are not claimed. See [behavior and limits](docs/pagenor/PACKAGE_OUTPUT.md).

## Editor UI adaptation — P09.2 (2026-10-09)

Reviewed both open and closed upstream requests: 53 open and 61 closed in the
pinned snapshot. Of 58 merged closed requests, 56 merge revisions are ancestors
of Pagenor's initial revision; #132/#135 concern release packaging. The unmerged
#74/#50 are superseded. The closed #54 AI proposal is included in the remaining
feature integration scope, alongside open feature backends, at the owner's request.

The following original MIT OR Apache-2.0 contributions are adapted without
changing their licences or generated contributor registry:

| PR | Source author | Inspected head | Adaptation |
|---|---|---|---|
| [#112](https://github.com/storytold/designcraft/pull/112) | @aiongg | `9fec15876a674bd5b5c38ae00bfb0a7ec52c8561` | Responsive app/control/tools bars and accessibility labels. |
| [#142](https://github.com/storytold/designcraft/pull/142) | @jahala | `20422c47256b21338f05de5ead111166f01368bf` | Second control row remains visible. |
| [#143](https://github.com/storytold/designcraft/pull/143) | @aiongg | `7d064f268e6893f814c91988c41432287b44a10d` | Remaining contextual task-bar drag, pin and reset; existing shared font search retained. |
| [#145](https://github.com/storytold/designcraft/pull/145) | @aiongg | `63a1f03498910e74d0eab9bf9c2073f79e6f6469` | Ruler unit context menus and Properties language. |
| [#144](https://github.com/storytold/designcraft/pull/144) | @aiongg | `ca0ab6e55179b5c504a9a8626048e65f1cd1ed78` | Rich character-style options, inherited previews, sparse attributes and rename/rebase. |
| [#171](https://github.com/storytold/designcraft/pull/171) | @zydvc26s67-web | `3018c56e0c8428fead12d0e72e1de9160579dbd4` | Style delete UI and character deletion combined with #144's richer editor. |
| [#80](https://github.com/storytold/designcraft/pull/80) | @aiongg | `1ccf4fbfbe719bdd52b656284e9a83f617dc28c3` | Open/Place/drop error alerts. |
| [#119](https://github.com/storytold/designcraft/pull/119) | @skylartaylor | `637d05e776cbc0b699c16141b09cfc34a6fd71c6` | Import intent and stable target document identity across asynchronous delivery; PDF options retain bytes. |
| [#138](https://github.com/storytold/designcraft/pull/138) | @jahala | `9ec7858dc959ac47275ec27d4bc08f25ea3a8559` | Browser named-key filtering, narrowed locally to explicit key names to preserve ordinary capitalized text. |

Changed-file blob identities match all nine pinned heads. Pagenor preserves owner
branding, product URLs, `.pgnr` and legacy names, shared font search/scopes,
clipboard services and recovery ownership. Serialization remains fallible.
Local additions validate style replacements/paragraph renames, reject inheritance
cycles and rewrite nested text, defaults, note options, running headers, TOC/XML
references. Existing text traversal now includes endnotes. No remote push or
milestone completion is implied. Larger feature branches are tracked separately.

## Advanced data merge adaptation — P09.3 (2026-10-09)

Adapted [#109](https://github.com/storytold/designcraft/pull/109) and
[#125](https://github.com/storytold/designcraft/pull/125), both by @CameronGilroy,
at inspected heads `aff5c9492e62a06f277f5a8eb9627b19cbc4f259` and
`805ac702d5ab2ae5bcce3431eb9ab7245f9a2449`. Changed-file blobs match the pinned
snapshots. Original MIT OR Apache-2.0 licences and copyright remain applicable.
The dependent second proposal was compared against the first to avoid replaying it.

Multiple linked sources, JSON, source filters/sorts, record grids and the grid tool,
skipping warned records, affixes, joins, virtual fields, workbook values/formulas,
inline/remote images and merged PDF output are adapted. The panel exposes source,
filter/sort, field, record, warning and grid controls; joins, affixes and combined
sorting currently use commands, rather than additional dedicated screens.
Pagenor retains native names, document fonts, recovery and fallible serialization.
The unrelated PSD chunk optimization is omitted. Imported design documents record
source proposals and are not development instructions.

Local additions retain archive/output budgets for XLSX, limit repeated XLS strings
and padded grids, bound formula recursion/evaluation and grid planning, cap actual
file/HTTPS reads and reject URL request-line injection. Join keys are indexed while
preserving the first matching record. Details: [data merge scope](docs/pagenor/DATA_MERGE.md).

## Typography and layout adaptation — P07.1 (2026-10-09)

Adapted the dependent final branch #96, including #83/#84/#81/#106. All changed
blob identities match the pinned source heads. The original MIT OR Apache-2.0
licences and copyright remain applicable; generated contributor files are untouched.

| PR | Source author | Inspected head |
|---|---|---|
| [#83](https://github.com/storytold/designcraft/pull/83) | @aiongg | `673039f5dc7dac7804e482531d30d7a3ea328baa` |
| [#84](https://github.com/storytold/designcraft/pull/84) | @aiongg | `141a5306bf5f36a7e964e91efed5f4ff4033df43` |
| [#81](https://github.com/storytold/designcraft/pull/81) | @aiongg | `dc18c104485d2797e4846569f714b3ab8d844bef` |
| [#106](https://github.com/storytold/designcraft/pull/106) | @skylartaylor | `bed9438612e85f7d28799a6dff679ab6859c76b9` |
| [#96](https://github.com/storytold/designcraft/pull/96) | @denizkoekden | `38ec9ce7e04a3e61dd6f8d9f9be07889df6fc952` |

Drop caps/selection, first baselines, wrap/defaults, text threading/ports, snapping,
word/paragraph selection, font style linking, text/frame colour targeting, kerning
across format runs, baseline-based horizontal frame fitting and empty paragraph
mark formatting are adapted once. The inherited clipboard/control isolation change
is omitted to retain Pagenor's tested menu/control bridge and recovery behavior.

Format version 2 pins the former paragraph defaults when loading version-1/legacy
files. Pagenor retains bounded native reads and fallible serialization, u64 future
version comparisons, .pgnr names and document font precedence. The migration uses
indexed bounded style walks and includes endnotes. Current selection style traits
use scoped fonts and custom variable-axis values. No Indic phase exit is implied.

## Composite fonts and missing-font UI — P04.1 (2026-10-09)

Adapted the dependent final #129 branch, including #126, once. Source blob
identities match the pinned heads. Original MIT OR Apache-2.0 licences and
copyright remain applicable; contributor registry/profile files are untouched.

| PR | Source author | Inspected head |
|---|---|---|
| [#126](https://github.com/storytold/designcraft/pull/126) | @ShaoWenbinSaleh | `af43dd88c9fbd77c07309a24ee4a9d6345dc726a` |
| [#129](https://github.com/storytold/designcraft/pull/129) | @ShaoWenbinSaleh | `9f655739fab096e6d809f4687d403dbf28cf4ac1` |

Composite resolution/generated labels, nested objects/preflight, localized aliases,
replacement suggestions and repeated Find/Replace Font controls are adapted to
Pagenor's scoped lazy catalogue and typography pipeline. Alias retention is bounded
and shared across instances; removed faces do not regain picker entries. The exact-style
refresh invariant and document font precedence remain. The final Mojikumi repair
scope is retained; withdrawn broad preset/CID changes are excluded. Imported scope
documents describe source proposals, not development instructions. Details:
[font replacement scope](docs/pagenor/FONT_REPLACEMENT.md). No Indic phase exit or
Adobe/dongle validation is implied.

## Table direction and control contracts — P09.4 (2026-10-09)

Adapted the following original MIT OR Apache-2.0 contributions locally, preserving
licences, copyright, Pagenor identifiers and generated contributor metadata:

| PR | Source author | Inspected head | Adaptation |
|---|---|---|---|
| [#128](https://github.com/storytold/designcraft/pull/128) | @aiongg | `0f52f3ba89b1d48e31a157c2b5b49d66e29b136b` | RTL table defaults/panel, new-story binding direction and PDF/A raster interpolation. |
| [#118](https://github.com/storytold/designcraft/pull/118) | @skylartaylor | `e9cc4b49eca854dd0101cca48f8a9017d27dfd1a` | Explicit-caret typing, missing-story errors and strict render/export page contracts. |

Pagenor retains recovery-aware control quit and damaged-raster prevalidation;
import targets, document font scopes and ordinary clipboard/keyboard routing stay.
See [behavior and limits](docs/pagenor/TABLE_CONTROL.md).

## EPS/Links and editable PowerPoint export — P08.1 (2026-10-09)

Adapted the following original MIT OR Apache-2.0 proposals locally, retaining
licences, copyright and Pagenor identifiers. Contributor metadata and owner
artwork remain unchanged. Source file identities match the pinned heads.

| PR | Source author | Inspected head | Adaptation |
|---|---|---|---|
| [#150](https://github.com/storytold/designcraft/pull/150) | @skylartaylor | `b050343a6ca790d7a3e0c7167827260c114affb9` | EPS source/previews, point sizes, graphic Relink filter and transactional replacement preparation. |
| [#170](https://github.com/storytold/designcraft/pull/170) | @PhilippKrueger | `a075efccd8ab1eccb9db12e48c9bbca2309b974d` | Editable PowerPoint backend, CLI route and export UI. |

Local additions retain format-version migration and document-scoped composition,
cap actual file reads and export structure/bytes, validate geometry before edits,
keep grouped threaded text editable, and check embedding eligibility against
OS/2 metadata. The options dialog preserves errors/cancellation and shows export
warnings. The source contributor-profile change is omitted. EPS uses previews
without interpreting PostScript. Native PowerPoint compatibility and cross-platform
GUI execution are separate milestone checks. [Behavior and limits](docs/pagenor/EXPORT_INTERCHANGE.md).

## INDD subset import — P08.2 (2026-10-09)

Adapted [#98](https://github.com/storytold/designcraft/pull/98), by @denizkoekden,
at inspected head `5593c8a61e8c9ec42b76177781635cb3ac0c8f69`. Source blob
identities match the pinned snapshot. Original MIT OR Apache-2.0 licences and
copyright remain applicable. Pagenor uses a standalone L0 reader and its existing
IDML importer; unrelated layer reclassification is omitted.

Open/Place/native/web filters preserve `.pgnr`, import target identities and
scoped document fonts. Subset warnings are visible, imported documents start
unsaved, and failed conversions do not add partial documents. Local additions
bound actual input/name reads, style inheritance, model traversal, text/attributes
and generated XML pieces. No Adobe application bundle or actual Adobe-produced
fixture is copied. Tests construct synthetic documents in Rust; real-file version
breadth/fidelity remains unverified. [Supported subset](docs/indd.md).

## AI assistant and review backend — P09.5 (2026-10-09)

Adapted closed [#54](https://github.com/storytold/designcraft/pull/54), by
@ShaoWenbinSaleh, at inspected head
`21681fb3379ca55ef1c7498ecd19a8f74b16178f`. Original MIT OR Apache-2.0 licences
and copyright remain applicable. Provider services are L2, persisted review data
L1 and the UI/worker bridge L6. Pagenor keeps its current format version 3,
document-scoped fonts, import targets, clipboard bridge, owner branding and
contributor metadata. Upstream packaging changes, live examples and claims are
omitted. Local additions bound persisted input, requests, models, workers and
reports; preserve transaction/history on errors; share rebased snapshots; and
retain provider model labels and plan-use disclosure. Actual provider and native
Windows/Linux credential execution remain unverified. [Scope](docs/ai-assistant.md).


## Authenticated desktop control adaptation — P00.5 (2026-10-09)

Adapted [upstream #151](https://github.com/storytold/designcraft/pull/151), by
@skylartaylor, at inspected head `c4ca2a9dbe8980614ae9d29bbc067fdf9f3f2491`,
based on `14e677b24216396e398823ff034d9882322362d1`.
The MIT OR Apache-2.0 licences and original copyright remain applicable.

The server/client source was compared with the pinned Git blobs before adaptation.
This ports token authentication, fallible listener/client threads, connection/request/
framing/reflection/timeout bounds, loopback client destinations and click-count limits.
Desktop, CLI/MCP and automation examples use Pagenor identifiers. Existing development
rules were retained; only their local control examples were updated for authentication.
Pagenor keeps automation off by default and requires `--control`; the documentation's
previous, unimplemented environment-port shortcut was removed. Document commands,
clipboard, recovery, lazy scoped fonts, branding and `.pgnr` behavior stay intact.

Local additions remove automatic request replay after a lost reply, validate reply
IDs/status, check ID exhaustion, bound serialization before allocation can grow without
limit, propagate socket-option failures and avoid exposing invalid token values in
errors. The UI queue holds at most 16 requests and rejects overflow before dispatch;
a reply timeout does not cancel an already queued command. Incoming tokens are bounded
before copying, CRLF requests work at the byte limit, and connection slots use a
minimum-Rust-compatible compare/exchange loop. Best-effort stderr writes avoid a
broken diagnostic pipe causing a panic; capability tokens are not passed to a logger.
Regression tests exercise actual loopback transport, auth-before-UI delivery, queue
pressure, lost replies/reconnection and pointer-event bounds. Validation and remaining
platform scope are recorded in [control hardening](docs/pagenor/CONTROL_HARDENING.md).


## Desktop logging adaptation — P00.6 (2026-10-09)

Adapted [upstream #122](https://github.com/storytold/designcraft/pull/122), by
@switch87, at verified head `36255f16979853d795370d1130be4c18affd4819`.
Its logging implementation originates in `4f2595500207de49382851b275da15e23f9aa99e`;
Git records Gert Pellin as the author of both commits. All three inspected source-file
blob identities match the pinned head. Original MIT OR Apache-2.0 licences and
copyright remain applicable; no contributor registry/profile changes are made.

The logger and selected desktop/README integration are adapted with Pagenor names
and existing settings paths. Timestamped records go to stderr and a current log,
with two previous launch logs. No new dependency is introduced. Pagenor keeps
control off by default, token announcements out of the file logger, its current
recovery/clipboard architecture, lazy document-scoped fonts, branding and `.pgnr`.
The upstream environment-port shortcut is omitted; invalid explicit control ports
are diagnosed without echoing supplied values. The existing engine panic hook is
retained, with the desktop logger installed before it.

Local additions cap individual record formatting and aggregate pending bytes,
include the cap notice within the file byte budget, stop buffering after file
failures, flush the sink and preserve UTF-8 boundaries. New Unix diagnostic files
are private; exclusive creation avoids truncating a file appearing after rotation.
Startup/open/final-recovery errors use the logger, while unavailable storage falls
back to safe stderr. Tests cover closed stderr, fresh-process rotation, the existing
panic hook and control-token exclusion, as well as deterministic file failures.
[Behavior and local evidence](docs/pagenor/DESKTOP_LOGGING.md) distinguish production
logger cross-compilation from deferred native platform execution.


## Batched composition lookup adaptation — P00.7 (2026-10-10)

Adapted the performance idea and three-file proposal in
[upstream #172](https://github.com/storytold/designcraft/pull/172), by
@ZuraGuerra (Git author Zura Guerra), at verified head
`85657c9b88a4ff520d41b8c0913678a72b34f8ed`. All three source blob identities
match GitHub's file metadata. On this date GitHub marks the request closed,
unmerged and “withdrawn”; its author says it was opened in error. Pagenor's local
adaptation is independently reviewed, not an upstream acceptance claim. Original
MIT OR Apache-2.0 licences and copyright remain applicable. Contributor registries
and profiles are unchanged.

The composition signature locates a story's frame IDs in one document walk.
Pagenor retains its anchored/embedded-frame fallback, font scope, allocation
retention and existing cache invalidation behavior. Local changes replace the
source's recursive helper with iterative pre-order traversal, shared with single
lookup, and accept a resident ID slice rather than an unrestricted iterator.
Missing/repeated IDs, parent spreads and first-match ordering are preserved.
There is no persistent document index or dependency addition. Regression tests,
local before/after measurements and platform limits are recorded in
[composition lookup](docs/pagenor/COMPOSITION_LOOKUP.md). This task stays local;
no remote publication or running macOS bundle replacement is performed.

## Reviewed upstream adaptations — P09.6 (2026-10-10)

Ten UI proposals were completed sequentially with focused interaction/command
tests. These are selected adaptations from the pinned MIT OR Apache-2.0 source
heads below, not merges of their stacked branches. Existing font scopes,
branding, native format, clipboard/recovery and Rust layers are retained.

| PR | Source author | Inspected head revision | Adaptation |
|---|---|---|---|
| [#196](https://github.com/storytold/designcraft/pull/196) | @vpkoskinen | `b6ca25cf660a80be6f5a1047f0aab794658c0334` | PDF options/settings; transactional cancel/error handling, document UID guard and desktop/browser delivery. |
| [#199](https://github.com/storytold/designcraft/pull/199) | @vpkoskinen | `aeaa9f981862ceb3bcabe057ed715b02fc162832` | Whole clickable chip/name rows shared by Properties, shared pickers and task bar. |
| [#221](https://github.com/storytold/designcraft/pull/221) | @kubuntugamer | `733c4ff52473196ac6b5e8fae5879149a65ca929` | Fill/stroke chip double-click opens the existing RGB picker; safe colour conversion and popup-anchor handling. |
| [#228](https://github.com/storytold/designcraft/pull/228) | @kubuntugamer | `97b6cd6aac85f97e006de74d53da648a70daaf2b` | Canvas contextual commands with text priority, enablement, shared clipboard bridge and command undo. |
| [#233](https://github.com/storytold/designcraft/pull/233) | @kubuntugamer | `4d3e584918eb637934034306b5ca345c37c03793` | Paragraph Rules using Pagenor camelCase Rule attributes, retaining inherited/edited values; scrollable rule controls. |
| [#226](https://github.com/storytold/designcraft/pull/226) | @kubuntugamer | `d8f5f1f31274fc271de7d99927cd6e3b12d2a371` | Stable zero-height hidden control panel, retaining the existing responsive two-row contents. |
| [#231](https://github.com/storytold/designcraft/pull/231) | @kubuntugamer | `e01810d731d65c189b09efc309522fc0f8254d2e` | Interactive for PDF opens the control bar and Buttons/Forms; custom workspace restoration retained. |
| [#217](https://github.com/storytold/designcraft/pull/217) | @kubuntugamer | `78be3ce189b52526f844b66957515899a99f2e25` | Platform-aware accelerator aliases, physical Mac Control matching, normalized conflict comparisons. |
| [#219](https://github.com/storytold/designcraft/pull/219) | @kubuntugamer | `c4990aa338e8fb0ec4a81a37703381dcfabcbdee` | Record physical Mac Control/portable primary combinations; ignore held repeats and consume recorder keys. |
| [#224](https://github.com/storytold/designcraft/pull/224) | @vbasky | `6aaa4f0b753aa008f3ca18e7910083f79a58a1ad` | Shared row-distribution command/menu/panel with composed-height checks, sparse one-pass height collection and undo. |

Every changed source-file Git blob matches the API snapshot for all ten heads.
Italian translation #218 is deferred by the owner. Previously handled stacked
clipboard, close-confirmation, style-deletion, toolbar and typed-dialog changes
are not overwritten. See [behavior and evidence](docs/pagenor/EDITOR_UI_UPDATES.md).


## Release-note audit — P00.8 (2026-10-10)

Audited all 34 changes in the [v0.4.0 release](https://github.com/storytold/designcraft/releases/tag/v0.4.0),
from v0.2.1 at published release head `14e677b24216396e398823ff034d9882322362d1`.
All 32 application/workflow PR merge revisions are ancestors of Pagenor's initial
source; current implementations were checked and retained. Distribution/docs
#132/#135 are selected Pagenor adaptations in P10.2. No upstream identifiers,
branding, contributor profiles or whole-branch merge were introduced.
[Individual evidence](docs/pagenor/UPSTREAM_040_AUDIT.md). Pagenor 0.3.0 is a local
application checkpoint, with independent versioning and unchanged format 3.


## Distribution and download documentation — P10.2 (2026-10-10)

Adapted the following MIT OR Apache-2.0 source snapshots locally. All ten
changed source-file blob identities (nine from #132, one from #135) match their
pinned API/Git records. Original copyright/licences remain applicable; generated
contributor registries and self-submitted profiles remain untouched.

| PR | Source author | Inspected head | Adaptation |
|---|---|---|---|
| [#132](https://github.com/storytold/designcraft/pull/132) | @echelon | `0f3f15df61547b0cae46941d954eedf84216bd1d` | FreeBSD tar packaging, x86_64/aarch64 Flatpak bundles, AppImage zsync and unsigned release-job separation. |
| [#135](https://github.com/storytold/designcraft/pull/135) | @echelon | `c4945ce8a1756f6caadf01f6459a3aefca073a4c` | Download/build-format documentation, Windows first, adapted to Pagenor’s own repository and actual local status. |

Pagenor keeps version **0.3.0** per the owner’s instruction, format 3, `.pgnr`,
Rust layers, scoped lazy fonts, clipboard/recovery, supplied artwork and owner
rights. Existing nfpm page-layout description/vendor are retained; the default
maintainer no longer refers to an upstream address. Notices and bundled-font
licences are retained across the adapted package formats. Flatpak allows X11
because Pagenor’s Linux host explicitly selects it; network remains opt-in.

Local additions validate and bound release-tar extraction and both ELF machine
headers, keep dry-run stubs out of release artifacts, remove stale zsync metadata,
route updates to the builder’s own repository, and bound FreeBSD VM resources to
match the existing private-runner budget. Source and bundle manifests agree.
Synthetic package checks and static workflow/script checks do not establish
native installation/execution. All 34 release-note items are accounted for in
[the audit](docs/pagenor/UPSTREAM_040_AUDIT.md); actual native package/signing
validation remains a milestone task. No GitHub push or publication is performed.


## Reviewed upstream adaptations — P09.7 (2026-10-10)

The new-PR pass adapts 23 selected proposals: eight editor UI changes followed by
six compatibility fixes and nine multipage/composition changes. Pagenor stays
0.3.0. The existing architecture, lazy scoped fonts, native extension, owner
branding, clipboard and recovery paths are retained. See the per-PR author/head
provenance, combined-branch adjustments and verification limits in
[editor and publishing updates](docs/pagenor/UPSTREAM_EDITOR_PUBLISHING.md).


## New Document dialog adaptation — P09.12 (2026-10-11)

Adapted open [upstream #325](https://github.com/storytold/designcraft/pull/325),
by @moppeeer, at pinned head `e78407027e08e1c80613e83533fbe916f508a42e`.
The seven reused Rust source-file Git blob identities match the fetched API
snapshot. Original MIT OR Apache-2.0 licences and copyright remain applicable.
Contributor registries/profiles are unchanged. This is a selected adaptation,
not a merge of the upstream branch.

New Document has Recent/Saved/Print/Web/Mobile tabs, proportioned preset cards,
page settings, linked margins/bleed/slug, and command-backed saved presets.
The latest upstream popup Enter/Escape correction is included. Pagenor retains
its Welcome recent-file thumbnails, Home tool visibility, native menus, PDF/PPTX
export and font-replacement dialog footers, save/recovery/input paths and separate
owner-supplied app/document icons. Italian translation changes are deferred per
the owner. There are no new dependencies, platform adapters, unsafe blocks,
format or version changes. Pagenor stays **0.3.0**, with local changes only.

Additional input bounds cover loaded preset counts/edges, 32-bit page-count casts,
finite geometry, preset-capacity failure atomicity and the untitled counter.
Failed page-size confirmation retains the typed settings for correction. The save
popup is explicitly layered above its modal parent after a native UI observation.
Implementation and local validation are recorded in
[New Document](docs/pagenor/NEW_DOCUMENT_PRESETS.md).

## Chapter numbering adaptation — P07.2 (2026-10-11)

Adapted open [upstream #341](https://github.com/storytold/designcraft/pull/341),
by @moppeeer, at pinned head `498e3d401c8214d3f617c59af0893a2eaf62dfd1`.
Six reused Rust source-file Git blob identities match the fetched API snapshot.
Original MIT OR Apache-2.0 licences and copyright remain applicable. This is a
selected port, not an upstream branch merge; contributor registries are unchanged.

Document chapter style/source, command, book chapter resolution, variable and
cross-reference labels, and section prefix/style validation are adapted. Pagenor
also retains partial section settings, supplies the missing three/four-digit
styles, checks loaded labels and numeric conversions, preflights book inputs,
protects dirty open documents, synchronizes successful open-document numbering
and reuses the safe metadata-preserving native writer. IDML chapter numbering is
not mapped. No dependencies, platform adapters, unsafe blocks, branding artwork
or application/native format versions change. Version remains **0.3.0**.
[Behavior and validation](docs/pagenor/CHAPTER_NUMBERING.md).

## Numbering window adaptation — P09.13 (2026-10-11)

Adapted open [upstream #342](https://github.com/storytold/designcraft/pull/342),
by @moppeeer, at `9c683f3ef864cb705db3ae92f480d10684acfce7`. Six reused Rust
source blobs were verified against the pinned API snapshot. The branch's #341
foundation was already adapted as P07.2; it is not reapplied. MIT OR Apache-2.0
licences/copyright remain applicable; contributor registries are unchanged.

The dedicated section/chapter window, menu routing, side actions and shared
translations are adapted. Italian is deferred. Pagenor supplies a command-backed
atomic combined apply operation and retains prior popup guards, New Document,
export/font dialog footers, IME, save and branding work. No dependencies, unsafe
blocks or version changes. Version stays **0.3.0**; work is local.
[Behavior and validation](docs/pagenor/NUMBERING_SECTION_OPTIONS.md).

## Tabs editing adaptation — P07.3 (2026-10-11)

Adapted open [upstream #343](https://github.com/storytold/designcraft/pull/343),
by @aiongg, at `989373114be324319ff57d14596df0649a996cd0`. Nineteen pinned
Rust source-file blobs were verified. Italian is deferred; the Ukrainian-file
update is skipped because that locale is not configured in this fork. MIT OR
Apache-2.0 licences/copyright and contributor registries remain unchanged.

Tabs commands, the floating panel and Paragraph Style Options ruler, shared
controls/icons, validation through paragraph/style writers and native/IDML load
repair are adapted. Pagenor additionally rejects explicit malformed target,
string and width fields. Existing font-size presets, section window, Welcome,
IME, safe saves and lazy font scopes are retained. No dependencies, unsafe blocks,
native format or application version changes. **0.3.0**, local only.
All seven gates pass: 1,524 tests, 3 ignored; 20 WASM packages. Panel/style renders
were inspected. [Behavior and limits](docs/pagenor/TAB_STOPS.md).

## Swatch and Glyphs panel adaptation — P09.14 (2026-10-11)

Adapted open [upstream #344](https://github.com/storytold/designcraft/pull/344),
by @moppeeer, at `d361d84e3812922bb9651a9f51a2110efa97fa80`. Four reused Rust
source-file blobs were verified against the pinned API snapshot. MIT OR Apache-2.0
licences/copyright remain applicable; contributor registries are unchanged.

Four swatch-list copies now share the same width-aware renderer: hovered rows
use white-on-blue, selection shading remains, and names/grid columns avoid floating
scroll bars. Existing font-size preset and document font-scope controls are retained.
Two rendered-geometry regressions and all seven gates pass: 1,526 tests, 3 ignored;
20 WASM packages. Actual egui swatch-hover/Glyphs renders were inspected. No new
dependencies, assets, unsafe blocks or version changes. **0.3.0**, local only.
## Ruler zero point adaptation — P09.15 (2026-10-11)

Adapted open [upstream #345](https://github.com/storytold/designcraft/pull/345),
by @zydvc26s67-web, at `2cba55f623f28ffd53e553fd546d74f6553ace62`. Two pinned
Rust source blobs verified. MIT OR Apache-2.0 licences/copyright remain applicable;
contributor registries unchanged. Drag the ruler corner to set a view-local origin;
double-click resets it. Pagenor scopes drag state per pane and preserves the origin
on a plain click. Document contents/history are unchanged. Two UI regressions,
inspected actual egui renders and all seven gates pass: 1,528 tests, 3 ignored;
20 WASM packages. No dependencies, unsafe blocks or version changes. **0.3.0**, local only.

## Page-number bounds adaptation — P07.4 (2026-10-11)

Adapted open [upstream #346](https://github.com/storytold/designcraft/pull/346),
by @aiongg, at `1ec2136c841ebb0ba2bc2f52481ae9aee7e894cf`. Five pinned Rust
source blobs verified. MIT OR Apache-2.0 licences/copyright remain applicable;
contributor registries unchanged. Document Setup and section start numbers share
whole-number bounds of 1–99,999. Continuing sections use iterative, saturating
page numbering. Book list accumulation saturates; Pagenor retains its existing
checked, preflighted book pagination. Rejected setup requests leave document and
history unchanged. Loaded extreme page numbers and wide host indices are covered;
page labels additionally avoid footnote-only Symbols allocations. Initial all-seven
gate run: 1,530 tests, 3 ignored, 20 WASM packages; final integration checks cover
the additional label safeguard. Version remains **0.3.0**, local only.

## Multiple-click selection adaptation — P07.5 (2026-10-11)

Adapted open [upstream #347](https://github.com/storytold/designcraft/pull/347),
by @zydvc26s67-web, at `67f33cf279381d41f4c09099215d8ecff0ef6442`. Ten pinned
source blobs verified. MIT OR Apache-2.0 licences/copyright remain applicable;
contributor registries unchanged. Explicit TripleClick tool/control/MCP events
and text.selectLine use Pagenor's existing table/footnote-aware selection command.
The branch's older canvas rewrite is superseded by the already-working press
counter, preserving four/five clicks and quick native drawing/threading input.
Batched ruler-corner input receives the same press-origin recovery. Release-time
click upgrades recover complete double/triple clicks within one paint, without
repeating port unthread or downgrading four/five-click selection. Six added
regressions cover engine/control/MCP, rapid native-shaped egui input and ruler reset;
tool tests extend explicit double/triple coverage. Actual word/line renders inspected.

All seven final gates pass: **1,536 tests, 3 ignored; 20 WASM packages**, including
P07.4's additional hostile-file page-label safeguards. No dependencies, assets,
unsafe code, native-format or application-version changes. **0.3.0**, local only.
[Behavior and adaptation](docs/pagenor/MULTICLICK_SELECTION.md).

Native follow-up: the final 0.3.0 `uncommitted-P07.5` bundle is installed locally in
Applications; signature and independent app/document icon hashes pass. Temporary-file
reopen, numbering/chapter restore, Tabs, ruler drag/reset, word selection and the
corrected triple-click request pass. App is left on Welcome with no open documents.
A separate native test under Documents/Codex stalled at the existing synchronous
sibling document-font-folder probe (`read_dir`/kernel open). The OS/filesystem cause
is unresolved; it is retained as a validation limitation, with the sample in the
local #341–347 evidence report. Native Windows/Linux execution remains pending.

## macOS installer adaptation and version checkpoint — P10.3 (2026-10-11)

Reviewed the complete v0.4.0 → v0.5.0 comparison at release revision
`4e0e3949f1eb91c874f2a47d58c2187031f4c97e`. Its only feature contribution is
[#131](https://github.com/storytold/designcraft/pull/131), by @XusBadia, inspected
at head `ec42e542e909ba0ff75a4efb9a95012be11124ee` (merged as
`66c7ce7e96ec286a091878cc2541ee8369aa79d6`). The other release commit bumps the
upstream version and refreshes generated contributor statistics; those are not
ported. This release does not incorporate the separately adapted open #341–347.

The generator’s Git blob `6bad87a0c5485ce34416311151d2d08c026a550a` was verified
against the pinned source. Its MIT OR Apache-2.0 generator/layout approach and
package staging are adapted. Pagenor uses its existing workspace resvg renderer,
256-colour HiDPI TIFF and Pagenor volume/application names. Installer artwork is
newly composed from Appaji Ambarisha’s supplied logo/icon with bundled Inter
caption outlines; upstream artwork and trademarks are not imported. All terms
are recorded in ASSETS.md and packaging/macos/dmg/LICENSE.txt and staged beside
the background. App/document icons and signing/notarization flow are preserved.

On 2026-10-11 the owner authorised relevant version increases, including minor
updates. The local workspace advances 0.3.0 → **0.4.0** for accumulated editor,
Welcome, keyboard, chapter/section/tab-stop and distribution changes. The Cargo
version helper updates only workspace lock entries, with no external dependency
upgrade. This is not a new GitHub publication and does not replace v0.3.0 assets.
See CHANGELOG.md and docs/pagenor/VERSIONING.md.

P10.3 validation: all seven gates pass (1,536 tests, 3 ignored; 20 WASM packages),
nine packaging contracts and ShellCheck pass. Generated TIFF/layout reproduce
byte for byte; alias/HiDPI/outlined vectors/icon clearance pass. The Apple-silicon
0.4.0 development app is installed locally; native Welcome and About version,
actual DMG Finder artwork/layout, separate icon metadata and strict ad-hoc
signature checks pass. Finder’s persistent tab/path/status bars required a 100 pt
window allowance to keep the captions visible, without preference changes.
Native Windows/Linux/Intel execution and signed/notarized releases remain separate.
The existing document-font folder scan stall is not addressed by this update.


## P00.9 — upstream v0.6.0 audit and local adaptations (2026-10-11)

Inspected all 71 distinct release changes at upstream release head
`a9124a0517594ce9872f73637e7b841a4967bcf9`, comparing each individual merge patch
against this fork. [Per-item decisions](docs/pagenor/UPSTREAM_060_AUDIT.md): 45
already covered, 7 adapted here, 16 pending, 3 deferred/outside scope. Adoption is
not complete; Italian remains owner-deferred, upstream sibling branding and
readiness claims do not become Pagenor product content.

- #116, @IHAGI-c, inspected head `ac4c7e6b8ebd08b948c3c468cf8dcfe46a38bdba`:
  shared SVG font bytes/resolvers, adapted to document scopes, canonical aliases,
  selected collection faces and scope/generation-aware screen caches. Synthetic
  fonts now include PostScript names. SVG CSS variation settings remain usvg's;
  existing Pagenor text-frame named instances remain unchanged.
- #229, @skylartaylor, merge `cfac46a8d9971b28d00faa3e48755b3581b0f8c0`: mixed gradient output colour spaces and
  PDF/archival/booklet regression matrix.
- #200, @vbasky, merge `3de58750cd0aa0d766470a4b6c46d4afa15b4a1e`: CLI access to existing PDF/X checks, with
  strict argument count, bounded reads and fork-specific help/tests.
- #299, @aiongg, merge `0b69d6856ca0bca10cfe712d9f8ef724af74c8f4`: distinguish missing linked images from decode
  errors; preserve decode behavior for corrupted nonempty data.
- #258, @kubuntugamer, merge `a50d279cba5647e0e5db1f58539c97f2d8a5c618`: facing-page merge regressions adapted to
  Pagenor's explicit per-page defaults and unsupported tiling refusal.
- #269, @sawizzle, merge `a42fa206774a704cd9420aaa6218fcd21c66f3fc`: installed Pagenor CLI MCP guidance, with
  existing opt-in authenticated control.
- #398, @echelon, head `bb19cccd7e48326ae94e2004621144abd6afffd1`: tar-only Linux
  riscv64 cross distribution. Explicit C/ring/pkg-config routing, validated
  target/architecture and QEMU smoke hook; no upstream version/branding copied.
- #349, @ironinthesoul, head `f05e8f5d9876bb85dfbfe5c084331beefae75707`: behavior
  already covered by the existing host Unicode/object clipboard bridge. Native
  Copy/Cut joins the existing once-only/reversible regression; no second bridge.

Source blobs verified against Git's blob hash:
- #116 `crates/images/src/lib.rs`: `1e81115c4c33b48d3a9ec11b6e159e30e8212ebd`.
- #116 `crates/fonts/src/testing.rs`: `830f3d3584dbe9fb589a093d16b5aac394cd2c6a`.
- #398 `.github/workflows/release.yml`: `856bdbe6ec03f2724f2437629430e8f56668bb6a`.
- #398 `packaging/linux/package.sh`: `fd7fc4ef89c38ae699cf09bd7dbefebed0d8645c`.
- #229 `crates/pdf/src/export.rs`: `72b378a97e841a8269b5ceb7ab8272d9b44500d4`.
- #229 `crates/pdf/tests/gradient_color_spaces.rs`: `c523a418792cac09e598d2ae1e8e6777382a5be0`.
- #200 `apps/designcraft-cli/src/main.rs`: `b1819c3573304db1e4fc1fee3ef3ed421507cd23`.
- #299 `crates/pdf/src/export.rs`: `d92fc242bd011a565c8f1e53631aa22b866abdce`.
- #299 `crates/pdf/src/tests.rs`: `9ac53d057a783d42d9d98dff9e8c535e4b8ab626`.
- #258 `crates/engine/src/cmd/datamerge/tests.rs`: `e4636d109911081a623f0a85aed1407cc65f1d32`.
- #269 `docs/mcp.md`: `772f8a91f7a6ae09bfcf454def24fd97edec22d8`.

Original MIT/Apache notices remain. No contributor registry or owner artwork
changes. All seven local gates pass: 1,548 tests, 3 ignored, all 20 WASM packages.
Twelve packaging contracts, ShellCheck and actionlint pass; inspected canvas scope proofs and PDF extraction/raster regressions and local macOS 0.4.0 bundle verification are separate evidence.
Windows/Linux/RISC-V native execution remains pending at a release milestone.
No GitHub publication or push. Current local build: `uncommitted-P00.9`.

## P11 — editor and publishing adoption (2026-10-11, local checkpoint complete)

Owner authorized the non-CJK queue in docs/pagenor/UPSTREAM_EDITOR_ADOPTION.md.
CJK/Italian and unsafe-policy exceptions are excluded. The complete selected group is verified as local **0.5.0**. No publication.

| PR | Contributor | Inspected head | Local adaptation |
|---|---|---|---|
| [#447](https://github.com/storytold/designcraft/pull/447) | @aiongg | `c537f1ae46761f57db132f75d825a66edafd19b5` | Consume font-menu keys; accessible family fields; Pagenor fallback fixture retained. |
| [#399](https://github.com/storytold/designcraft/pull/399) | @kubuntugamer | `bfafcd5a580cb68200a5e904ff1192c7497c6de8` | Buffered hex input commits/reverts on focus loss or Return, addressing upstream review; RGB rounding. |
| [#388](https://github.com/storytold/designcraft/pull/388) | @moppeeer | `f6e96d21063bb105a17a60e97ac213b093b2b530` | Live Pencil path in layer colour and tool/UI regressions. |
| [#408](https://github.com/storytold/designcraft/pull/408) | @vxkj1211 | `b834b92c0245bc50ec656a603c6f00471a58f0a6` | Vector-drawn align/distribute icons using the existing icon system. |

First four changes: 256 UI tests pass, 1 existing ignore, and focused Pencil
tool regression passes. Upstream MIT/Apache notices and owner asset rights remain.

P11 editor additions verified:

| PR | Pinned upstream head | Contributor |
|---|---|---|
| [#446](https://github.com/storytold/designcraft/pull/446) | `eab0ac7f4bb1221db4d1099585e645d21e30f1d6` | @aiongg |
| [#373](https://github.com/storytold/designcraft/pull/373) | `1fe1ec9cc6fbc04d80532583c5c014ddb8fae2cd` | @aiongg |
| [#416](https://github.com/storytold/designcraft/pull/416) | `bf8c3486f1680e307e3f4baff478f2be9e7daa5a` | @aiongg |
| [#378](https://github.com/storytold/designcraft/pull/378) | `b84a58391fb4cf4fafab563872b2bc58527ce998` | @aiongg |
| [#415](https://github.com/storytold/designcraft/pull/415) | `971cad3c0f0332bf6ca936a81ba189493461b1e5` | @aiongg |
| [#444](https://github.com/storytold/designcraft/pull/444) | `3bda745a520e6e2ed99da8e8675f9272a8d2c30d` | @aiongg |
| [#409](https://github.com/storytold/designcraft/pull/409) | `2bdb0ea01d86cacfa3875968a36c2d4357727305` | @skylartaylor |
| [#445](https://github.com/storytold/designcraft/pull/445) | `60f2c597a573afd169f2602f868da83d1b6a869c` | @aiongg |
| [#442](https://github.com/storytold/designcraft/pull/442) | `94fa7dc2ada7344270139ed8df14c90ebafc902e` | @aiongg |
| [#448](https://github.com/storytold/designcraft/pull/448) | `f5867f26220587422c8ab993fc3360bfbe170428` | @coygeek |

P11 remaining pinned adaptations (all applied; local gates pass):

| PR | Contributor | Inspected head |
|---|---|---|
| [#393](https://github.com/storytold/designcraft/pull/393) | @con3code | `cc836fe4dffc427b7377d00c4212c94904f75e1c` |
| [#434](https://github.com/storytold/designcraft/pull/434) | @aiongg | `c0148325726139627aaff23a168dc6862ce24101` |
| [#411](https://github.com/storytold/designcraft/pull/411) | @noah1400 | `ad173006f7c0b444a19ab1e38414d0dbb6cc963d` |
| [#420](https://github.com/storytold/designcraft/pull/420) | @aiongg | `daf1a0ccb3875a6435a1d56cd4cc18c199847738` |
| [#458](https://github.com/storytold/designcraft/pull/458) | @sanyamsingh001 | `eae9ca097ca4462a80b03cfc3f6557635df4fa10` |
| [#305](https://github.com/storytold/designcraft/pull/305) | @sanyamsingh001 | `21fa11780cbea6801f3e6ad1e0a0f158595119bd` |
| [#456](https://github.com/storytold/designcraft/pull/456) | @sanyamsingh001 | `f58c21228921632d0d106c297a47dab2209ea839` |
| [#457](https://github.com/storytold/designcraft/pull/457) | @sanyamsingh001 | `9cb8d05a3843fc1075f36529e49619ade5df740d` |
| [#402](https://github.com/storytold/designcraft/pull/402) | @KnottyDyes | `00569f42cc696ca2c5878fd625d33f79998b0a74` |
| [#403](https://github.com/storytold/designcraft/pull/403) | @KnottyDyes | `58e57bfba2b70761844e560890d10f74af5b5a8e` |
| [#369](https://github.com/storytold/designcraft/pull/369) | @noah1400 | `dfdc650318fbd48d6ce75b4e4ec3f1b233ac0f51` |
| [#379](https://github.com/storytold/designcraft/pull/379) | @aiongg | `ac4b83fa3930f56c49fa6f817700b8cf692377f3` |
| [#359](https://github.com/storytold/designcraft/pull/359) | @aiongg | `7ed9f37d4383f5f180033d79a2d28f6744a685f0` |
| [#360](https://github.com/storytold/designcraft/pull/360) | @aiongg | `91a01a6774e560511f289628ef45abfc7b1dd06f` |
| [#381](https://github.com/storytold/designcraft/pull/381) | @aiongg | `70a04944a5c42d62efc403a083728618b694a6de` |
| [#384](https://github.com/storytold/designcraft/pull/384) | @aiongg | `fbda023d7f46fdf3bb576af53f222815edf75cd0` |
| [#433](https://github.com/storytold/designcraft/pull/433) | @aiongg | `814102ed351c3d10ac503e79d5c5726a26ebde39` |
| [#422](https://github.com/storytold/designcraft/pull/422) | @aiongg | `279309ad120352c48ca56ae01787e991da18378b` |
| [#421](https://github.com/storytold/designcraft/pull/421) | @aiongg | `2b96dffda145f8ae46c64ac6784632782be6624d` |
| [#427](https://github.com/storytold/designcraft/pull/427) | @MaridWSH | `62faa8eee2d7c8bbee7bff00c4e10da752b71a41` |
| [#372](https://github.com/storytold/designcraft/pull/372) | @aiongg | `0474a8b5eca1634ea73b31a95465cf1ce57eb260` |
| [#357](https://github.com/storytold/designcraft/pull/357) | @aiongg | `d03dd226c5bb2f2ff862dc6bede50310d008df98` |
| [#418](https://github.com/storytold/designcraft/pull/418) | @aiongg | `5d872fbf1eadd18bc1312b2354c74712a49b446e` |
| [#419](https://github.com/storytold/designcraft/pull/419) | @aiongg | `505e748aacddfdbeeb83f857334535bf88670cf5` |
| [#356](https://github.com/storytold/designcraft/pull/356) | @aiongg | `a80d21161f5002f4760b26125548d81f5a6e4835` |
| [#362](https://github.com/storytold/designcraft/pull/362) | @aiongg | `0f3f4e0634b4254ae8294aae1e9c527a735c1da7` |
| [#382](https://github.com/storytold/designcraft/pull/382) | @aiongg | `cdd32a5066a82156a248ee4712b0e7059fce9b1e` |
| [#397](https://github.com/storytold/designcraft/pull/397) | @con3code | `cc12ea576ff80d59c3bbfb4355be3fb66f4179fe` |
| [#297](https://github.com/storytold/designcraft/pull/297) | @JeremyYao | `b5bca7ef64fc3844b06281bbcda09c396b582a9b` |
| [#380](https://github.com/storytold/designcraft/pull/380) | @aiongg | `158f366af8df9c42d94295cf180787b37bacec55` |
| [#452](https://github.com/storytold/designcraft/pull/452) | @skylartaylor | `9f7da3f6abcce29186af9a8660158e60419d069d` |
| [#455](https://github.com/storytold/designcraft/pull/455) | @echelon | `04600f4cbd2ae1f6cb681196235cee4e9261b057` |
| [#374](https://github.com/storytold/designcraft/pull/374) | @wondarkus | `f5da9d2b58bf171c84023b79d9ee4825b3824536` |
| [#295](https://github.com/storytold/designcraft/pull/295) | @aiongg | `8b81f31b770df570bc04a7a84459dd762e3e3a9b` |
| [#298](https://github.com/storytold/designcraft/pull/298) | @aiongg | `6a674b951b7231c0475bdb5ad57e42b7ddf6994b` |

Shared dependencies remain pinned: craft-ui `5c874d51eeb3de70e735c8ce87a59a7dedd47675`, craft-print `c22bb1b0ce6316f84973cb69675fe7331c5886cc`, safe native wrappers retain the workspace unsafe-code prohibition. Full local adaptation and validation notes: docs/pagenor/UPSTREAM_EDITOR_ADOPTION.md.

Linux System appearance portal prerequisite: [#271](https://github.com/storytold/designcraft/pull/271), @luniiya, pinned head `4620d2747edb7d87b5427b945d845489fce5393b`. Numeric/nested variant decoding and subscribe-before-Read ordering are adapted in `apps/pagenor/src/appearance.rs`; watcher cancellation and Pagenor preferences remain local adaptations.

P11 final local evidence: All seven `cargo xtask ci` gates pass: 1,856 tests passed, 6 ignored, no failures; 20 WASM packages. The 12 packaging contracts, ShellCheck and actionlint pass. The local macOS app is built and inspected separately. Windows/Linux native GUI and printing execution, signed/notarized distribution and GitHub publication remain milestone work.

The final local 0.5.0 app is installed at `/Applications/Pagenor.app`; its executable matches the packaged build byte-for-byte. Strict/deep signature checks, 0.5.0 executable/plist versions and separate supplied app/document icon resources pass. The previous 0.4.0 app is retained in a recoverable local backup. No GitHub publication.

## P11.1 — local editor usability, 2026-10-11

Pagenor 0.5.1 improves the imported canvas/docking/table foundations in response
to owner feedback: visible scrollbar tracks, Arrow cell selection, the Table
panel border/fill controls, functional groups, close/toggle actions and vertical
stacking with scrolling, plus a taller bottom bar. These are Pagenor adaptations
using the same pinned safe craft-ui implementation and existing table formatting
engine, not additional upstream PR adoption. See docs/pagenor/EDITOR_USABILITY.md.
No publication or native Windows/Linux runtime validation is implied.

P11.2 (2026-10-11) is a local 0.5.1 maintenance correction: document-window Close
keeps the workspace alive and returns to Welcome; explicit Quit retains save-all
and native input teardown. The right icon bar is widened to 44 pixels. No new
upstream adoption or dependency change. See docs/pagenor/WELCOME_RECENT_DOCUMENTS.md.

## Local master-page workflow — P11.3 (2026-10-11)

Owner-requested Pagenor work reuses the existing parent spread model, composition
and override architecture. Adds left/right editing, master settings, repeating
header/footer/number frames, inherited guides and default-master persistence. No
new upstream patch is imported in this pass. Shared Rust and the unsafe-code ban
remain. See [Master-page notes](docs/pagenor/MASTER_PAGES.md).


## Right toolbar columns — P11.4 (2026-10-11)

Owner-requested local 0.5.2 work extends Pagenor's grouped panel rail with an
independent one/two-column toggle and saved workspace preference. Reuses the
existing icons and shared docking implementation; no new upstream patch or
dependency. See [Right toolbar notes](docs/pagenor/RIGHT_TOOLBAR_COLUMNS.md).

## Selected October recheck adaptations — P11.11 (2026-10-12, local 0.6.0)

The following MIT OR Apache-2.0 source changes have been adapted locally, retaining applicable
original licences and copyright. These are inspected source pins, not whole-branch merges.
Validation and outstanding work are tracked in
[the implementation notes](docs/pagenor/UPSTREAM_ADOPTION_20261012.md).

| PR | Author | Pinned source head | Local adaptation |
|---|---|---|---|
| [#504](https://github.com/storytold/designcraft/pull/504) | @aiongg | `2077d9f088dc41bde6b201b098a596ded61fafd7` | Installed interface fallbacks for Indic and other scripts, with marks checked, shared face data, background work and refresh generations; retain existing CJK policy. |
| [#498](https://github.com/storytold/designcraft/pull/498) | @aiongg | `fe8a724da44ecd9cc997118340c55390f2e20825` | Malformed note/marker payload extraction repair, checked footnote/endnote/editorial insertion, wholesale text replacement cleanup; retain rich clipboard IDs. |
| [#506](https://github.com/storytold/designcraft/pull/506) | @noah1400 | `257fb08dbdc1140223e8db1f897845bff6913d9c` | Locked per-process recovery namespaces and coordinated takeover of released runs. Preserve legacy flat entries for explicit recovery; refuse shared-folder fallback and removed/replaced locks. |
| [#485](https://github.com/storytold/designcraft/pull/485) | @aiongg | `1a8df25fddb6e555bbbc11578a262585fcc0f1b2` | Use the stronger existing native writer for export, snippet, book, library, ASE, XML, MCP and CLI output. Preserve file metadata; add directory-flush diagnostics and bounded Windows replacement retries. |
| [#509](https://github.com/storytold/designcraft/pull/509) | @mjohnson7cd | `a02fc011bf5af1300a7e59ecb146487138fe38d1` | Paragraph panel optical margin alignment checkbox through type.para with undo. |
| [#510](https://github.com/storytold/designcraft/pull/510) | @japbcoelho | `5a1e9de92ed789abc176ab668fee68378a224ee3` | One RGB/CMYK component scale per colour, preserving Gray and finite/range checks. |
| [#511](https://github.com/storytold/designcraft/pull/511) | @japbcoelho | `72bdc0a9197985b000105b6291daf89d6cc9fd06` | Fractional PDF/SVG natural dimensions through direct Place, place cursor, fitting, tables and data merge; retain EPS validation. |
| [#473](https://github.com/storytold/designcraft/pull/473) | @MarekSpodBiedry | `30cbd67e3de32bf5d810c6569880b54a2bfffdc1` | SameParaStyleSpacing import, composition, IDML export and explicit-null inheritance/serialization. |
| [#474](https://github.com/storytold/designcraft/pull/474) | @MarekSpodBiedry | `5ab84500fed60deb67a3ef451d20fb765ad86a18` | Single-sided pages use the first listed master; preserve geometric left/right selection for RTL binding and shared snapping. |
| [#497](https://github.com/storytold/designcraft/pull/497) | @aiongg | `cde814c0dff8aaa5321b5fe4cccf9fd9f53d9d3d` | Alt shrinking/flipping, centered Alt+Shift aspect resize and Shift side-handle centering. |
| [#488](https://github.com/storytold/designcraft/pull/488) | @MarekSpodBiedry | `233aef8986b1113b16a50841a5dc7b519489e94b` | Fractional-scale app-bar width slack, retaining genuine narrow-window overflow. |
| [#486](https://github.com/storytold/designcraft/pull/486) | @aiongg | `63375bc84d3ce976ca7b1321f09ab142f85d25f0` | Filled Selection and hollow Direct Selection vector arrow icons. |
| [#503](https://github.com/storytold/designcraft/pull/503) | @aiongg | `7b903cf6b16b5baf5e43699b61875961900dcc11` | Shift+W Presentation toggle, remembered return mode and consumed Escape preserving tool/selection. |
| [#491](https://github.com/storytold/designcraft/pull/491) | @noah1400 | `0a9bfa57352e4872562487415ab1e3e4bf688f50` | Alt/Option wheel pointer zoom with modifier latching through smoothed/trackpad motion; retain existing command/pinch and plain wheel routes. |
| [#499](https://github.com/storytold/designcraft/pull/499) | @aiongg | `a73d106ab45158386ea2bb493412ec04b80de9a2` | Interactive command search with localized/English/id matches, keyboard navigation, enabled states, shortcut hints and restored focus; cap query and result count. |

### Additional P11.11 adaptations

| PR | Author | Pinned source head | Local adaptation |
|---|---|---|---|
| [#472](https://github.com/storytold/designcraft/pull/472) | @moppeeer | `3943e4c8b74956f659fab5c0731a209033752fd9` | Transformed text and group bounds for incremental repaint; depth cap falls back to full repaint. |
| [#505](https://github.com/storytold/designcraft/pull/505) | @KnottyDyes | `9b7b5d0e9d976559007441bb1ee8ea61e06c1f95` | Bounded raw ICC profile registration, profile IDs/classes/channel counts; profile-picker and PDF/X integration remain outside these foundations. |
| [#475](https://github.com/storytold/designcraft/pull/475) | @noah1400 | `40e8dbc6fb358a12cdd5099acef10d8552107d87` | Case-insensitive CLI export dispatch with native save-a-copy, PDF options validation and early unsupported-format errors. |
| [#500](https://github.com/storytold/designcraft/pull/500) | @aiongg | `47d17ca6f50883eaf1861a10fabb78b0816d9a12` | Custom text-wrap paths in composition, resize/bake and IDML with bounded finite geometry; retain existing contour modes. |
| [#487](https://github.com/storytold/designcraft/pull/487) | @aiongg | `56c8ed96673efaf553d44ac0f9f0ad6cc72182c3` | Code-drawn tool cursors, including pen add/delete/close/convert; preserve linking cursors and WASM/system fallbacks. |
| [#463](https://github.com/storytold/designcraft/pull/463) | @KnottyDyes | `97b753619a51f31e5786434bed5d6499e055a62b` | Document paragraph hyphenation defaults and object fitting parameters. |
| [#469](https://github.com/storytold/designcraft/pull/469) | @moppeeer | `90407a892aa6feb2223a3c4968f400b4daa63c6e` | Page presets, orientation, linked margins, bleed/slug and Adjust Layout in Document Setup; preserve untouched margins. |
| [#467](https://github.com/storytold/designcraft/pull/467) | @sanyamsingh001 | `004668eba87ab0686e95dde93e1147e52995deb9` | Explicitly edited dialog fields, captured text-frame targets, mixed-selection preservation, partial inset updates, table style creation and Shift+Tab. |
| [#468](https://github.com/storytold/designcraft/pull/468) | @soro-82 | `2b55f2ed0d9e76c8f0327194e850fbc21fe10a29` | Remaining Create Guides and Margins/Columns UI with document ruler units and page/master-side targeting; retain stronger existing explicit master inheritance. |
| [#477](https://github.com/storytold/designcraft/pull/477) | @luniiya | `fe21f3c16cd38b67f84f34b30ac9a85b529e353e` | Favorite theme stars and header appearance shortcuts, adapted to Pagenor’s existing System/light/dark brightness settings. |
| [#466](https://github.com/storytold/designcraft/pull/466) | @moppeeer | `26e75c8608f3fe6fa33c6ae2c655edc747af9cb9` | Font picker filters, sample sizes, recent fonts and expandable styles. Use small table metadata for filters; visible rows alone load preview faces. Interaction verification still in progress. |
| [#462](https://github.com/storytold/designcraft/pull/462) | @sanyamsingh001 | `1e526c66bdaf54b2e45ce64a69326e81c026dad4` | Bounded styled Markdown import and style mapping, retaining unsupported constructs as literal text with warnings. |
| [#459](https://github.com/storytold/designcraft/pull/459) | @sanyamsingh001 | `caa6421a3e9079a557daf4816cdc15e50b4d3932` | Respect primary-chain capacity removal during cleanup and avoid deleting groups containing empty tail frames; retain existing reflow decisions. |
| [#482](https://github.com/storytold/designcraft/pull/482) | @xristosmoug | `af9bddf34d0c2d978524c5b759e530e2c230c2ef` | Strip build-time extended attributes before signing, preserve signed DMG contents and verify the finished image plus installed copy. Local package-helper verification passes. |
| [#478](https://github.com/storytold/designcraft/pull/478) | @aiongg | `3d7638295a04ffda7c23bff445111b578df78a02` | Dispatch canvas pointer, key, clipboard and IME input in arrival order, including click/drag promotion and final release coordinates. Retain Pagenor multi-click selection, inline dead-key input, Alt-hand gestures, selected-text Alt-copy and platform shortcut distinctions. |
| [#460](https://github.com/storytold/designcraft/pull/460) | @sanyamsingh001 | `ab80e7f5b03b26787338727e6703ef362c8a2caf` | Resize/snapping preview agreement for fixed/scaled strokes, reflections and reachable dimension matches; retain centered resize and baseline/guide competition. Resize regression suites pass. |
| [#362](https://github.com/storytold/designcraft/pull/362) update | @aiongg | `0437ab27f5d3d6eb443d671d8194f93b7a741b9c` | Interpret PDF content bounds without rasterizing a 2048px preview; arbitrary clip/mask bounds remain conservative. |
| [#421](https://github.com/storytold/designcraft/pull/421) update | @aiongg | `8f30ba1c55342caff2bdd4af76c23b3614eeb602` | Avoid nested whole-line RTL ActualText; keep per-run cluster text and decoration. PDF regressions and Poppler codepoint-retention checks pass; exact viewer spacing/mark order remains a follow-up. |
| [#427](https://github.com/storytold/designcraft/pull/427) update | @MaridWSH (earlier @skylartaylor) | `d0120bf6a642beb92e31e026fc8a9bc64778bc13` | Preserve dash spacing in optical kerning, retaining ordinary Latin kerning. |

## Next adaptation batch — P11.13 (2026-10-12)

The owner authorised the selected queue through upstream #565. Per-change authors,
pinned heads, scope and validation are in [the adaptation log](docs/pagenor/UPSTREAM_ADOPTION_070.md).
P11.13.1 adapts the final nested-panic undo correction from #411 by @noah1400 at
`60f463f03cbe35396e49f3601c42fdf46d662fc2`, preserving Pagenor's earlier restore
before recovery and its command/document safeguards. Original MIT OR Apache-2.0
licences and copyright notices remain applicable. Pending rows are provenance
for reviewed candidates, not claims of completed implementation.

P11.13 adapts the related UI group #525, #527, #532, #533, #541 and #552:
tint/Frame/Text controls, View grouping and rendered document grid, selected-paragraph
Justification, Properties transforms, and the Tools Color Picker. Pinned heads/authors,
Pagenor-specific adaptations and validation are in the same 0.7.0 adaptation log.

P11.13 additionally adapts #519, #528, #550 and #561 (curved corners, one-time
image fitting, content transforms and saved clipping paths). Pagenor retains its
placement validation/PDF crop/wrap metadata, adds finite-transform guards, corrects
the native content outline found during QA, and records clipping capability as native
format 4. Pinned authors/heads and measured checks are in UPSTREAM_ADOPTION_070.md.

P11.13 adapts #551, #520, #521, #548 and #560 for table text colors, validated
swatches, command result IDs, scoped/lazy SVG PostScript lookup and IDML family/style
preservation. Pagenor's caret formatting, font activation epochs, document precedence,
variable SVG CSS and small-table catalogue scan remain. Sources and checks are in
the pinned 0.7.0 adaptation log; no private font or new font asset is committed.

P11.13 adapts #529, #523, #559, #562 and #563 (IDML spread rotations, absolute-page
parent text, section markers, inherited anchored settings and anchored wrap). Existing
rich contour/side/nested-graphic geometry and anchored text/group handling remain;
cache, export and repaint paths share the new behavior. Pinned authors/heads and
all-seven-gate validation are in the 0.7.0 adaptation log.

P11.13 adapts #522, #538 and #539 (CR-normalized text commands, uppercase
hyphenation and continuous underline/strike geometry). Pagenor's decoration metrics
and writing directions remain; a neighbor marker/cache regression extends #563.
Pinned provenance and all-seven-gate validation are in UPSTREAM_ADOPTION_070.md.

P11.13 adapts the pinned incremental deltas of #459, #478, #468 and #473: consumed
GREP-condition reflow, empty rich native paste, split chronological dispatch/tear
release, explicit page/spread targets and IDML Nothing spacing. Existing Pagenor
IME/click counts, drop caps, scoped dispatch, validation and separate master sides
remain. Sources, tests and native inspection are recorded in the 0.7.0 log.

P11.13 completes the #542 EOF incremental update by @sanyamsingh001 at
c08b3ddc685ece9534850884567fa3dbac6784a4, retaining Pagenor's ordinary/cell/note
pending-caret formatting, inherited LF metrics and existing Undo/Redo selection.
Native format 5 and org.pagenor.eofTyping.v1 IDML labels preserve the root-stage
capability. Pagenor-specific consumer, font-replacement and stale-pending guards
are documented and tested; no deferred Warichu feature is introduced.

The #452 update by @skylartaylor at 957890223a0c84070278557bac529d6da848ebe6
updates craft-print to reviewed pinned revision d991bf6792f8ade99c51358bf3c1d902c8cd96b5.
Pagenor retains PDF box/export handling and offers Fit oversized sheets or Original
size; duplex defaults stay with the printer. No physical QA job was submitted.

The #553 user-guide proposal by @itrycodinganditsbad at
fb90a508b1ccb64ba8cea2e575e015659417aa85 is adapted to Pagenor's actual UI,
formats, platforms, owner rights, repository and existing importer limitations.
Development instructions are not replaced. All 32 selected updates are complete
locally in 0.7.0; tests and native inspection are recorded in UPSTREAM_ADOPTION_070.md.

The completed P11.13 batch is published as the 0.7.0 desktop development preview,
with matching Mac/Windows/Linux packages and native quality/install/checksum
evidence in docs/pagenor/DESKTOP_RELEASE_070.md. Tagged source remains
76f8840071003e51418878f245e18b2230632b98; distribution-record edits change no binary.


## Local PageMaker byte correction — P11.14 (2026-10-13)

No upstream application PR is copied for this fix. The external libpagemaker 0.0.4
MPL-2.0 source was inspected after licence verification to identify a signed-char
control filter. An unmodified build with unsigned char supplies the explicit byte
profile. A separate MPL helper patch emits existing source text-block IDs for
column recovery; its corresponding source and notice accompany the local helper.
Pagenor's bounded decoder/run mapping, threading and image import are independent Rust, with no foreign
implementation copied or linked. The source URI/hash, licence, executed tests and
private Type 1 font recovery and remaining platform/typography checks are in docs/pagenor/PAGEMAKER_LEGACY_BYTES.md.
Owner fonts/documents and extracted reference subsets are excluded from Git.


## Complete PageMaker source assessment — P11.15 (2026-10-13)

Local Pagenor 0.7.1 independently extends its bounded Rust import. The external
MPL-2.0 libpagemaker 0.0.4 V2 patch traverses all referenced PAGE containers,
reports single-sided source page count, keeps source text as marked ASCII hex
through the UTF-8 drawing interface and accepts absent bitmap continuation.
The original archive URI/hash and verified licence remain as in P11.14; the
corresponding V2 archive/patch/COPYING/build instructions accompany the local
helper. No foreign implementation is linked/copied into Rust, no GPL source is
used and unsafe_code remains forbidden. Proprietary fonts/documents stay out of
Git and release assets. Counts/terminal-byte/native/gate evidence and current
limits are in docs/pagenor/PAGEMAKER_COMPLETE_IMPORT_071.md. The earlier five-page
copy is explicitly superseded as a partial import; the owner confirms 28 pages.


## Local upstream adaptation — P11.16 (2026-10-13)

Reviewed open and closed upstream PR metadata through #748 and inspected 33
candidate diffs. Adapted 19 compatible corrections into local Pagenor 0.7.2:
#567, #576, #634, #637, #638, #639, #641, #666, #667, #670, #672, #673,
#677, #678, #690, #695, #702, #703 and #704.
Source heads/authors, the full new-proposal inventory and integration decisions
are in [the adoption log](docs/pagenor/UPSTREAM_ADOPTION_072.md).

Retain MIT OR Apache-2.0 upstream provenance. Keep Pagenor branding, .pgnr
association/document icon, fallible native serialization, blank-EOF formatting,
scoped/lazy fonts, whole Indic-cluster fallback, inline IME, color-mode Links
metadata, panel closing/grouping and cross-platform release workflows.
No proprietary owner file or font is committed. The older Anupama encoding tables
are not applied to the pending Anu6/Anu7 Unicode conversion.

All seven workspace gates pass: 2,647 tests, zero failures, 7 existing skips;
twenty WASM packages. Isolated native UI and final shared-menu offscreen visual
inspection pass. The local Mac bundle includes a matching CLI; signature and
version evidence accompanies the artifact. Native Windows/Linux execution remains
unverified in this pass. No remote publication is requested.


## Local upstream adaptation — P11.17 (2026-10-15)

Reviewed 300 latest-created and 100 latest-updated open/closed PR records through
#1054, including 202 new proposals after #748 and 30 older updated proposals.
Inspected 41 candidate diffs and adapted 26 compatible corrections into local
Pagenor 0.7.3: #837, #863, #914, #928, #933, #951, #952, #954, #963,
#965, #966, #967, #968, #971 (IDML portion), #982, #985, #1001, #1015,
#1028, #1029, #1038, #1040, #1042, #1043, #1045 and #1054.
All 26 selected source heads were rechecked unchanged. Authors/heads and review
of covered, deferred and excluded proposals are in
[the adoption log](docs/pagenor/UPSTREAM_ADOPTION_073.md). Upstream #1030 is
rejected: its EPS TIFF offset change conflicts with the primary EPSF 3.0 table;
Pagenor retains the correct 30-byte DOS header. Later #1056 is queued for review.

Retain MIT OR Apache-2.0 source provenance, Pagenor owner assets, .pgnr/legacy
loading, document icons, bounded fallible serialization, EOF formatting,
scoped/lazy fonts, inline Indic/IME input, masters and cross-platform structure.
The script change deliberately rolls failed document edits back; external writes
from earlier script steps are not undone. The IDML ZIP reader preflights its
directory and lazily bounds actual expansion; existing native/Word guards remain.
No private document/font is committed. Anu6/Anu7 Unicode conversion remains
separate and pending matching verified maps.

All seven gates pass: 2,684 tests, zero failures, seven existing skips; twenty
WASM packages. Offscreen UI inspection and Linux packaging YAML validation pass.
A separate optimized local Mac GUI/CLI bundle preserves current app sessions;
commit/hash/signature/export evidence accompanies the artifact. Native Windows/
Linux execution for this patch and publication remain pending. No remote write.


## Local older-PR adaptation — P11.18 (2026-10-15)

Reviewed all thirty older updated proposals before continuing the newer queue.
Compatible changes from #253, #255, #303, #319, #325, #362, #466, #542, #550,
#580, #591, #618, #643 (via #748), #689, #699 and #748 supply local 0.8.0.
All adapted heads were rechecked unchanged; updated #400 still requires unsafe
Rust and is not adopted. Full authors, source heads, equivalent/deferred outcomes
and deliberate compatibility choices are in
[the older-PR adoption log](docs/pagenor/UPSTREAM_OLDER_080.md).

Retain MIT OR Apache-2.0 provenance and owner branding rights. No private fonts,
documents or conversion maps are included. Keep scoped/lazy fonts, inline Indic
input, explicit masters, .pgnr/legacy loading and separate icons. EOF changes are
a narrow adaptation of source tests/behavior to Pagenor format 5, preserving its
marker policy. Text-frame and Direct Selection multiple-click entry is retained.
CJK is excluded by owner preference; Russian expansion remains optional/deferred.

All seven workspace gates pass: 2,768 tests, zero failures, 7 existing ignores;
twenty WASM packages. Offscreen inspection covers the Effects dialog/panel,
editable SVG paste and New Document presets. A separate optimized local macOS
arm64 app includes the matching CLI. Strict/deep ad-hoc signature verification,
version/icon checks and a four-page synthetic CLI PDF export pass. Native
Windows/Linux execution and publication remain pending. The current owner app
session is left open.


## Local new-PR adaptation — P11.19 (2026-10-16)

Reviewed 300 latest-created and 100 latest-updated open/closed records through
#1081: 25 new proposals and two older updated records. Adapted 22 new proposals
(#1056–#1068, #1072–#1076, #1078–#1081) plus incremental #325. #1071 is already
covered. #1070 and #1077 require absent TOC/hyphenation prerequisites; #400 still
requires unsafe Rust and is excluded. All 27 inspected heads were rechecked
unchanged. #1080's additional layout/numeric-entry revision was inspected and
adapted before the recheck. Author/SHA pins and deliberate differences are in
[the adoption log](docs/pagenor/UPSTREAM_ADOPTION_090.md).

Retain MIT OR Apache-2.0 source provenance, Appaji Ambarisha's reserved branding
rights, Rust layers and unsafe_code=forbid. No private documents, fonts or encoding
maps are committed. Keep lazy/scoped fonts, inline Indic IME, explicit left/right
masters and .pgnr/legacy loading with separate icons. Raw formatting-query counters,
genuine paragraph defaults and final-LF/EOF marker policies remain intact.
Native format 6 retains document shape-color defaults; prior formats load and older
readers reject the new capability. Color Theme uses local bounded raster decoding;
no network service. Linux decorations add only locked target-specific dependencies;
MIT/OFL notices accompany the change. No Greek data or replacement composer.

All seven workspace gates pass: 2,815 tests, zero failures, 7 existing ignores;
twenty WASM packages. Six synthetic offscreen views are inspected. A separate
optimized local Mac arm64 GUI/CLI bundle has artifact-side signature/version/icon,
four-page PDF and native-format/older-reader-guard evidence. Native Windows/Linux
execution and publication remain pending. The owner app session stays open.

## 21 October 2026 — P11.20 / local 0.10.0

Screened 476 updated open/closed PR records through #1463 after the local 0.9.0
checkpoint. Inspected 68 candidate patch/file scopes: 49 compatible adaptations,
two covered, one not applicable, sixteen queued. All 68 heads rechecked unchanged.
The [adoption log](docs/pagenor/UPSTREAM_ADOPTION_0100.md) pins authors/SHAs and
explains deliberate differences, including persistent OpenGL failure history,
paragraph-default/EOF preservation, bounded CDATA and supported text outlines.
No private fonts, documents, maps, new translations or unsafe Rust were added.
Native format stays 6; external lock entries are unchanged.

All seven gates pass: 2,875 tests, zero failures, 7 existing ignores; twenty
WASM packages. Seven offscreen views were inspected. Separate optimized local
Mac GUI/CLI build/report follows the source commit; artifact-side evidence records
reader compatibility and signatures.
Native Windows/Linux execution and publication remain pending; the owner’s open
app session is preserved.

## 22 October 2026 — P11.21 / local 0.11.0

The open/closed updated-PR scan screens 186 records through #1573; 38 candidate
and revised scopes receive compatibility review. Twenty supply adaptations,
eight are covered, one has no matching control, nine remain queued. Every reviewed
head is rechecked unchanged. The local source preserves native format 6 and
existing external pins, scoped fonts, inline Indic input, book masters and EOF
policies. Vectnor is untouched. All seven workspace gates pass: 2,894 tests, zero failures, seven existing skips; twenty WASM packages. Six synthetic offscreen views are inspected.
A separate local Mac GUI/CLI bundle follows the source commit; native Windows/Linux
execution and publication remain pending.
[Per-PR authors, immutable heads, decisions and safeguards](docs/pagenor/UPSTREAM_ADOPTION_0110.md).

## 25 October 2026 — P11.22 / local 0.12.0

Continue the reviewed queue with five compatible proposals: #1083, #1136,
#1505, #1508 and #1521. Their immutable heads are rechecked unchanged. Retain
Pagenor’s grouped Layers, explicit left/right masters, enlarged status bar,
chosen default master, transactional style preview and document-owned views.
Native format stays 6; external lock entries are unchanged. All seven workspace gates pass: 2,907 tests, zero failures, 7 existing skips; twenty WASM packages. 8 synthetic offscreen views are inspected.
The owner's open app session and Vectnor remain untouched. No upload/publication.
[Per-PR authors, source pins, adaptations and remaining queue](docs/pagenor/UPSTREAM_ADOPTION_0120.md).

## 31 October 2026 — P11.23 / local 0.13.0

The local milestone adapts 38 reviewed upstream proposal scopes through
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

All 38 original source authors and immutable heads are recorded in the linked
ledger. MIT OR Apache-2.0 notices are retained. Pagenor-specific code adapts native
dialog continuations, book snapshots, ownership/budgets and current model fields;
whole upstream branches, translation packs and CJK-only features are excluded.

## 11 November 2026 — P11.24 / local 0.13.1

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

The linked ledger records each source author and immutable inspected head under
the retained MIT OR Apache-2.0 notices. This pass adapts local contexts rather than
merging upstream branches or introducing the newer document model wholesale.

## Queued editor and publishing adaptations — P11.25 (2026-11-11)

Local Pagenor **0.14.0** adapts these MIT OR Apache-2.0 source scopes. The original licences and copyright notices remain applicable. This is a selected adaptation to Pagenor’s existing architecture, not a branch merge.

| Proposal | Source author | Inspected head |
| --- | --- | --- |
| [#2395](https://github.com/storytold/designcraft/pull/2395) | @simonhull | `99d9926c4e2dcfbd77dabc54216d754713388fa2` |
| [#2567](https://github.com/storytold/designcraft/pull/2567) | @r31lin | `89b20ba97870ab57f270ec57cf8ec66f326ebe4d` |
| [#2553](https://github.com/storytold/designcraft/pull/2553) | @el-j | `95ba558d0df76405e0c73756e34e20f0c6ac6584` |
| [#2554](https://github.com/storytold/designcraft/pull/2554) | @el-j | `5fe5ff89f6b77c64a5a3893eb82c022ba36d2620` |
| [#2555](https://github.com/storytold/designcraft/pull/2555) | @el-j | `a99523bef93257a77f40cc1996ea06e03d4faaf2` |
| [#2418](https://github.com/storytold/designcraft/pull/2418) | @magelix | `2da1bce1cefd5ab7af20dd8d48cdf66ecb53183a` |
| [#2382](https://github.com/storytold/designcraft/pull/2382) | @tlindner | `894209e5a58dc0991dc686f07d55a21c7090b2aa` |
| [#1150](https://github.com/storytold/designcraft/pull/1150) | @y-az | `0f68281bc1e9631a204a6e8d6c51cd5d56421aec` |
| [#2333](https://github.com/storytold/designcraft/pull/2333) | @y-az | `45d225c962caa8208be2e87c900bebf6ae862c2b` |
| [#2412](https://github.com/storytold/designcraft/pull/2412) | @ZIDAN44 | `cd315908aae3aa7b13f89225cda1af0d69f842a7` |
| [#2544](https://github.com/storytold/designcraft/pull/2544) | @hokie123 | `bd51962160aa63c8ccad2fb4d1c35f5637058d1c` |

The cumulative group branches and shaping prerequisite are reconciled in order. Native format advances to 8 for fitting/paragraph settings. Pagenor retains its scoped/live fonts, Indic input, `.pgnr`, independent master pages, owner icons, async dialogs and link worker, and color/ICC reporting. Absent CJK-only adornment/warichu paths are not introduced; existing PDF overprint limitations remain explicit. [Compatibility choices, per-step checks and final verification](docs/queued-adoption-20261111.md).

## QR merge target correction — P11.26 (2026-11-11)

Local **0.14.1** adapts [#2581](https://github.com/storytold/designcraft/pull/2581),
by @autocraft-bot[bot], inspected head
`6414b19e5ffcf2211ebd92c58c3be8a2bd336ce1`, under the retained MIT OR Apache-2.0
licences and original copyright. Reject standalone generated QR paths as QR merge
placeholder targets; extend the same guard to Pagenor's QR-generator field binding.
Valid frame contents and hyperlink bindings remain supported. This selected
adaptation does not introduce upstream product identifiers, dependencies or assets.
[Review, safeguards and checks](docs/qr-merge-adoption-20261111.md).

## 2026-11-20 — P11.28 maintenance (0.14.2 Windows update candidate verified)

Owner reports Windows 0.14.1 has no installer completion screen and cannot open
PageMaker because its optional helper is absent. The existing WiX package had no
UI dialog set and never staged a converter. Add WiX UI 5.0.2 InstallDir/ExitDialog,
package and discover a static byte-v2 helper for each Windows architecture, preserve
the original document-icon associations and keep existing releases immutable.
The helper recipe uses SHA-256-pinned public MPL libpagemaker/librevenge sources;
librevenge's MPL alternative is selected. The existing locally verified V2 patch
is now supplied under MPL with corresponding source/notices in each package.
No Apscribe/Scribus/Adobe implementation or private fonts/publications are copied.

Owner also reports slow typing/scroll/zoom. Live preflight previously ran full
document inspection synchronously on each document snapshot, and the open panel
repeated it every paint. Replace those paths with one bounded background worker
per native app and an owned exact-snapshot cache, separate from the UI composition
cache; preserve synchronous explicit checks and WASM. Completion updates are
document/font-generation checked. This addresses a concrete blocking path, not
a claim that all performance causes are solved. Validation results and limits are in
docs/releases/0.14.2.md. Current Mac session and installed app stay untouched.

The owner clarifies Windows 10 cursor response is slow although their other
layout application runs normally. Inspection also found every guarded panel query
cloning each open document's entire undo/redo vectors. Change only history storage
to Arc-backed copy-on-write vectors: read-only snapshots share allocations, writes
retain rollback isolation. No guard is removed. A 1,000-entry regression verifies
query sharing and exact restoration after a synthetic nested history mutation/panic;
existing script, undo/redo and rollback tests still apply.

Owner additionally requests an updater for existing 0.14.1 installations and a
desktop app shortcut. Keep the standard MSI as the update installer using the
existing UpgradeCode/MajorUpgrade mechanism; add an advertised desktop shortcut
owned by the application component. A native regression installs the pinned,
immutable 0.14.1 MSI, creates synthetic saved settings/document, applies 0.14.2,
checks preservation, one installed product, shortcut, old-document reopening and
PageMaker availability, then uninstalls. All three native Windows verification
jobs pass in run 44693527474, using packages built from 848f169 in run 44689540242.
The owner explicitly authorizes the public upload and Windows tests on 20 November.
The final verification scripts are at 77ebd33; subsequent completion notes do not
rebuild or replace those tested binaries. Windows 10 interactive responsiveness
and code signing remain separate; no formal 0.14.2 release is published.

## 2026-11-20 — P11.29 selected upstream adaptations (local 0.15.0)

Review 440 distinct updated open/closed proposals through #3048, inspecting 84
candidate file/patch inventories. Adapt thirty compatible scopes for editing,
footnote search, table rules, IDML style references, safer font/image handling,
GPU limits, command-line validation, dialog controls, Indic pattern breaking and
native menu image paste. Source authors, immutable heads, exact adapted scopes
and the remaining reviewed queue are in
[the adoption ledger](docs/upstream-adoption-20261120.md). Original MIT OR Apache-2.0
notices remain applicable; Indic pattern sets select their MIT alternative.

Pagenor retains its architecture, branding, scoped/live fonts, inline Indic IME,
.pgnr files, native capability 8, independent master pages and guarded dialogs.
The image-paste adaptation inserts an inline object at an ordinary text caret;
bitmap-only keyboard paste and table/footnote image insertion remain explicit
limitations. No whole upstream branch or frontend upgrade is merged.
Local source advances to 0.15.0; the previously verified 0.14.2 Windows binaries,
published 0.14.1 release and current Mac application/session are unchanged.

Completion: all seven local gates pass (3,212 tests, 7 existing ignores,
20 WASM packages), as do 19 packaging checks and both eight-library platform
compile checks. Four offscreen views are inspected; native Windows/Linux runtime
validation remains pending. No current application session is closed.

## P11.30 — 0.15.0 Mac and Windows converter packaging

The owner requests GitHub installers and confirms the PageMaker converter must
ship in both Windows and Mac versions. Retain the 0.14.2 Windows MSI/portable
helper, upgrade identity, Finish screen, desktop shortcut, shared undo history
and background preflight. Extend only release packaging: build the existing
MPL byte-v2 helper for both Mac architectures and include it beside both Mac
executables, with corresponding source/notices. No converter parser, private
publication or font is added. Mac builds use standard hosted runners and verify
the finished DMG and CLI package before publication.


## PDF export progress — P11.31 (2026-11-21)

Selected background-export behavior is adapted from MIT OR Apache-2.0 upstream
[#1106](https://github.com/storytold/designcraft/pull/1106), @ForestParks,
`608e10665afaceba656769caf136199aa62ddb6f`, and
[#2990](https://github.com/storytold/designcraft/pull/2990), @Pazaak,
`1baa5ac4c1a0a484a2263e622980d963f653273f`. Original licences/notices remain.
Pagenor retains its shared PDF backend, guarded exports, document font scopes,
nonblocking file choosers, native atomic writer, `.pgnr` and owner branding.
The adapted progress/completion window covers every native interactive export,
including one page; broader upstream job panels and mutation-lock registries are
not adopted. [Review, source pins, scope and checks](docs/pdf-export-progress-20261121.md).


## UI-first local adoption — P11.35 (2026-12-09)

Selected behaviours from MIT OR Apache-2.0 upstream
[#3807](https://github.com/storytold/designcraft/pull/3807), @AlPaka1234,
`8a48a3dcd7e65953f56628ee013ed90eb49b0a77`, and
[#3765](https://github.com/storytold/designcraft/pull/3765), @AlPaka1234,
`68a3b7fff4f84b4d231626c2d8c50d8f3d69963c`, are adapted for Pagenor's pinned
Rust/egui shell. Original licences/notices remain. This adds editable status zoom
and original procedural vertical-justification icons, preserving the existing
command backend, frame geometry, undo, master pages, document/pane isolation and
branding. No upstream Craft UI framework migration or assets are adopted.
[Scope, queue and validation](docs/upstream-adoption-20261209.md).


## Page-management adoption — P11.36 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream
[#3814](https://github.com/storytold/designcraft/pull/3814), @AlPaka1234,
`3497cbabbf14274ee749067f1af3f680281e2d9c`,
[#3767](https://github.com/storytold/designcraft/pull/3767), @AlPaka1234,
`9da61029973758a294944be783c43fbf13263e51`, and
[#3768](https://github.com/storytold/designcraft/pull/3768), @AlPaka1234,
`b3d28f7a2245ac2319d0bd4935bb109e0287f968`. Original licences/notices remain.
Pagenor keeps its pinned egui shell, command/undo architecture, document codec,
left/right masters, owner branding and original PageMaker source-text meanings.
This adapts guarded master-range and move dialogs, stable page selection, bulk
page operations, vertical insertion feedback and shared-thread spread copying.
No Craft UI framework migration, source publication, fonts or other assets are
included. [Adaptation details, limits and checks](docs/upstream-adoption-20261209.md).


## Table-edge selection adoption — P11.37 (2026-12-09)

Selected MIT OR Apache-2.0 geometry/selection behaviours are adapted from
upstream [#3818](https://github.com/storytold/designcraft/pull/3818), @AlPaka1234,
`c9276866cbf88d28498a71db3acd263e1f317c4e`. Original licences/notices remain.
Pagenor retains its Type tool, Indic inline composition, pinned egui shell,
existing table-selection commands and original source-text meanings.
Selection uses immediate non-undoable commands, without a document preview
transaction. Escape ends the gesture and retains the current selection.
This avoids importing upstream's newer IME and interaction architecture.
Displayed column scaling, nested groups and nonuniform transforms are handled
locally; eight directional cursor glyphs are original procedural artwork.
No fonts, source publications or assets are imported.
[Adaptation and validation](docs/upstream-adoption-20261209.md).


## Canvas text-view adoption — P11.38 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream
[#3254](https://github.com/storytold/designcraft/pull/3254), @alejo-c, `055b8c0aa4f16ddcc1fe64c1073ce659951de63e`, and
[#3356](https://github.com/storytold/designcraft/pull/3356), @seanth, `d8869ef734373cddd2730820180901d7c579b807`.
Original licences/notices remain. Pagenor keeps its pinned egui shell and
existing selection colour, font/render pipeline, source text and owner branding.
The highlight cache includes the complete view transform and is pane-local.
Frame inset/gutter guides use composed geometry, cull before composing offscreen
frames and extend to inherited master frames with dotted guides.
No fonts, assets, Craft UI migration or document-format change is included.
[Scope and validation](docs/upstream-adoption-20261209.md).


## Caret viewport following — P11.39 (2026-12-09)

Selected MIT OR Apache-2.0 behaviour is adapted from upstream
[#3451](https://github.com/storytold/designcraft/pull/3451), @seanth,
`b7288268891ed53e2d6c3f917b1d070c5172919e`. Original licences/notices remain.
Pagenor reuses its existing body/cell/note/native-IME caret geometry, including
its private inline-composition document. Repeated table cells retain the clicked
frame consistently for painting, native input and following. It does not port upstream's newer tool
IME architecture. Only the focused canvas pane follows a changed caret, with
minimal scrolling and unchanged zoom; manual views and document activation are
retained. No fonts, assets, source text or document codec changes are included.
[Scope and validation](docs/upstream-adoption-20261209.md).


## Style controls and font-popup anchoring — P11.40 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream
[#3337](https://github.com/storytold/designcraft/pull/3337), @AlPaka1234,
`d0bf3f78ec491ac58160aa9566d158463048f4eb`, and
[#3355](https://github.com/storytold/designcraft/pull/3355), @skylartaylor,
`9740ccc7054bb44cd0b5ae6cdc2aa7135d511245`. Original licences/notices remain.
Pagenor uses its existing egui widgets and command-based style confirmation,
retaining same-frame focus-loss commits and independent family/style values.
Leading presets distinguish inherited, Auto and point values. Font-menu width
is supplied before placement, with above/below anchor alternatives. No Craft UI
migration, fonts, assets or document-codec change is included.
[Scope and validation](docs/upstream-adoption-20261209.md).


## Unicode caret and Delete — P11.41 (2026-12-09)

Selected MIT OR Apache-2.0 behaviour and regressions are adapted from upstream
[#3326](https://github.com/storytold/designcraft/pull/3326), @mastel2,
`6c368db706e68c2944ed23839029e25dac2d142d`. Original licences/notices remain.
Pagenor retains its current text commands, Indic inline input and code-point
Backspace. Whole-text grapheme boundaries drive logical caret movement and
forward Delete; word movement and double-click selection include attached marks.
The adaptation also normalizes invalid byte offsets and checks previous-cluster
boundaries against the whole text. Source bytes, font meanings and document
codec are unchanged. No fonts or other assets are imported.
[Scope and validation](docs/upstream-adoption-20261209.md).


## Save conflict protection and errors — P11.42 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream
[#3481](https://github.com/storytold/designcraft/pull/3481), @Terra854,
`08dca0a2a5c90229faa716bbe944ba812d7ad478`, and
[#3425](https://github.com/storytold/designcraft/pull/3425), @Terra854,
`08ab05a03529b5620142ba0f4ff7a40549fb2ca7`. Original licences/notices remain.
The applicable original-document identity scenario from
[#3274](https://github.com/storytold/designcraft/pull/3274), @dotCooCoo,
`2e7d1af5e61486b15403b22a1ce298d638a01ad6`, is covered by Pagenor's existing
generic UID-bound file dialogs and two new real-export regressions, rather than
upstream's absent IDML compatibility-warning flow.

Pagenor extends its own atomic writer with post-staging content verification,
retaining metadata handling, native `.pgnr` saves and untitled foreign imports.
Transient shared baselines retain own writes across guard rollback and recovery;
separate Save As destinations retain their prior replacement policy. Native IDML
UI writes use this engine path. Existing egui alerts present save failures.
This is optimistic detection, not a cross-process file lock. The already-locked
sha2 and same-file packages are direct native dependencies; no fonts, assets,
source-text conversion, Craft UI migration or document-codec changes are included.
[Scope and validation](docs/upstream-adoption-20261209.md).


## Layer, IDML, automatic-style and merge correctness — P11.43 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3184](https://github.com/storytold/designcraft/pull/3184), @skylartaylor, `8f7b0520e5f795a821b8e9d8e1fa73f05102110d`;
- [#3892](https://github.com/storytold/designcraft/pull/3892), @googlarz, `a682ae6f204dfa9b5e6c348cea7a0d943feabf6d`;
- [#3394](https://github.com/storytold/designcraft/pull/3394), @RIESTERSupport, `250c664164fc7542b0d35e748336f5039a00b1e9`;
- [#3810](https://github.com/storytold/designcraft/pull/3810), @AlPaka1234, `86512914c6a79f7f4b6905324288c189a0fba144`;
- [#3065](https://github.com/storytold/designcraft/pull/3065), @makesomethingshit, `c7252441bfd4bd4f2d9d69636f40a11ff69408bb`;
- [#3164](https://github.com/storytold/designcraft/pull/3164), @ViktorBystrov72, `60bd4f898cea34ebfb8c2110b5fdf4888c0e8978`.

Original licences/notices remain. Pagenor retains its older Rust model and command
architecture, including inactive states, document-font ownership and raw PageMaker
text. The adaptation extends layer discovery into nested stories, bounds existing
IDML conversion rather than migrating its importer, sweeps overlapping style
boundaries, and strips generated merge source data without changing the template.
Only inserted merge text receives forced line breaks. No fonts/assets, Craft UI,
PDF reconstruction or native session changes are included.
[Scope and validation](docs/upstream-adoption-20261209.md).


## Font resolution and open diagnostics — P11.44 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3353](https://github.com/storytold/designcraft/pull/3353), @LeonGuoHOC, `b2e1becc2eebf855ed04d1c5997600f06e754ce0`;
- [#3389](https://github.com/storytold/designcraft/pull/3389), @RIESTERSupport, `e874437fe55ceff7fa10118dc5ae75f8f89fb44d`;
- [#2672](https://github.com/storytold/designcraft/pull/2672), @Hamza0101, `85098772b110362ae4623fa6a23b092e15795f41`;
- [#3459](https://github.com/storytold/designcraft/pull/3459), @Terra854, `88031afff48461576aa4d4fd1dc75e1f3e49a05a`;
- [#3020](https://github.com/storytold/designcraft/pull/3020), @RIESTERSupport, `9d5da7c1d688d1efb14b055166ec80ee04427768`;

Original licences/notices remain. Pagenor keeps its older Rust font database,
metadata-only catalogue, native activation epochs and document font scopes. The
adaptation supports optical-size labels/qualifiers, classifies legacy aliases,
orders sources before catalogue deduplication, upgrades loaded app copies, and
invalidates headless composition when discovery changes. Loaded style controls
and face fallback avoid initial-scan waits. Existing UI texture invalidation is
retained; upstream's newer WWS pairs, style-attempt and CMYK viewport cache model
are not imported. Successful opens report missing fonts after packaged-font
loading, and CLI stderr and the existing Find Font dialog expose their warnings.
No fonts/assets, source text conversion, Craft UI migration or installed-app
changes are included. [Scope and validation](docs/upstream-adoption-20261209.md).


## Export UI feedback and discovery readiness — P11.45 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3844](https://github.com/storytold/designcraft/pull/3844), @dawe-rgb, `f2ffe5a725c9c7e83499cb200b6f671d71ee53dc`;
- [#3938](https://github.com/storytold/designcraft/pull/3938), @ruchirguitar, `f0db6014fde927d86bc825498963acb575f02cd2`;
- [#3459](https://github.com/storytold/designcraft/pull/3459), @Terra854, `88031afff48461576aa4d4fd1dc75e1f3e49a05a` (UI/render follow-up to P11.44).

Original licences/notices remain. Pagenor retains its pinned egui shell, existing
PDF progress worker and scoped lazy fonts. The adaptation adds transient
source-UID filename memory, warning presentation after successful delivery, and
readiness-aware canvas/SVG invalidation. The absent newer batch export framework
is not ported. No fonts/assets, source-text conversion, codec, installed-app or
Craft UI changes are included. [Scope and validation](docs/upstream-adoption-20261209.md).


## Print options and page order — P11.46 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3537](https://github.com/storytold/designcraft/pull/3537), @AlPaka1234, `5c4654aa518d401b0e402b2abeb0e618b081333c`;
- [#3704](https://github.com/storytold/designcraft/pull/3704), @AlPaka1234, `1d059a659b16a51b1744f1f7fbc705ba7f8d242b`.

Original licences/notices remain. Pagenor keeps its pinned egui and craft-print
versions and the existing native spooler. The adaptation validates job and bounded
CUPS options, maps page order into PDF export, shares the PDF report/marks path,
and groups the Print form. Unsupported upstream standards and newer driver
properties UI are not offered. Tests never submit a real print job. No fonts,
assets, source-text conversion, codec, installed-app or Craft UI changes.
[Scope and validation](docs/upstream-adoption-20261209.md).


## Book PDF options and page boxes — P11.47 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream
[#3739](https://github.com/storytold/designcraft/pull/3739), @googlarz,
`cba06659ab3abf9bd75bd42c2363a89752d6398b`. Original licences/notices remain.
Pagenor retains its older Book model, pinned Rust PDF/render libraries and egui
shell. The adaptation reuses its PDF report/dialog, maps global chapter ranges,
retains private font ownership, preserves merged trim/bleed boxes, and refuses
unsupported merge options. Source files and unrelated documents remain intact.
The distinct book/dialog identity guards delayed saves. The existing synchronous
Book export and interactive-annotation merger limitations remain documented.
No fonts/assets, source-text conversion, document-codec, installed-app or Craft UI
changes. [Scope and validation](docs/upstream-adoption-20261209.md).


## PDF font/glyph diagnostics — P11.48 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3453](https://github.com/storytold/designcraft/pull/3453), @Terra854, `0041f6c6b0bd5961ef4680055564521abe915bd0`;
- [#3935](https://github.com/storytold/designcraft/pull/3935), @ruchirguitar, `8336811e0f504c7d57f85b0b6a32577374e06151`.

Original licences/notices remain. Pagenor retains its Rust composition, pinned PDF
libraries and progress/report pipeline. Diagnostics inspect original visible glyphs
before flattening, preserve source bytes and scoped fonts, and bound warnings.
No font/assets, source-text conversion, dependency, document-codec, installed-app
or Craft UI migration. [Scope and validation](docs/upstream-adoption-20261209.md).


## Layers extraction and read order — P11.49 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3460](https://github.com/storytold/designcraft/pull/3460), @Terra854, `a3651eb26b1274fa1b530373707a73bccfe69085`;
- [#3275](https://github.com/storytold/designcraft/pull/3275), @dotCooCoo, `6ffa54923b932f1ac312361f3157cfc7e22bceef`.

Original licences/notices remain. Pagenor retains its pinned egui shell, native
synchronous open path and scoped import requests. The adaptation adds explicit
ordinary-group extraction with source/transform/history preservation and ordered
browser completion slots. It does not migrate the newer tree widget or native
background-open framework. No fonts/assets, source-text conversion, document-codec,
dependency, installed-app or Craft UI migration.
[Scope and validation](docs/upstream-adoption-20261209.md).


## Word notes, IDML alternatives and EPUB languages — P11.50 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3753](https://github.com/storytold/designcraft/pull/3753), @Mohammed-Taher, `5f75871f34e2e7583a880276b37f43e721b8eacb`;
- [#3812](https://github.com/storytold/designcraft/pull/3812), @seanth, `70dd3b6cb15489a46011724d7722b0e43f09a7c7`;
- [#3884](https://github.com/storytold/designcraft/pull/3884), @googlarz, `7ebfb63681e275e486c9bd54d9bb4a4f0910310f`;

Original licences/notices remain. Pagenor adapts the existing Word importer and
placement path, IDML item options, and older EPUB writer. It retains source text,
import budgets, styles and explicit language validation. Newer Word/endnote and
nested/fixed EPUB writer frameworks are not ported. No font/assets, source-text
conversion, dependency, document-codec, installed-app or Craft UI migration.
[Scope and validation](docs/upstream-adoption-20261209.md).


## JPEG orientation and embedded WMF bitmaps — P11.51 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3403](https://github.com/storytold/designcraft/pull/3403), @autocraft-bot[bot], `f19c45f00908558f61e91a50e8d204237d7ae7e6`;
- [#3105](https://github.com/storytold/designcraft/pull/3105), @dylanmtaylor, `b8c4c99a7c164e3b8b8871689df3097e9580a9c6`;
- [#3149](https://github.com/storytold/designcraft/pull/3149), @FredApps, `3ada6daa7e06501d92362c8dfdbc03a0a38434df`;
- [#2923](https://github.com/storytold/designcraft/pull/2923), @jayzed80, `e253547589e3d325866135c42f74bc6926c94151`;

Original licences/notices remain. The bounded adaptation retains Pagenor branding,
source text, font scopes, pinned libraries and Rust architecture. Exact scope and
remaining limitations are recorded in the [validation ledger](docs/upstream-adoption-20261209.md).


## Recorded PDF crops and reachable asset references — P11.52 (2026-12-10)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3748](https://github.com/storytold/designcraft/pull/3748), @aniketwaghh, `2c14b128a3e72e5c70cb68f0fe09f1c63a785139`;
- [#3354](https://github.com/storytold/designcraft/pull/3354), @LeonGuoHOC, `01d3a3ae0ca05a65750985064a91a341bc4a05f0`;

Original licences/notices remain. The bounded adaptation retains Pagenor branding,
source text, font scopes, pinned libraries and Rust architecture. Exact scope and
remaining limitations are recorded in the [validation ledger](docs/upstream-adoption-20261209.md).


## Tagged PDF lists and actual-ink table fitting — P11.53 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3756](https://github.com/storytold/designcraft/pull/3756), @AlPaka1234, `2752ec2611c851ef58f18cdedf0fbc302bbd2703`;
- [#1154](https://github.com/storytold/designcraft/pull/1154), @y-az, `89cf751c8e5e0f770d3a47e89164f7151e20ead1`;

Original licences/notices remain. The bounded adaptation retains Pagenor branding,
source text, font scopes, pinned libraries and Rust architecture. Exact scope and
remaining limitations are recorded in the [validation ledger](docs/upstream-adoption-20261209.md).


## Bounded shared undo history — P11.54 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3478](https://github.com/storytold/designcraft/pull/3478), @AlPaka1234, `fedc148ea0c5374665c6bf161054468c9ac7f260`;

Original licences/notices remain. The bounded adaptation retains Pagenor branding,
source text, font scopes, pinned libraries and Rust architecture. Exact scope and
remaining limitations are recorded in the [validation ledger](docs/upstream-adoption-20261209.md).


## Exact Mac slices and compatible package smoke checks — P11.55 (2026-12-09)

Selected MIT OR Apache-2.0 behaviours are adapted from upstream:
- [#3797](https://github.com/storytold/designcraft/pull/3797), @jasiek, `12413d28d46618f4c2ffb512193e7c95a2d3058a`;

Original licences/notices remain. The bounded adaptation retains Pagenor branding,
source text, font scopes, pinned libraries and Rust architecture. Exact scope and
remaining limitations are recorded in the [validation ledger](docs/upstream-adoption-20261209.md).

## P11.56 — 11 December 2026

Adapted [#4045](https://github.com/storytold/designcraft/pull/4045) by @AlPaka1234 at `bf5c87ab8505c12912573d4aeeb7795b6c8a9973` under the retained MIT OR Apache-2.0 licences. Shifted punctuation accelerators resolve through physical punctuation positions while logical letters, plain text, AltGr and composition retain their existing routing. Regression cases cover Mac and Control-based platforms. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.57 — 11 December 2026

Adapted [#3986](https://github.com/storytold/designcraft/pull/3986) by @Zaxaerith at `31214d8ba39e6cda748e6378867358ac2429c846` under the retained MIT OR Apache-2.0 licences. The Character panel exposes independent horizontal and vertical glyph scales as percentages, with presets and accessible names, through the existing type.char command. Stacked rows keep both controls visible in narrow docks; regressions cover independent edits, undo, document-bound drafts and panel bounds. Offscreen rendering confirmed both preset dropdowns fit. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.58 — 11 December 2026

Adapted [#3964](https://github.com/storytold/designcraft/pull/3964) by @skylartaylor at `efd339d01c2c6f886a5b311555dca04d731f05b4` under the retained MIT OR Apache-2.0 licences. Plain double-clicks on the Zoom and Hand tools invoke the existing Actual Size and Fit Spread commands. Single clicks and modified tool gestures retain their behavior; a virtual full-window regression checks tool selection, unchanged single-click zoom, and command-equivalent double-click results. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.59 — 11 December 2026

Adapted [#3956](https://github.com/storytold/designcraft/pull/3956) by @skylartaylor at `07f54a578c812212afa30604b635fbfe6fbe8e61` under the retained MIT OR Apache-2.0 licences. Swatches can be dragged onto an editable canvas object: its visible edge targets the stroke, its interior the fill. Shared stroke geometry follows caps, joins, dashes and arrowheads. Drops respect hidden/locked objects, covering UI and source-document identity, retain selection, and apply through one undoable object command. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.60 — 11 December 2026

Adapted [#3957](https://github.com/storytold/designcraft/pull/3957) by @skylartaylor at `b6f11db07dbc00a235b6a6de141b8a37714ba1b7` under the retained MIT OR Apache-2.0 licences. Swatches move before another swatch, into a color group or back to the top level through a single undoable swatch.move command. The UI shows drop markers, keeps special colors pinned, and rejects foreign-document drags. Input types and budgets are validated before mutation; regressions cover ordering, grouping, undo and atomic refusals plus an actual virtual row drag. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.61 — 11 December 2026

Adapted [#3989](https://github.com/storytold/designcraft/pull/3989) by @AlPaka1234 at `5c4166b87178f69e605d78f23fc41d8c6c0c49c1` under the retained MIT OR Apache-2.0 licences. Borderless table cells now retain nonprinting editing boundaries, including merged and RTL cells, nested clipping, inherited masters and anchored tables. Reuse resolved border geometry, cull offscreen content and bound clipping subdivision and nested work; normal-mode Frame Edges controls visibility. Printed and raster artwork retain only actual borders. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.62 — 11 December 2026

Adapted [#3993](https://github.com/storytold/designcraft/pull/3993) by @AlPaka1234 at `861028d62dbb8bb0f513a0c09b9f49299b7dd4e2` under the retained MIT OR Apache-2.0 licences. Selected parallel ruler guides now show their span as W or H in the axis ruler units across Control, Properties and Info. Add bounded transient guide selection, Shift-click highlighting, click-without-move protection, and atomic Delete/undo; object/text/blank-canvas selection clears guide state. Keep object-only commands disabled for guide selections. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.63 — 11 December 2026

Adapted [#3758](https://github.com/storytold/designcraft/pull/3758) by @AlPaka1234 at `75cde10e6697cb8dec5a77472318d6e80da9fc37` under the retained MIT OR Apache-2.0 licences. Text-wrap boundaries are shown as nonprinting canvas outlines in Normal mode when Frame Edges is enabled or the object is selected. Preserve existing composition clearance semantics and document data. Bound offset geometry and per-pane weak-document caches; include inherited masters and anchored objects. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.64 — 11 December 2026

Adapted [#3996](https://github.com/storytold/designcraft/pull/3996) by @AlPaka1234 at `2cd03b9fdc4cfccd67a4620ad04148daf62f9534` under the retained MIT OR Apache-2.0 licences. Find/Change gains compact special-character pickers for Text and GREP fields. Decode caret codes once, preserve unknown tokens and Unicode, escape dangling prefixes and replace the selected field text. Bound capture expansion and normalized replacement bytes across the document before committing edits; filtered-out matches do not consume the replacement budget. Preserve existing EOF formatting and undo. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.65 — 11 December 2026

Adapted [#3997](https://github.com/storytold/designcraft/pull/3997) by @AlPaka1234 at `4d605a807b3b2bd2ea213a8081a7a8c9e534741a` under the retained MIT OR Apache-2.0 licences. Live preflight has a persisted application-wide toggle in the Preflight panel and status-bar context menu. Disabling clears cached verdicts and queued checks; an in-progress check may finish but its result is discarded. An atomic worker-lifetime guard prevents overlapping workers during rapid re-enabling. Explicit preflight.run remains available. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.66 — 11 December 2026

Adapted [#4018](https://github.com/storytold/designcraft/pull/4018) by @skylartaylor at `1ed4670b30cfb5f2cb14cb6dfa6bdabc9bcb3069` under the retained MIT OR Apache-2.0 licences. Rectangle creation now validates both dimensions, disables OK and blocks Enter while either is invalid. Direct confirmation preserves the dialog and returns an error rather than silently substituting 72 pt. Existing ruler units and explicit measurement suffixes are preserved. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.67 — 11 December 2026

Adapted [#4017](https://github.com/storytold/designcraft/pull/4017) by @skylartaylor at `2de8cb78cfbe5303c95ab26f73114a83a684435b` under the retained MIT OR Apache-2.0 licences. Second document windows choose a monitor-aware initial size and position once per open. The native host supplies monitor bounds in egui points, including scaled and offset displays. Unknown bounds keep platform placement. Since the pinned host has no portable work-area API, placement conservatively reserves space for desktop chrome; it does not claim an exact taskbar or Dock work area. Synthetic monitor and viewport tests cover scaling, offsets, cached placement and reopening. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.68 — 11 December 2026

Adapted [#3949](https://github.com/storytold/designcraft/pull/3949) by @dawe-rgb at `76185a84f616c925bb67b150fa809833b93656a0` under the retained MIT OR Apache-2.0 licences. Remember PDF filenames by canonical native source path, with separate open-document identities for unsaved and virtual sources. Resolve identity after successful source I/O, never during painting. First save transfers an unsaved name; Save As creates a distinct identity. Capture identity when asynchronous export starts, including first-save settlement, so late completion belongs to its source. Retain a bounded session-only file-name cache across close/reopen, and remove closed unsaved names. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.77 — 11 December 2026

Adapted [#4001](https://github.com/storytold/designcraft/pull/4001) by @johnhart96 at `a03bc980a33712d972901dd83a481e065dd077c8` under the retained MIT OR Apache-2.0 licences. Print and PDF export dialogs gain an exported-sheet preview with previous/next navigation, using the same range, spread, marks, conformance and print-order parsing as export. Native rendering runs on one bounded background worker with debounce, cancellation and stale-result checks; document/font snapshots and textures are released when finished or closed. Preserve the selected sheet during font-only refresh. Budget chosen artwork, including PDF content-box measurements, before decoding or rasterizing; excessive previews report an explicit limitation while export stays available. Browser and book previews show an unavailable hint. Preview never writes the requested output path or submits a print job, and keeps existing PDF progress/completion behavior. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.69 — 11 December 2026

Adapted [#3959](https://github.com/storytold/designcraft/pull/3959) by @r31lin at `a785364b398832d76d6b6311470ee94e3820c88f` under the retained MIT OR Apache-2.0 licences. Reuse page-independent cross-reference compositions and semantic running-header and destination signatures when their resolved values are unchanged. Keep font scope/generation, section, style, wrapping and nested-variable dependencies; bounded semantic analysis falls back to conservative invalidation for excessive input. No document format change. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.70 — 11 December 2026

Adapted [#4008](https://github.com/storytold/designcraft/pull/4008) by @googlarz at `921e566a0267afced21a671b4ff39b74294e40a2` under the retained MIT OR Apache-2.0 licences. Unify normal and primary autoflow progress tracking, stop stalled or alternating layouts, and count continuing table body rows as forward progress. Preserve original blank pages and frames; remove only newly created empty tail content. A bounded private probe distinguishes impossible fitting from a genuinely exhausted page budget; overset source text stays intact. Already-fitting stories skip tail-cleanup composition when no frames or pages were created. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.71 — 11 December 2026

Reviewed [#4015](https://github.com/storytold/designcraft/pull/4015) by @autocraft-bot[bot] at `99d9926c4e2dcfbd77dabc54216d754713388fa2` under the retained MIT OR Apache-2.0 licences. Verified existing local implementation e504ac9 (P11.25) against upstream #4015. Native ZIP and legacy JSON loading both repair stale frame threads before validation, preserve all unplaced story text, and derive legacy vertical type from the first surviving owned frame. Grouped, parent-page and anchored frame ownership remains covered. Retain the existing implementation; no duplicate production code or format migration. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.72 — 11 December 2026

Adapted [#2715](https://github.com/storytold/designcraft/pull/2715) by @jayzed80 at `f2d6f376bd6d813823f9f1734e74b65464436659` under the retained MIT OR Apache-2.0 licences. Resolve IDML symbol-font bullet glyph IDs through the exact original face and verify the chosen scalar by shaping it back to that glyph. Keep inherited and follow-text font/style behavior, existing Unicode bullets and unrelated private-use characters; missing or ambiguous mappings warn and use • in the text font without changing body text. Load adjacent Document Fonts before parsing under a private scope whose guard transfers to the opened document. Bound face lookups, reverse-cmap candidates and secondary style-definition copies; excessive inherited lookup metadata produces an import warning. The shared import resolver is ready for converted metadata; this does not add missing binary INDD bullet-record extraction. No format migration or font assets added. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.73 — 11 December 2026

Adapted [#3738](https://github.com/storytold/designcraft/pull/3738) by @aniketwaghh at `a8720370e01107e702cedfdfa1d9942187133993` under the retained MIT OR Apache-2.0 licences. Table cells inherit the actual host frame's page name, section marker, side and absolute page context, with an explicit ComposeOptions page still taking precedence. Re-layout page-dependent cells and repeated headers for each destination fragment while preserving measured row geometry. Keep page-start constraints local to the cell measurement frame and bound nested dependency walks. No source text or table structure changes. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.74 — 11 December 2026

Adapted [#3740](https://github.com/storytold/designcraft/pull/3740) by @aniketwaghh at `1a78a5e61fbce6e844cf6ff9f816e010dacec168` under the retained MIT OR Apache-2.0 licences. Continue default list numbering through non-list paragraphs and tables while retaining explicit restarts and named-list scopes. Share paragraph-label and tracked-deletion rules between composition and cross-reference values, skip genuinely empty/deleted paragraphs, and count named table anchors without emitting labels for them. Preserve PDF list structure and visible continued numbers; source text and document format remain unchanged. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.75 — 11 December 2026

Adapted [#3743](https://github.com/storytold/designcraft/pull/3743) by @aniketwaghh at `2449194e0ff3b68f2013dc424953e721dce0a6c7` under the retained MIT OR Apache-2.0 licences. Fit short text in shaped frames using bounded interior band intersections instead of imposing the external-wrap minimum width on the frame itself. Keep external text-wrap sliver and drop-cap rules intact. Build transient closed outlines through the existing bounded geometry helper; excessive or invalid shape complexity yields overset instead of falling back to a bounding rectangle outside the clipping path. No document-format change. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.76 — 11 December 2026

Adapted [#4006](https://github.com/storytold/designcraft/pull/4006) by @googlarz at `632c180d4d13eb37da3236b6fa085a3d6642badc` under the retained MIT OR Apache-2.0 licences. Checked Text Only, RTF, HTML and reflowable EPUB exports retain generated cross-reference text and composed destination page names, continued list numbers and bullets, including original marker font/style. Share bounded destination/label/visible-text metadata through nested table cells; skip merged followers and preserve unrelated legacy private-use characters, Unicode and source formatting. RTF uses a single-pass transient projection and the existing formatter with streamed resolved runs; HTML/EPUB reuse the existing image/media writer and retain language, RTL and export-tag styling. Budget failures propagate before atomic destination writes, without source edits or silent truncation. Share compact metadata counting with semantic cache eligibility so ordinary books stay eligible for reuse. Retain compatibility String APIs and the existing tagged/fixed-layout paths; no format migration, new font assets or font-embedding framework. See [local adoption notes](docs/upstream-adoption-20261211.md).

## P11.79 — 16 December 2026

Adapted [#4216](https://github.com/storytold/designcraft/pull/4216) by @aiongg at `904e2def317c96611232088309586aeafb45af38` under the retained MIT OR Apache-2.0 licences. Adds a configurable Indent to Here shortcut through Pagenor's command catalog and existing raw text insertion, with focused native fields/dialogs protected. No shared-framework or document-format migration. [Scope and validation](docs/upstream-adoption-20261216.md).

## P11.80 — 16 December 2026

Adapted [#4206](https://github.com/storytold/designcraft/pull/4206) by @aiongg at `d9a795d1131007dd6d994aee6166e175df7d926f` under the retained MIT OR Apache-2.0 licences. Point fields accept typed units; Data Merge follows horizontal/vertical ruler units. Use the existing bounded measurement reader, including picas and other units Pagenor already supports. Keep point storage and existing percentage/angle behavior. Data Merge inset and spacing edits still use data.options and undo.

Adapted [#4185](https://github.com/storytold/designcraft/pull/4185) by @aiongg at `b450acdf73c963cb11da615251e9dec4aa615b5b` under the retained MIT OR Apache-2.0 licences. Unlock/Show All respects master-page editing. Operate on the existing parent-spread collection while editing masters and on document spreads otherwise. Keep top-level/all-spreads semantics, explicit-id commands and undo.

Adapted [#4217](https://github.com/storytold/designcraft/pull/4217) by @aiongg at `80d114d214b9a8524e0247240a8d737dccbb12a5` under the retained MIT OR Apache-2.0 licences. Text-frame gutter, inset and auto-size in the object Control bar. Use existing object.textFrameOptions; show mixed values without replacing omitted options. Reject locked layers/items, graphic mixtures and path text. Keep horizontal overflow scrolling and the existing two-row bar.

Adapted [#4129](https://github.com/storytold/designcraft/pull/4129) by @AlPaka1234 at `f99319222ac4793bf222e40d8798675a1de01510` under the retained MIT OR Apache-2.0 licences. Pagenor title-bar mark before Home. Reuse the owner-supplied Pagenor small SVG and existing cached SVG renderer. The decorative mark takes no keyboard focus or action. No upstream icon, new asset or branding change.

Adapted [#4192](https://github.com/storytold/designcraft/pull/4192) by @aiongg at `95256ad8a99e215ddc136435fbb75901404f8eba` under the retained MIT OR Apache-2.0 licences. Flatpak host cursor-theme lookup. Add XCURSOR_PATH in both Pagenor manifests without additional filesystem grants. Retain current host/X11/Wayland and sandbox policy. Actual GNOME/Flatpak runtime validation requires Linux; the local manifest contract is tested.

Adapted [#4107](https://github.com/storytold/designcraft/pull/4107) by @seanth at `46e834a9c33313b93fa01747fe5155c7dd100094` under the retained MIT OR Apache-2.0 licences. Footnote Options retains its size across tabs. Use a responsive fixed body footprint and width within the available screen. Keep a scrollbar on smaller windows and stable OK/Cancel. Pagenor Text Frame Options already has one combined form, so no upstream tab framework is introduced.

Adapted [#4012](https://github.com/storytold/designcraft/pull/4012) by @googlarz at `5922df1a804ad5216d6d264a6ab0761b1cddb897` under the retained MIT OR Apache-2.0 licences. GREP respects case by default. Update the engine matcher and Find/Change checkbox/requests consistently. Literal text remains case-insensitive by default. A user checkbox choice or explicit command option wins; inline GREP flags remain supported.

[Local scope and validation](docs/upstream-adoption-20261216.md).

Adapted [#4130](https://github.com/storytold/designcraft/pull/4130) by @AlPaka1234 at `b53ad9db32fba803cca0e31232dada14b619bb7e` under the retained MIT OR Apache-2.0 licences for P11.80. Dock Control at Top or Bottom with the existing egui panels, command catalog, preferences, custom workspaces and control/MCP interface. No shared-framework or document-format migration. [Local scope and validation](docs/upstream-adoption-20261216.md).

## P11.81 — 16 December 2026

Adapted [#4181](https://github.com/storytold/designcraft/pull/4181) by @aiongg at `b343b4f27fb596c93fb654bbd506ec77d5ee9a63` under the retained MIT OR Apache-2.0 licences. Option/Alt+Up/Down steps leading. Use the existing text formatting targets. Each selected run starts from its own resolved leading; Auto resolves font size and paragraph Auto Leading. Preserve mixed styles, caret formatting, selected empty paragraphs and empty stories, with finite validation and one undo step. Cmd/Ctrl adds the larger 10-point step; Shift-modified navigation stays unchanged.

Adapted [#4203](https://github.com/storytold/designcraft/pull/4203) by @aiongg at `9ff190d9b264e158082d46e516257ecb037eb931` under the retained MIT OR Apache-2.0 licences. Drop-cap Lines defaults to one character when all selected paragraphs have zero. Keep exact type.para/import requests unchanged. Only existing UI fields apply the convenience. The Paragraph panel checks every resolved paragraph the command touches; mixed existing counts are retained. Paragraph Style Options tracks its generated Characters draft so reverting Lines to zero restores the previous draft and manual Characters edits win.

Adapted [#4249](https://github.com/storytold/designcraft/pull/4249) by @aiongg at `018527d27fabb9c22e6e4c3d5871802dce2a0fcf` under the retained MIT OR Apache-2.0 licences. Fit the initial Windows/Linux window to its monitor. Adapt the behavior using existing egui viewport facts and a single session-only decision. Unknown/invalid monitor geometry waits; maximized/fullscreen windows stay as they are. Use the same conservative desktop-chrome reserve as secondary-window placement rather than claiming an exact OS work area. Never send this maximization on macOS or WASM. No new host framework or dependency.

[Local scope and validation](docs/upstream-adoption-20261216.md).

For P11.81, adapted [#4291](https://github.com/storytold/designcraft/pull/4291) by @aiongg at `6c38450ea5c3daab68745cb65efa7e489489eae8` under retained MIT OR Apache-2.0 licences. Share Pagenor's existing paragraph-direction behavior between panel and Control bar; add exact Unicode LRM/RLM insertion through existing raw text.insert. No paragraph model or document-format migration. [Local scope and validation](docs/upstream-adoption-20261216.md).

## P11.82 — 16 December 2026

Adapted [#4230](https://github.com/storytold/designcraft/pull/4230) by @aiongg at `8cb673d44d645d33abde61af883c6098dfb0418f` under retained MIT OR Apache-2.0 licences. Expose the existing alternating row/column fill patterns through an egui dialog, with private document/table targets, draft-only edits and one-step undo. No document model migration. [Scope and validation](docs/upstream-adoption-20261216.md).

Adapted [#4123](https://github.com/storytold/designcraft/pull/4123) by @AlPaka1234 at `f96077daa4d97b3f49a42ca430c9510bb5ac5a9b` under retained MIT OR Apache-2.0 licences. Cmd/Ctrl+arrows adjust independent image-grid gaps using the existing Place tool and commands. Retain uniform-gutter compatibility; validate axis gaps and keep preview/release geometry together. [Scope and validation](docs/upstream-adoption-20261216.md).

For P11.82, adapted [#4189](https://github.com/storytold/designcraft/pull/4189) by @aiongg at `039b6cf918329af1cecdb6c93cc326bcded4d8b9` under retained MIT OR Apache-2.0 licences. Explain locked, layer-locked and inherited master guides on a canvas press using the existing guide model, without changing its inheritance rules. [Scope and validation](docs/upstream-adoption-20261216.md).

For P11.82, adapted the compatible portion of [#4264](https://github.com/storytold/designcraft/pull/4264) by @aiongg at `c366ffc82c42adc0c2d91bde7c9d0379ce61f061` under retained MIT OR Apache-2.0 licences. Share the drawn vertical spread-guide overhang with hit testing and limit lock explanations to Normal mode. Pagenor's layer model has no separate Lock Guides flag; that model/UI addition remains deferred. Its master guides already retain per-side spans. [Scope and validation](docs/upstream-adoption-20261216.md).

## P11.83 — 16 December 2026

Adapted [#4152](https://github.com/storytold/designcraft/pull/4152) by @googlarz at `6e2a813f0fd33b8187d5e1b14a289847daa03c4d` under retained MIT OR Apache-2.0 licences. Release unreachable compositions on close, revert and data-preview end; retain open/saved/undo/redo/interaction states. Include Pagenor's plain cross-reference cache and previous buffer; retire the last document's cache so old jobs cannot refill the idle session. No diagnostic API or hot-path history scan. [Scope and validation](docs/upstream-adoption-20261216.md).

Adapted [#4191](https://github.com/storytold/designcraft/pull/4191) by @kubuntugamer at `9be47621fa3120c09caab5d3afd07b88c3956ae0` under retained MIT OR Apache-2.0 licences. Hash document-wide composition inputs, including nested note options, condition names and older-base baseline/title dependencies; conservatively repaint on global condition/endnote/stroke/ink/title changes. Keep Pagenor's streaming metadata hasher. [Scope and validation](docs/upstream-adoption-20261216.md).

Adapted [#4011](https://github.com/storytold/designcraft/pull/4011) by @googlarz at `713b2c5f594ff71b8e8a40b55eb64ebecf2bf646` under retained MIT OR Apache-2.0 licences. Record absolute image-link identities for relative package/copy destinations while retaining original write paths and OutputRoot's canonical validation, redirect refusal and atomic writes. Use ordinary absolute paths rather than serialize Windows canonical verbatim prefixes. [Scope and validation](docs/upstream-adoption-20261216.md).

Adapted [#4004](https://github.com/storytold/designcraft/pull/4004) by @googlarz at `f87797ee9b3466c5de2ec546024fe2397d2122f6` under retained MIT OR Apache-2.0 licences. Apply the Footnote Options paragraph style to existing footnotes, including table cells and notes nested in endnotes. Validate the style and bounded traversal before editing; preserve text and character/paragraph overrides and keep one undo step. [Scope and validation](docs/upstream-adoption-20261216.md).

P11.83 local validation: all seven required gates passed; 3,583 native tests passed, 0 failed, 7 existing skips. Fifteen focused regressions cover the adapted behavior. Style edits preflight a 64-level traversal and 64 MiB name-expansion budget before copying; dynamic-font generation invalidation remains active. No dependency/document-format/version migration or app restart.

## P11.84 — 28 December 2026

Adapted [#4997](https://github.com/storytold/designcraft/pull/4997) by @MarekSpodBiedry at `b28a9ef0e423868d5764e03773a4afdd48cf6788`. Adapted [#5015](https://github.com/storytold/designcraft/pull/5015) by @1RB at `d5949095f46568ce71bd173265c145b834280043`. Used under the retained MIT OR Apache-2.0 licences. Backspace, Delete, Cut and Clear next to a table no longer join the text beside it to the table's paragraph, where only the table is drawn and the text vanished from the page. Deleting just that return moves the caret and makes no undo step. An empty paragraph beside the table can still go. The same rule holds with tracked changes on.

## P11.85 — 28 December 2026

Adapted [#5059](https://github.com/storytold/designcraft/pull/5059) by @jayzed80 at `f847277e4b9915b0e0340419b15fc04fe905fad6`. Used under the retained MIT OR Apache-2.0 licences. A renamed or deleted condition is also changed in footnotes, endnotes, nested cells, paragraph and character styles, emptied text and the format waiting at the caret. Deleting the last condition of some text does not switch on a condition of its style. Pagenor's staged end-of-text formatting is kept. An older Pagenor test asserted that styles were left out of a rename; it now checks that only the condition's name changes in them.

## P11.86 — 28 December 2026

Adapted [#3156](https://github.com/storytold/designcraft/pull/3156) by @skylartaylor at `44c2d2645b095d6e3531b9113f5cb407b8e776b4`. Used under the retained MIT OR Apache-2.0 licences. Merging layers moves members of groups and objects anchored in text, cells and notes to the remaining layer, and new objects go there as well. Spreads, parents and stories that hold nothing of the merged layers stay shared with the undo snapshot.

## P11.87 — 28 December 2026

Adapted [#4882](https://github.com/storytold/designcraft/pull/4882) by @MarekSpodBiedry at `0665aa862d1d9e8fe1039ad7203b04b059ae9dcf`. Used under the retained MIT OR Apache-2.0 licences. Two embedded files with identical bytes but different names stay two assets that share one copy of the bytes in memory. PageMaker import, whose picture names are made up on import, still uses one asset for a repeated picture.

## P11.88 — 28 December 2026

Adapted [#1935](https://github.com/storytold/designcraft/pull/1935) by @Silvertree2010 at `84801932f2897a4b355e634132f58c7d2ae01996`. Used under the retained MIT OR Apache-2.0 licences. Native and legacy files that reuse an object id open: the first object keeps the id, later ones get a fresh one and take their own place in their story's thread. An id at the very top of the range is refused as before instead of overflowing.

## P11.89 — 28 December 2026

Adapted [#5057](https://github.com/storytold/designcraft/pull/5057) by @jayzed80 at `fc0a6363ccaf2bfc3f70218ebf1d33a618b0afd6`. Used under the retained MIT OR Apache-2.0 licences. Condition references in IDML are written with escaped names, so a name with a space or other separator stays one reference on export and import.

## P11.90 — 28 December 2026

Adapted [#4965](https://github.com/storytold/designcraft/pull/4965) by @aiongg at `d1b014c03aba1afa2b294eaf908a5d333e3816a0`. Used under the retained MIT OR Apache-2.0 licences. Update numbering, synchronise styles, add, remove, move and style source refuse to go by a book that another session has changed on disk since it was read, before anything is written. A missing book file does not block an update. Upstream's user-interface part and its replacement token were not taken.

## P11.91 — 28 December 2026

Adapted [#2313](https://github.com/storytold/designcraft/pull/2313) by @Hamza0101 at `c4b51988eeb1fd9cacadb243aaf61a6263784ed7`. Adapted [#2314](https://github.com/storytold/designcraft/pull/2314) by @Hamza0101 at `6b397522b3a4b1894432a0c2abc6bbc8b73fdf1c`. Adapted [#4895](https://github.com/storytold/designcraft/pull/4895) by @MarekSpodBiedry at `a9f707db568fb3164e4e9a964fa109766da5d3df`. Adapted [#5086](https://github.com/storytold/designcraft/pull/5086) by @ashokram-si at `24de7cafad39f728a8068aab67b7250b15806cf1`. Adapted [#1104](https://github.com/storytold/designcraft/pull/1104) by @sanyamsingh001 at `e078128c0c4ce82bdfd97c8cba25d6036f344e47`. Adapted [#2295](https://github.com/storytold/designcraft/pull/2295) by @Hamza0101 at `550b3c01d64d9eea2cb802fe17b667f1b504e021`. Adapted [#2348](https://github.com/storytold/designcraft/pull/2348) by @Hamza0101 at `97e75f8fc4406ee0d392dd7de910e536233cdafc`. Adapted [#1161](https://github.com/storytold/designcraft/pull/1161) by @y-az at `241d0a41db589ace21db1ebd6672854b576a2995`. Adapted [#5048](https://github.com/storytold/designcraft/pull/5048) by @alakaii at `07bdb87ad71f7ffe23d93a9852bfea726db1cbe6`. Adapted [#4630](https://github.com/storytold/designcraft/pull/4630) by @aiongg at `30cdc06cb21361501a4329e34bd33c4a35dbe059`. Used under the retained MIT OR Apache-2.0 licences. Objects and text pasted, placed or dropped into another document bring the swatches they name. Duplicated and pasted objects and text keep their hyperlinks, cut to the copied part; a link to a page number is left out in another document. Pasted text gives anchored objects fresh ids, and anchored text frames keep their own text through copy, paste, release and deletion. Placed Pagenor pages no longer link to an unrelated story. Replacing a frame's contents takes the frame out of its old story's thread. Dragging text keeps hyperlinks on their words and cross-reference targets intact, live captions follow a source anchored in text, and a hyperlink on text in a table cell is refused instead of landing on other text. Pagenor gradient stops hold plain colours, so upstream's gradient-swatch part does not apply. From #4630 only these behaviours were adapted, not its marker framework.

## P11.92 — 28 December 2026

Adapted [#4623](https://github.com/storytold/designcraft/pull/4623) by @axel584 at `cccb1b871751160eeac637331513706f3bfb3528`. Used under the retained MIT OR Apache-2.0 licences. `swatch.delete` takes `replaceWith` to give everything that used the swatch another one. Without it, a swatch in use leaves the Swatches panel and stays in the document as an unnamed colour, so nothing changes colour. The result says whether it was in use. Deleting a name that does not exist is now an error.
