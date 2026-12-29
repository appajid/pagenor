# Plug-ins

Pagenor's plug-ins are optional commands under the **Plug-ins** menu. They ship inside the app: Pagenor does not load plug-in files from other people or places. A plug-in works through the document's ordinary attributes, so a layout made with one opens, prints and exports the same without it.

## Natural Spacing (P11.95)

A justified line with few words is filled by widening its word spaces, which leaves large gaps. Natural Spacing lets the letters take a small part of that room.

Select justified text or its frame, then choose Plug-ins › Natural Spacing:

| Strength | Letter spacing (of the word space) | Letter width |
|---|---|---|
| Gentle | −3% to 12% | ±1% |
| Normal | −5% to 20% | ±2% |
| Strong | −8% to 30% | ±3% |
| Off | the paragraph style's own values | the style's own values |

- Only justified paragraphs change; left, centred and right-aligned text is left alone.
- Letter spacing opens after the word spaces reach their own maximum. Room the limits cannot fill still goes to the word spaces, so a line with two long words in a narrow column keeps a visible gap.
- Telugu and other Indic text is spaced between whole syllables, never inside one.
- A long word alone on a line stays at the left instead of being spread across the line.
- Line breaks can change, because the composer can now fit lines it could not before.
- The settings are the paragraph's Justification values, so they can be adjusted there, saved in a paragraph style and undone. Off removes them. If you have since edited those values yourself, Off leaves them as you set them.

Command: `plugin.naturalSpacing` with `{"strength": "gentle" | "normal" | "strong" | "off"}`.

## Adding a plug-in

Add a module in `crates/engine/src/plugins/`, list its commands in `plugins::specs`, and add its entries to the Plug-ins menu in `crates/ui-egui/src/menus.rs`. The usual command rules apply: check every parameter, one undo step, tests.
