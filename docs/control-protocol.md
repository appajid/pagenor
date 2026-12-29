# Control protocol

The desktop control channel is off by default. Start it explicitly with
`--control <port>`. It listens on `127.0.0.1` and speaks JSON lines: one request
object per line, one reply per line. Headless scripts do not need this transport.

Every request requires the same capability token as the app. Set
`PAGENOR_CONTROL_TOKEN` to a random secret of 32–1,024 UTF-8 bytes in the app and
client environments. If unset in the app, a fresh random 64-character hex token
is generated and printed once to stderr for the client to use. Invalid configured
tokens or startup failures disable the channel and show an app status message.
Tokens are not included in documents, preferences, error responses or request logs.

```sh
export PAGENOR_CONTROL_TOKEN="$(openssl rand -hex 32)"
pagenor --control 7979 &
pagenor-cli app --port 7979 --method ui.inspect '{}'
```

A client sends the token as a top-level field on every request:

```json
{"id": 1, "token": "<same capability token>", "method": "engine.execute", "params": {"command": "frame.create", "params": {"rect": [36, 36, 300, 200], "content": "text"}}}
{"id": 1, "ok": true, "result": {"id": 10, "story": 11}}
```

Missing or wrong tokens get `unauthorized` and close the connection before UI
or engine dispatch. Malformed input also closes the connection before later lines
can run, including an HTTP request followed by a JSON body. Blank lines are skipped.
`method` must be nonempty and at most 256 bytes; `params` is optional. Reflected
IDs are numbers, null or strings of at most 128 bytes; other IDs become null.

The server bounds request lines to 4 MiB (excluding CR/LF), concurrent connections
to 16, queued UI requests to 16 and authenticated requests per connection to
4,096. A full UI queue rejects the request before dispatch. Socket reads and writes
have a 30-second idle timeout; waiting for the app reply has a 60-second timeout.
A reply timeout does not cancel an already queued request; it may still execute.
These are operation/idle limits, not a total connection deadline. The final
EOF-terminated request remains supported. Click count is clamped to 1–16 and drag
steps to 1–10,000.

Connected CLI/MCP clients require `PAGENOR_CONTROL_TOKEN`, allow only loopback
destinations, serialize requests within 4 MiB and bound newline-terminated replies
to 64 MiB including the newline. A reply must match the request ID. A lost or invalid
reply drops the connection and returns an error: a command may already have run,
so the client never automatically replays it. A subsequent explicit call can reconnect.
Transport: `apps/pagenor/src/control_server.rs`; client: `crates/mcp/src/backend.rs`.

| Method | Params | What it does |
|---|---|---|
| `engine.execute` / `ui.menu.invoke` | `{command, params}` | Run any engine or UI command (see `engine.commands`). `ui.menu.invoke` without `params` acts like choosing the menu item: a command labelled "…" that takes parameters opens its dialog |
| `engine.commands` | — | Every command: id, label, menu path, shortcut, params doc, enabled |
| `document.inspect` | — | Pages, spreads, items, stories (overset), styles, swatches, selection |
| `ui.inspect` | — | Tool, UI state, view (zoom/origin), canvas rect, perf |
| `ui.menu.list` / `ui.tool.list` | — | Menu tree / Tools panel groups |
| `ui.tool.select` | `{tool}` | Select a tool (`selection`, `type`, `rectangleFrame`, …) |
| `ui.pointer` | `{events:[{kind: down\|drag\|up\|move\|doubleclick\|tripleclick, x, y, space?: "screen"\|"canvas", clicks?}], mods?}` | Drive the active tool through the same code path as the mouse; `clicks` on a `down` is the press count (3 = triple click); returns the selection, the tool and its cursor at the last event (e.g. `LoadedText`, `ThreadLink`, `Unthread`) |
| `ui.key` / `ui.text` | `{key, shift?, alt?, cmd?}` / `{text}` | Synthetic keyboard input (typing into a text frame) |
| `ui.move` / `ui.click` / `ui.drag` | screen points, `button?: left\|right\|middle` | Real egui pointer input — reaches every widget, menu and panel |
| `ui.set` | `{brightness?, panel?, rulers?, guides?, frameEdges?, baselineGrid?, documentGrid?, textThreads?, screenMode?, zoom?, page?, fit?}` | UI state |
| `ui.dialog.open` | `{id, fields?}` | Open a dialog by id (e.g. `paragraphStyleOptions` or `characterStyleOptions` with `{name, section}`, or `{new: true}` for a new style) |
| `ui.dialog.set` / `ui.dialog.confirm` / `ui.dialog.cancel` | `{field, value}` | Fill and confirm the open dialog |
| `ui.resize`, `ui.focus` | | Window control |
| `ui.screenshot` | `{path?}` | PNG of the whole window |
| `ui.render` | `{path?, page?, scale?, bleed?}` | Render a page headlessly (PNG; base64 if no path) |
| `app.open` / `app.save` / `app.export` / `app.quit` | | Files |

On desktop, `app.quit` checkpoints unsaved documents before requesting window
close. Recovery failures return `ok: false` and keep Pagenor open. A successful
response acknowledges the request; the subsequent close event checks recovery
again and can cancel closing if a later write fails. `app.quit` is also available
as a UI command through `engine.execute` and `ui.menu.invoke`.

Text `edit.copy` and `edit.cut` invoked through these command routes publish text
through the host's normal egui clipboard output. The command response does not
acknowledge a completed platform clipboard write. Object copies remain internal.

Data merge runs through `engine.execute` like any command: `data.source.select`, `data.fields`, `data.placeholder.add` /
`.remove`, `data.source.affix`, `data.join`, `data.sort`, `data.options` (including `skipWarnings`), `data.preview` /
`data.preview.stop`, `data.grid.create`, `data.merge`. `data.merge` creates and activates a new merged document; the
template stays as it was. `pdf` on that command writes the merged pages with the existing PDF export. Sources are CSV,
TSV, JSON, `.xlsx`, and `.xls` ([agents.md](agents.md#data-merge)).

Headless window screenshots (locked screen, hidden window): `cargo run -p pagenor-ui-egui --example ui_shot -- script.jsonl`, where each line is one of the requests above, `{"shot": "/abs/out.png"}` or `{"steps": n}` (renders the whole UI offscreen with wgpu).

The MCP server (`pagenor-cli mcp`) wraps the same methods for Claude and other agents.

AI window, background tasks and review commands are documented in [AI assistant](ai-assistant.md).

`ui.paste` also accepts `{ "image": "<base64 raster file>", "name": "image.png" }`
when the document has focus. An ordinary text insertion point receives an inline
image; otherwise it fills a selected empty frame or creates an embedded graphic.
Pixel/byte limits and the same atomic command validation apply as `edit.pasteImage`.


### Interactive PDF export feedback

`file.exportPdf` and `app.exportPdf` with an explicit `path` retain their synchronous
results (`path`, `bytes`, `pages`, `warnings`). Native picker-driven UI exports run
asynchronously. A UI command with `background: true` and a path opts into that
same behavior and returns `{queued: true, operationId, path}`. Engine/CLI commands
do not opt in through this UI-only parameter.

Poll `ui.inspect.pdfExport`: while pending it contains `busy: true`, `operationId`,
`phase` (`preparing`, `pages`, `finishing`, `saving` or `cancelling`), `done`, `total`
and `last: null`. Counts refer to output PDF pages, including spreads. Completion
has `busy: false` and `last` with the matching `operationId` and `path`, plus either
`bytes`, `pages`, `warnings`; `error`; or `cancelled: true`. No job yet is reported
with operationId 0 and last null. Only one interactive job can be active; the next
started job replaces the previous terminal result. The native host must continue
processing frames. Direct synchronous results do not use this UI job state.

### Page selection and range operations (P11.36)

`engine.execute` also accepts UI command `app.selectPages`: `{pages:[1,2,4]}`
selects zero-based page positions; `{page:4,extend:true}` extends from the anchor;
`{page:4,toggle:true}` toggles a page. `{pages:[]}` clears the transient selection,
and `{}` reads it. Selection is document-scoped, follows stable page ids through
reordering, and does not dirty the document or add undo entries.

`ui.dialog.open` accepts `applyMaster` and `movePages`. Both default to the Pages
panel selection (or the page in view), capture the document identity, validate
without closing on error, and use one-based page positions in their `pages`
field, e.g. `2-4, 7` or `all`. `applyMaster` accepts `parent` (a master prefix/name string, or
an empty string or null for [None]). `movePages` accepts `insert` (`before`, `after`, `start`, `end`) and a
zero-based `page` destination for before/after. Confirmation after switching
documents is refused. Future-page master defaults are unaffected.

The underlying `layout.pages.move` retains zero-based `{from,to}`. Alternatively,
give `pages` (zero-based array or one-based range string) and exactly one of
`before` (insertion gap, 0 through page count), `after` (existing page index),
or `to` (final starting index after removal). Range input is normalized in
document order. Moves through non-shuffling multi-page spreads are refused.

`layout.pages.duplicateSpread` accepts one zero-based `spread` (default 0),
optional `atEnd`, or a `to` insertion gap for a single spread. For several
spreads, use nonempty `spreads:[...]`, optionally `atEnd`; source order within
each spread is retained and repeated indices are deduplicated. The reply
contains the first copied `page` and all copied `pages` at their final indices.

The `ui.set` fields `controlBar` (boolean) and `controlBarDock` (`"top"` or `"bottom"`) control the two-row Control panel. The command `window.controlBarDock {dock?: top|bottom}` provides the same docking action; omission toggles it. Dock placement is remembered in UI preferences and custom workspaces, with top placement for older settings. It changes no document data.
