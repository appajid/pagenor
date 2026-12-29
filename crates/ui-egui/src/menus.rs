//! The menu bar tree (InDesign order), UI-only commands, keyboard shortcuts and Quick Apply.

#[cfg(test)]
pub(crate) const SETTINGS_SHORTCUT: &str = if cfg!(target_os = "macos") { "Cmd+," } else { "Cmd+K" };
#[cfg(test)]
pub(crate) const EDGES_SHORTCUT: &str = if cfg!(target_os = "macos") { "Ctrl+Cmd+H" } else { "Cmd+H" };

use crate::file_dialogs::{Bound, with_path};
use serde_json::{Value, json};

use crate::{DesignApp, ScreenMode};

pub use pagenor_engine::ui_commands::UI_COMMANDS;

/// Menu bar: (menu, entries). Entries: `cmd:<id>`, `ui:<id>`, `-` separator, `>Submenu` … `<`.
pub const MENUS: &[(&str, &[&str])] = &[
    (
        "File",
        &[
            "ui:app.newDocumentDialog",
            "ui:app.newCover",
            "ui:app.openDialog",
            ">Open Recent",
            "<",
            "-",
            "cmd:file.close",
            "ui:app.save",
            "ui:app.saveDialog",
            "ui:app.saveCopyDialog",
            "cmd:file.revert",
            "-",
            "ui:app.placeDialog",
            "ui:app.placeWithOptions",
            "ui:app.contactSheet",
            "-",
            ">Export",
            "ui:app.exportPdf",
            "ui:app.exportPng",
            "ui:app.exportIdml",
            "ui:app.exportEpub",
            "ui:app.exportFixedEpub",
            "ui:app.exportInteractivePdf",
            "ui:app.exportHtml",
            "ui:app.exportPptx",
            "ui:app.exportXml",
            "ui:app.exportText",
            "cmd:snippet.export",
            "<",
            "ui:app.packageDialog",
            "ui:app.printBooklet",
            "ui:app.resizeCover",
            "-",
            "cmd:layout.documentSetup",
            #[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
            "-",
            #[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
            "ui:app.quit",
        ],
    ),
    (
        "Edit",
        &[
            "cmd:edit.undo",
            "cmd:edit.redo",
            "-",
            "cmd:edit.cut",
            "cmd:edit.copy",
            "cmd:edit.paste",
            "cmd:edit.pasteWithoutFormatting",
            "cmd:edit.pasteInto",
            "cmd:edit.pasteInPlace",
            "cmd:edit.clear",
            "-",
            "cmd:edit.duplicate",
            "ui:app.placeAndLink",
            "cmd:edit.stepAndRepeat",
            "-",
            "cmd:edit.selectAll",
            "cmd:edit.deselectAll",
            "-",
            "ui:app.findChange",
            "cmd:find.next",
            "ui:app.storyEditor",
            "-",
            ">Spelling",
            "cmd:spelling.check",
            "ui:edit.dynamicSpelling",
            "cmd:spelling.addWord",
            "ui:app.userDictionary",
            "<",
            ">Transparency Blend Space",
            "cmd:edit.transparencyBlendSpace|Document RGB|{\"space\": \"rgb\"}",
            "cmd:edit.transparencyBlendSpace|Document CMYK|{\"space\": \"cmyk\"}",
            "<",
            "ui:app.colorSettings",
            ">Interface Language",
            "ui:app.language|English|{\"lang\": \"\"}",
            "ui:app.language|Deutsch|{\"lang\": \"de\"}",
            "ui:app.language|Français|{\"lang\": \"fr\"}",
            "ui:app.language|Español|{\"lang\": \"es\"}",
            "ui:app.language|日本語|{\"lang\": \"ja\"}",
            "ui:app.language|简体中文|{\"lang\": \"zh\"}",
            "ui:app.language|العربية|{\"lang\": \"ar\"}",
            "ui:app.language|Português (Brasil)|{\"lang\": \"pt-br\"}",
            "ui:app.language|Русский|{\"lang\": \"ru\"}",
            "<",
            ">Transparency Flattener Presets",
            "ui:app.flattener|None (keep transparency)|{\"preset\": \"\"}",
            "ui:app.flattener|High Resolution|{\"preset\": \"high\"}",
            "ui:app.flattener|Medium Resolution|{\"preset\": \"medium\"}",
            "ui:app.flattener|Low Resolution|{\"preset\": \"low\"}",
            "<",
            "-",
            "ui:app.palette",
            "ui:app.keyboardShortcuts",
            "ui:app.menus",
            "ui:app.preferences",
        ],
    ),
    (
        "Layout",
        &[
            ">Pages",
            "cmd:layout.pages.insert",
            "cmd:layout.pages.move",
            "ui:app.duplicateSpread",
            "ui:app.deletePage",
            "-",
            "cmd:layout.pages.applyParent",
            "ui:app.masterPages",
            "ui:app.newMaster",
            "<",
            "cmd:layout.marginsAndColumns",
            "cmd:layout.createGuides",
            "-",
            "ui:view.firstPage",
            "ui:view.previousPage",
            "ui:view.nextPage",
            "ui:view.lastPage",
            "ui:view.nextSpread",
            "ui:view.previousSpread",
            "ui:view.goToPage",
            "ui:view.goBack",
            "ui:view.goForward",
            "-",
            "cmd:layout.section",
            "ui:app.tocDialog",
            "cmd:toc.update",
            ">Index",
            "cmd:index.addReference",
            "cmd:index.generate",
            "cmd:index.update",
            "<",
        ],
    ),
    (
        "Type",
        &[
            "ui:app.findFontDialog",
            "ui:app.fontDiscovery",
            "cmd:font.rescan",
            "-",
            "cmd:type.createOutlines",
            ">Bulleted and Numbered Lists",
            "cmd:list.define",
            "<",
            ">Type on a Path",
            "cmd:type.pathOptions",
            "cmd:type.pathOptions|Delete Type from Path|{\"delete\": true}",
            "<",
            "ui:app.tabsPanel",
            "ui:window.panel|Glyphs|{\"panel\": \"glyphs\"}",
            "cmd:type.fillWithPlaceholder",
            ">Insert Special Character",
            ">Symbols",
            "cmd:text.insert|Bullet Character|{\"text\": \"\u{2022}\", \"raw\": true}",
            "cmd:text.insert|Copyright Symbol|{\"text\": \"\u{a9}\", \"raw\": true}",
            "cmd:text.insert|Ellipsis|{\"text\": \"\u{2026}\", \"raw\": true}",
            "cmd:text.insert|Paragraph Symbol|{\"text\": \"\u{b6}\", \"raw\": true}",
            "cmd:text.insert|Registered Trademark Symbol|{\"text\": \"\u{ae}\", \"raw\": true}",
            "cmd:text.insert|Section Symbol|{\"text\": \"\u{a7}\", \"raw\": true}",
            "cmd:text.insert|Trademark Symbol|{\"text\": \"\u{2122}\", \"raw\": true}",
            "<",
            ">Markers",
            "cmd:text.insert|Current Page Number|{\"text\": \"\u{e000}\", \"raw\": true}",
            "cmd:text.insert|Next Page Number|{\"text\": \"\u{e007}\", \"raw\": true}",
            "cmd:text.insert|Previous Page Number|{\"text\": \"\u{e008}\", \"raw\": true}",
            "cmd:text.insert|Section Marker|{\"text\": \"\u{e001}\", \"raw\": true}",
            "<",
            ">Hyphens and Dashes",
            "cmd:text.insert|Em Dash|{\"text\": \"\u{2014}\", \"raw\": true}",
            "cmd:text.insert|En Dash|{\"text\": \"\u{2013}\", \"raw\": true}",
            "cmd:text.insert|Discretionary Hyphen|{\"text\": \"\u{ad}\", \"raw\": true}",
            "cmd:text.insert|Nonbreaking Hyphen|{\"text\": \"\u{2011}\", \"raw\": true}",
            "<",
            ">Quotation Marks",
            "cmd:text.insert|Double Left Quotation Marks|{\"text\": \"\u{201c}\", \"raw\": true}",
            "cmd:text.insert|Double Right Quotation Marks|{\"text\": \"\u{201d}\", \"raw\": true}",
            "cmd:text.insert|Single Left Quotation Mark|{\"text\": \"\u{2018}\", \"raw\": true}",
            "cmd:text.insert|Single Right Quotation Mark|{\"text\": \"\u{2019}\", \"raw\": true}",
            "cmd:text.insert|Straight Double Quotation Marks|{\"text\": \"\\\"\", \"raw\": true}",
            "cmd:text.insert|Straight Single Quotation Mark (Apostrophe)|{\"text\": \"'\", \"raw\": true}",
            "<",
            ">Other",
            "cmd:text.insert|Tab|{\"text\": \"\\t\", \"raw\": true}",
            "cmd:text.insert|Right Indent Tab|{\"text\": \"\u{e006}\", \"raw\": true}",
            "ui:app.insertIndentToHere",
            "cmd:text.insert|Left-to-Right Mark|{\"text\": \"\u{200e}\", \"raw\": true}",
            "cmd:text.insert|Right-to-Left Mark|{\"text\": \"\u{200f}\", \"raw\": true}",
            "<",
            "<",
            ">Insert White Space",
            "cmd:text.insert|Em Space|{\"text\": \"\u{2003}\", \"raw\": true}",
            "cmd:text.insert|En Space|{\"text\": \"\u{2002}\", \"raw\": true}",
            "cmd:text.insert|Nonbreaking Space|{\"text\": \"\u{a0}\", \"raw\": true}",
            "cmd:text.insert|Hair Space|{\"text\": \"\u{200a}\", \"raw\": true}",
            "cmd:text.insert|Sixth Space|{\"text\": \"\u{2006}\", \"raw\": true}",
            "cmd:text.insert|Thin Space|{\"text\": \"\u{2009}\", \"raw\": true}",
            "cmd:text.insert|Quarter Space|{\"text\": \"\u{2005}\", \"raw\": true}",
            "cmd:text.insert|Third Space|{\"text\": \"\u{2004}\", \"raw\": true}",
            "cmd:text.insert|Punctuation Space|{\"text\": \"\u{2008}\", \"raw\": true}",
            "cmd:text.insert|Figure Space|{\"text\": \"\u{2007}\", \"raw\": true}",
            "cmd:text.insert|Flush Space|{\"text\": \"\u{2001}\", \"raw\": true}",
            "<",
            ">Insert Break Character",
            "cmd:text.insert|Column Break|{\"text\": \"\u{e002}\", \"raw\": true}",
            "cmd:text.insert|Frame Break|{\"text\": \"\u{e003}\", \"raw\": true}",
            "cmd:text.insert|Page Break|{\"text\": \"\u{e004}\", \"raw\": true}",
            "cmd:text.insert|Odd Page Break|{\"text\": \"\u{e011}\", \"raw\": true}",
            "cmd:text.insert|Even Page Break|{\"text\": \"\u{e012}\", \"raw\": true}",
            "cmd:text.insert|Paragraph Return|{\"text\": \"\\n\", \"raw\": true}",
            "cmd:text.insert|Forced Line Break|{\"text\": \"\u{2028}\", \"raw\": true}",
            "<",
            "-",
            ">Change Case",
            "cmd:type.changeCase|UPPERCASE|{\"case\": \"upper\"}",
            "cmd:type.changeCase|lowercase|{\"case\": \"lower\"}",
            "cmd:type.changeCase|Title Case|{\"case\": \"title\"}",
            "cmd:type.changeCase|Sentence case|{\"case\": \"sentence\"}",
            "<",
            "-",
            "cmd:type.alignLeft",
            "cmd:type.alignCenter",
            "cmd:type.alignRight",
            "cmd:type.justify",
            "ui:app.paragraphRulesDialog",
            "ui:app.justificationDialog",
            "ui:app.paragraphBordersDialog",
            "ui:app.spanColumnsDialog",
            "ui:app.keepOptionsDialog",
            "ui:app.bulletsNumberingDialog",
            "-",
            "cmd:type.bold",
            "cmd:type.italic",
            "cmd:type.underline",
            "cmd:type.allCaps",
            "-",
            "cmd:type.sizeUp",
            "cmd:type.sizeDown",
            "-",
            "ui:view.hiddenCharacters",
            "-",
            ">Hyperlinks & Cross-References",
            "cmd:hyperlink.create",
            "cmd:anchor.create",
            "-",
            "ui:app.insertXrefDialog",
            "cmd:xref.defineFormat",
            "<",
            ">Text Variables",
            "cmd:variables.define",
            "cmd:variables.insert",
            "<",
            "-",
            "cmd:footnote.insert",
            "cmd:endnote.insert",
            "cmd:math.insert",
            ">Story Direction",
            "cmd:type.storyDirection|Horizontal|{\"vertical\": false}",
            "cmd:type.storyDirection|Vertical|{\"vertical\": true}",
            "<",
            "cmd:type.tateChuYoko",
            "ui:app.rubyDialog",
            "cmd:type.kenten",
            ">Track Changes",
            "cmd:changes.track",
            "cmd:changes.acceptAll",
            "cmd:changes.rejectAll",
            "<",
            "ui:app.footnoteOptionsDialog",
            "cmd:footnote.goToReference",
        ],
    ),
    (
        "Object",
        &[
            ">Transform",
            "cmd:transform.move",
            "cmd:transform.scale",
            "cmd:transform.rotate",
            "cmd:transform.shear",
            "-",
            "cmd:transform.flip",
            "-",
            "cmd:transform.clear",
            "<",
            ">Transform Again",
            "cmd:transform.again",
            "cmd:transform.again|Transform Again Individually|{\"individually\": true}",
            "cmd:transform.again|Transform Sequence Again|{\"sequence\": true}",
            "cmd:transform.again|Transform Sequence Again Individually|{\"sequence\": true, \"individually\": true}",
            "<",
            ">Paths",
            "cmd:object.makeCompoundPath",
            "cmd:object.releaseCompoundPath",
            "<",
            ">Pathfinder",
            "cmd:object.pathfinder|Add|{\"op\": \"add\"}",
            "cmd:object.pathfinder|Subtract|{\"op\": \"subtract\"}",
            "cmd:object.pathfinder|Intersect|{\"op\": \"intersect\"}",
            "cmd:object.pathfinder|Exclude Overlap|{\"op\": \"exclude\"}",
            "cmd:object.pathfinder|Minus Back|{\"op\": \"minusBack\"}",
            "<",
            ">Arrange",
            "cmd:object.bringToFront",
            "cmd:object.bringForward",
            "cmd:object.sendBackward",
            "cmd:object.sendToBack",
            "<",
            "-",
            "cmd:object.group",
            "cmd:object.ungroup",
            "cmd:object.lock",
            "cmd:object.unlockAll",
            "cmd:object.hide",
            "cmd:object.showAll",
            "-",
            "cmd:object.textFrameOptions",
            "ui:app.layerOptions",
            "cmd:object.exportOptions",
            "cmd:object.primaryTextFrame",
            "cmd:object.cornerOptions",
            "-",
            ">Effects",
            "ui:effects.dialog|Transparency…|{\"page\": \"transparency\"}",
            "cmd:object.dropShadow",
            "cmd:object.innerShadow",
            "cmd:object.outerGlow",
            "cmd:object.innerGlow",
            "cmd:object.bevel",
            "cmd:object.satin",
            "cmd:object.feather",
            "cmd:object.directionalFeather",
            "<",
            ">Select",
            "cmd:select.firstAbove",
            "cmd:select.nextAbove",
            "cmd:select.nextBelow",
            "cmd:select.lastBelow",
            "-",
            "cmd:select.container",
            "cmd:select.content",
            "-",
            "cmd:select.previousInGroup",
            "cmd:select.nextInGroup",
            "<",
            ">Convert Shape",
            "cmd:object.convertShape|Rectangle|{\"to\": \"rectangle\"}",
            "cmd:object.convertShape|Rounded Rectangle|{\"to\": \"roundedRectangle\"}",
            "cmd:object.convertShape|Beveled Rectangle|{\"to\": \"beveledRectangle\"}",
            "cmd:object.convertShape|Inverse Rounded Rectangle|{\"to\": \"inverseRoundedRectangle\"}",
            "cmd:object.convertShape|Ellipse|{\"to\": \"ellipse\"}",
            "cmd:object.convertShape|Triangle|{\"to\": \"triangle\"}",
            "cmd:object.convertShape|Polygon|{\"to\": \"polygon\"}",
            "cmd:object.convertShape|Line|{\"to\": \"line\"}",
            "cmd:object.convertShape|Orthogonal Line|{\"to\": \"orthogonalLine\"}",
            "-",
            "cmd:object.convertShape|Open Path|{\"to\": \"openPath\"}",
            "cmd:object.convertShape|Closed Path|{\"to\": \"closedPath\"}",
            "<",
            "ui:app.qrCode",
            ">Clipping Path",
            "cmd:object.clippingPathOptions|None|{\"type\": \"none\"}",
            "cmd:object.clippingPath|Alpha Channel|{\"type\": \"alpha\"}",
            "cmd:object.clippingPath|Detect Edges|{\"type\": \"edges\"}",
            "<",
            ">Captions",
            "cmd:object.caption",
            "cmd:object.caption|Generate Live Caption|{\"live\": true}",
            "<",
            ">Anchored Object",
            "cmd:anchored.options",
            "cmd:anchored.release",
            "<",
            ">Fitting",
            "cmd:object.fit|Fill Frame Proportionally|{\"mode\":\"fillProportionally\"}",
            "cmd:object.fit|Fit Content Proportionally|{\"mode\":\"fitProportionally\"}",
            "cmd:object.fit|Fit Frame to Content|{\"mode\":\"fitFrameToContent\"}",
            "cmd:object.fit|Fit Content to Frame|{\"mode\":\"fitContentToFrame\"}",
            "cmd:object.fit|Center Content|{\"mode\":\"centerContent\"}",
            "-",
            "ui:app.fittingOptions",
            "<",
            ">Content",
            "cmd:object.content|Graphic|{\"type\":\"graphic\"}",
            "cmd:object.content|Text|{\"type\":\"text\"}",
            "cmd:object.content|Unassigned|{\"type\":\"unassigned\"}",
            "<",
        ],
    ),
    (
        "Table",
        &[
            "ui:app.insertTableDialog",
            "cmd:table.convertFromText",
            "cmd:table.convertToText",
            "-",
            ">Insert",
            "cmd:table.insertRowAbove",
            "cmd:table.insertRowBelow",
            "cmd:table.insertColumnLeft",
            "cmd:table.insertColumnRight",
            "<",
            ">Delete",
            "cmd:table.deleteRow",
            "cmd:table.deleteColumn",
            "cmd:table.delete",
            "<",
            ">Select",
            "cmd:table.selectRow",
            "cmd:table.selectColumn",
            "cmd:table.selectTable",
            "<",
            "-",
            ">Table Options",
            "ui:app.alternatingFillsDialog",
            "<",
            ">Cell Options",
            "ui:app.cellOptionsDialog",
            "<",
            "cmd:table.merge",
            "cmd:table.unmerge",
            ">Convert Cell Type",
            "ui:app.graphicCell|Convert Cell to Graphic Cell…",
            "cmd:table.textCell",
            "<",
            ">Convert Rows",
            "cmd:table.convertRowsToHeader",
            "cmd:table.convertRowsToBody",
            "cmd:table.convertRowsToFooter",
            "<",
            "cmd:table.splitHorizontally",
            "cmd:table.splitVertically",
            "cmd:table.distributeColumns",
            "cmd:table.distributeRows",
            "-",
            "ui:app.tablePanel",
        ],
    ),
    (
        "View",
        &[
            "ui:view.overprintPreview",
            ">Proof Setup",
            "ui:view.proofSetup|Working CMYK|{\"target\": \"workingCmyk\"}",
            "ui:view.proofSetup|Internet Standard RGB (sRGB)|{\"target\": \"srgb\"}",
            "ui:view.proofSetup|Legacy Macintosh RGB|{\"target\": \"legacyMacRgb\"}",
            "ui:view.proofSetup|Monitor RGB|{\"target\": \"monitorRgb\"}",
            "ui:view.proofSetup|Color Blindness – Protanopia|{\"target\": \"protanopia\"}",
            "ui:view.proofSetup|Color Blindness – Deuteranopia|{\"target\": \"deuteranopia\"}",
            "-",
            "ui:view.proofSetup|Simulate Paper Color|{\"simulatePaper\": \"toggle\"}",
            "<",
            "ui:view.proofColors",
            ">Separations Preview",
            "ui:view.separations|Off|{\"plate\": null, \"inkLimit\": null}",
            "ui:view.separations|Cyan|{\"plate\": \"cyan\"}",
            "ui:view.separations|Magenta|{\"plate\": \"magenta\"}",
            "ui:view.separations|Yellow|{\"plate\": \"yellow\"}",
            "ui:view.separations|Black|{\"plate\": \"black\"}",
            "ui:view.separations|Ink Limit 300%|{\"inkLimit\": 300}",
            "<",
            "ui:view.flattenerPreview",
            "-",
            "ui:view.zoomIn",
            "ui:view.zoomOut",
            "ui:view.fitPage",
            "ui:view.fitSelection",
            "ui:view.fitSpread",
            "ui:view.actualSize",
            "ui:view.entirePasteboard",
            "-",
            ">Rotate Spread",
            "ui:view.rotateSpread|90° CW|{\"angle\": 90}",
            "ui:view.rotateSpread|90° CCW|{\"angle\": -90}",
            "ui:view.rotateSpread|180°|{\"angle\": 180}",
            "ui:view.rotateSpread|Clear Rotation|{\"angle\": 0}",
            "<",
            "-",
            ">Screen Mode",
            "ui:view.screenMode|Normal|{\"mode\": \"normal\"}",
            "ui:view.screenMode|Preview|{\"mode\": \"preview\"}",
            "ui:view.screenMode|Bleed|{\"mode\": \"bleed\"}",
            "ui:view.screenMode|Slug|{\"mode\": \"slug\"}",
            "ui:view.screenMode|Presentation|{\"mode\": \"presentation\"}",
            "<",
            ">Display Performance",
            "ui:view.fastDisplay",
            "ui:view.typicalDisplay",
            "ui:view.highQualityDisplay",
            "<",
            "-",
            "ui:view.rulers",
            "-",
            ">Extras",
            "ui:view.frameEdges",
            "ui:view.textThreads",
            "<",
            ">Grids & Guides",
            "ui:view.guides",
            "ui:view.snapToGuides",
            "ui:view.snapToDocumentGrid",
            "ui:view.smartGuides",
            "ui:view.baselineGrid",
            "ui:view.documentGrid",
            "-",
            "ui:app.deleteAllGuides",
            "<",
            "-",
            ">Structure",
            "ui:view.taggedFrames",
            "ui:view.tagMarkers",
            "<",
        ],
    ),
    (
        "Plug-ins",
        &[
            ">Natural Spacing",
            "cmd:plugin.naturalSpacing|Gentle|{\"strength\": \"gentle\"}",
            "cmd:plugin.naturalSpacing|Normal|{\"strength\": \"normal\"}",
            "cmd:plugin.naturalSpacing|Strong|{\"strength\": \"strong\"}",
            "-",
            "cmd:plugin.naturalSpacing|Off|{\"strength\": \"off\"}",
            "<",
        ],
    ),
    (
        "Window",
        &[
            "ui:window.ai",
            "-",
            ">Arrange",
            "ui:window.newWindow",
            "ui:window.split",
            "<",
            "-",
            "ui:window.hidePanels",
            "ui:window.hidePanelsExceptTools",
            "ui:window.nextDocument",
            "ui:window.previousDocument",
            "-",
            "ui:window.controlBar",
            "ui:window.controlBarDock",
            "ui:window.taskBar",
            "ui:window.toolsDoubleColumn",
            "ui:window.panelsDoubleColumn",
            "-",
            "ui:window.panel",
            "-",
            ">Type & Tables",
            "ui:app.tabsPanel",
            "ui:window.panel|Conditional Text|{\"panel\": \"conditions\"}",
            "ui:window.panel|Notes|{\"panel\": \"notes\"}",
            "ui:window.panel|Glyphs|{\"panel\": \"glyphs\"}",
            "<",
            ">Interactive",
            "ui:window.panel|Hyperlinks|{\"panel\": \"hyperlinks\"}",
            "ui:window.panel|Bookmarks|{\"panel\": \"bookmarks\"}",
            "ui:window.panel|Articles|{\"panel\": \"articles\"}",
            "ui:window.panel|Object States|{\"panel\": \"states\"}",
            "ui:window.panel|Buttons and Forms|{\"panel\": \"buttons\"}",
            "ui:window.panel|Media|{\"panel\": \"media\"}",
            "ui:window.panel|Page Transitions|{\"panel\": \"transitions\"}",
            "ui:window.panel|Track Changes|{\"panel\": \"trackChanges\"}",
            "ui:window.panel|Scripts|{\"panel\": \"scripts\"}",
            "ui:window.panel|Liquid Layout|{\"panel\": \"liquid\"}",
            "ui:window.panel|Tags|{\"panel\": \"tags\"}",
            "ui:window.panel|Book|{\"panel\": \"book\"}",
            "<",
            ">Utilities",
            "ui:window.panel|Data Merge|{\"panel\":\"dataMerge\"}",
            "<",
            ">Output",
            "ui:window.panel|Attributes|{\"panel\": \"attributes\"}",
            "ui:window.panel.activate|Preflight|{\"panel\": \"preflight\"}",
            "<",
            "-",
            "ui:window.brightness",
            "ui:window.nextAppearanceMode",
        ],
    ),
    ("Help", &["ui:help.github", "ui:help.issues", "-", "cmd:file.newSample", "-", "ui:help.about"]),
];

/// The Typography preset's available panels in the order observed in InDesign's workspace.
/// CC Libraries and the separate Story panel have no corresponding Pagenor panel.
pub const TYPOGRAPHY_GROUPS: &[&[&str]] = &[
    &["pages", "layers", "swatches"],
    &["glyphs", "textWrap"],
    &["stroke", "gradient"],
    &["hyperlinks", "effects"],
    &["paragraph", "paragraphStyles"],
    &["character", "characterStyles"],
];

pub fn ui_label(id: &str) -> Option<(&'static str, Option<&'static str>)> {
    UI_COMMANDS.iter().find(|c| c.0 == id).map(|c| (c.1, c.2))
}

/// Type › Tabs: float the Tabs panel (placed above the selected text frame) or close it.
fn toggle_tabs_panel(app: &mut DesignApp) {
    let visible =
        app.ui.docking.as_ref().map_or_else(|| app.ui.floating.iter().any(|(id, _)| id == "tabs"), |layout| layout.contains(&"tabs".to_owned()));
    if visible {
        if app.ui.docking.is_some() {
            if let Some(Err(error)) = crate::panel_docking::command(app, "window.panel.close", &json!({"panel":"tabs"})) {
                app.status(error);
            }
        } else {
            crate::dock::dock_panel(app, "tabs");
        }
    } else {
        let at = app.canvas_rect.map_or(egui::pos2(300.0, 140.0), |r| r.min + egui::vec2(80.0, 60.0));
        crate::dock::float_panel(app, "tabs", at);
        app.ui.tabs_panel.snap_request = 2;
    }
}

/// Run a UI command; `None` if `id` isn't one.
pub fn run_ui(app: &mut DesignApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    if matches!(id, "window.minimize" | "window.maximize" | "window.close" | "window.drag" | "window.resize") && !app.custom_titlebar {
        return Some(Err("custom window controls are not available in this host".into()));
    }

    if matches!(
        id,
        "window.ai"
            | "window.ai.layout"
            | "ai.chat.send"
            | "ai.proofreadSelection"
            | "ai.task.inspect"
            | "ai.task.stop"
            | "ai.settings.get"
            | "ai.settings.save"
            | "ai.auth.login"
            | "ai.auth.logout"
            | "ai.auth.usage"
            | "ai.models"
            | "ai.connection.test"
            | "ai.report.export"
            | "ai.suggestion.show"
    ) {
        return Some(crate::ai::command(app, id, p));
    }

    if let Some(result) = crate::panel_docking::command(app, id, p) {
        return Some(result);
    }
    let rect = app.canvas_rect;
    let flag = |b: &mut bool| {
        *b = !*b;
        Ok(json!(*b))
    };
    Some(match id {
        "app.insertIndentToHere" => app.run("text.insert", json!({"text": pagenor_doc::story::INDENT_HERE.to_string(), "raw": true})),
        "app.selectPages" => crate::panels::pages::select_pages(app, p),
        "app.masterPages" => app.run("window.panel", json!({"panel":"pages"})),
        "app.newMaster" | "app.masterSettings" | "app.masterText" => crate::dialogs::open_master_dialog(app, id, p),
        "app.editMaster" => {
            let index = p.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
            crate::canvas::go_to_master(app, index, p.get("page").and_then(Value::as_u64).map(|n| n as usize)).map(|_| Value::Null)
        }

        "window.minimize" => app.queue_window_command(egui::ViewportCommand::Minimized(true)).map(|_| Value::Null),
        "window.maximize" => {
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(!app.window_maximized);
            app.queue_window_command(egui::ViewportCommand::Maximized(on)).map(|_| json!(on))
        }
        "window.close" => {
            #[cfg(not(target_arch = "wasm32"))]
            {
                app.request_quit()
            }
            #[cfg(target_arch = "wasm32")]
            {
                Err("window close is not available in the browser".into())
            }
        }
        "window.drag" => app.queue_window_command(egui::ViewportCommand::StartDrag).map(|_| Value::Null),
        "window.resize" => {
            let edge = match p.get("edge").and_then(Value::as_str) {
                Some("north") => egui::ResizeDirection::North,
                Some("south") => egui::ResizeDirection::South,
                Some("east") => egui::ResizeDirection::East,
                Some("west") => egui::ResizeDirection::West,
                Some("northEast") => egui::ResizeDirection::NorthEast,
                Some("southEast") => egui::ResizeDirection::SouthEast,
                Some("northWest") => egui::ResizeDirection::NorthWest,
                Some("southWest") => egui::ResizeDirection::SouthWest,
                _ => return Some(Err("invalid window resize edge".into())),
            };
            app.queue_window_command(egui::ViewportCommand::BeginResize(edge)).map(|_| Value::Null)
        }
        #[cfg(not(target_arch = "wasm32"))]
        "app.quit" => app.request_quit(),
        "app.newDocumentDialog" => {
            let mut d = crate::dialogs::Dialog::new("newDocument", json!({}));
            crate::new_document::use_print_units(app, &mut d);
            app.ui.dialog = Some(d);
            Ok(Value::Null)
        }
        "app.openDialog" => app.pick_and_open("open"),
        "app.home" => {
            app.sync_recent_documents();
            app.ui.home = true;
            Ok(Value::Null)
        }
        "app.recentDocuments" => Ok(json!(app.ui.recent_documents.rows(&app.session))),
        "app.openRecentDocument" => app.open_recent_document(p),
        "app.placeDialog" => app.pick_and_open("place"),
        "app.placeWithOptions" => {
            app.ask_open("place", Bound::Document, |app, path| {
                let l = path.to_ascii_lowercase();
                if !(l.ends_with(".docx") || l.ends_with(".rtf") || l.ends_with(".md") || l.ends_with(".markdown")) {
                    return app.open_file("file.place", json!({"path":path}));
                }
                let info = app.run("place.styles", json!({"path":path}))?;
                app.ui.dialog = Some(crate::dialogs::Dialog::new("importOptions", json!({"path":path, "styles":info["paragraph"], "charStyles":info["character"], "conflicts":info["conflicts"], "styleConflicts":"useExisting", "removeStyles":false,"map":{}})));
                Ok(Value::Null)
            })
        }

        "app.save" | "app.saveDialog" if app.services.download.is_some() => download_document(app),
        "app.save" => {
            if app.session.active().is_some_and(|d| d.path.is_some()) {
                return Some(app.run("file.save", json!({})));
            }
            return run_ui(app, "app.saveDialog", p);
        }
        "app.saveDialog" => {
            let name = app.session.active().map(|d| format!("{}.{}", d.doc.title, pagenor_doc::file_type::EXTENSION)).ok_or("no document");
            match name { Ok(name) => app.ask_save(&name, Bound::Document, |app, path| app.run("file.saveAs", json!({"path":path}))), Err(e) => Err(e.into()) }
        }
        "app.saveCopyDialog" => {
            let name = app.session.active().map(|d| format!("{} copy.{}", d.doc.title, pagenor_doc::file_type::EXTENSION)).ok_or("no document");
            match name { Ok(name) => app.ask_save(&name, Bound::Document, |app, path| app.run("file.saveACopy", json!({"path":path}))), Err(e) => Err(e.into()) }
        }
        "app.exportPng" => export_png(app, p),
        "app.exportIdml" => export_idml(app, p),
        "app.exportEpub" => {
            let mut q = if p.is_object() { p.clone() } else { json!({}) };
            q["cover"] = json!(true);
            export_bytes(app, &q, "epub", "file.exportEpub")
        }
        "app.exportInteractivePdf" => {
            let mut q = if p.is_object() { p.clone() } else { json!({}) };
            for (k, v) in [("pageLayout", json!("single")), ("view", json!("fitPage")), ("bookmarksPanel", json!(true)), ("media", json!(true))] {
                q.as_object_mut().map(|o| o.entry(k).or_insert(v));
            }
            export_pdf(app, &q)
        }
        "app.exportFixedEpub" => export_bytes(app, p, "epub", "file.exportFixedEpub"),
        "app.exportHtml" => export_bytes(app, p, "html", "file.exportHtml"),
        "app.exportPptx" => {
            if p.as_object().is_some_and(serde_json::Map::is_empty) {
                if app.session.active().is_none() {
                    return Some(Err("no document".into()));
                }
                app.ui.dialog = Some(crate::dialogs::Dialog::new("exportPptx", json!({})));
                Ok(Value::Null)
            } else {
                export_bytes(app, p, "pptx", "file.exportPptx")
            }
        }
        "app.exportXml" => export_bytes(app, p, "xml", "file.exportXml"),
        "app.printBooklet" => export_bytes(app, p, "pdf", "file.printBooklet"),
        "app.menus" => {
            app.ui.dialog = Some(crate::dialogs::Dialog::new("menus", json!({"query": ""})));
            Ok(Value::Null)
        }
        "app.cellOptionsDialog" => crate::dialogs::open_cell_options(app),
        "app.alternatingFillsDialog" => crate::dialogs::alternating_fills::open(app),
        "window.hideMenuItem" => {
            let Some(item) = p.get("item").and_then(Value::as_str) else { return Some(Err("missing item".into())) };
            let hide = p.get("hidden").and_then(Value::as_bool).unwrap_or(true);
            app.ui.hidden_menu_items.retain(|x| x != item);
            if hide {
                app.ui.hidden_menu_items.push(item.to_string());
            }
            app.ui.show_full_menus = false;
            Ok(Value::Null)
        }
        "app.placeAndLink" => {
            let target = app.session.active().and_then(|d| {
                let id = *d.selection.items.first()?;
                let it = d.doc.item(id)?;
                let loc = d.doc.find(id)?;
                Some((it.text_frame()?.story, it.bounds(), loc.spread))
            });
            let Some((sid, b, sr)) = target else { return Some(Err("select a text frame".into())) };
            Ok(app
                .run("story.placeAndLink", json!({"story": sid.0, "rect": [b.x0 + 24.0, b.y0 + 24.0, b.x1 + 24.0, b.y1 + 24.0], "spread": sr}))
                .unwrap_or(Value::Null))
        }
        "app.fittingOptions" => {
            let opts = app.session.active().and_then(|d| d.selection.items.first().and_then(|id| d.doc.item(*id))).and_then(|it| {
                if let Some(g) = it.graphic() {
                    Some((g.auto_fit != pagenor_doc::Fitting::None, g.auto_fit, g.fit_align, g.crop))
                } else if matches!(it.content, pagenor_doc::Content::Unassigned) {
                    let f = it.empty_fitting.unwrap_or_default();
                    Some((f.auto_fit, f.fitting, f.align, f.crop))
                } else {
                    None
                }
            });
            let Some((auto_fit, fitting, align, crop)) = opts else { return Some(Err("select a graphic frame or an empty frame".into())) };
            let fitting = serde_json::to_value(fitting).unwrap_or(json!("none"));
            let unit = app.session.active().map_or(pagenor_geom::Unit::Picas, |st| st.doc.settings.horizontal_units);
            let c = |v: f64| json!(pagenor_geom::format_measure(v, unit));
            let mut dialog = crate::dialogs::Dialog::new(
                "fittingOptions",
                json!({"document": app.session.active().map(|st|st.uid),"selection":app.session.active().and_then(|st|serde_json::to_value(&st.selection).ok()),"autoFit": auto_fit, "fitting": fitting, "align": align,
                    "cropTop": c(crop[0]), "cropLeft": c(crop[1]), "cropBottom": c(crop[2]), "cropRight": c(crop[3])}),
            );
            dialog.unit = unit;
            app.ui.dialog = Some(dialog);
            Ok(Value::Null)
        }
        "app.userDictionary" => {
            app.ui.dialog = Some(crate::dialogs::Dialog::new("userDictionary", json!({"word": ""})));
            Ok(Value::Null)
        }
        "app.qrCode" => {
            app.ui.dialog = Some(crate::dialogs::Dialog::new("qrCode", json!({})));
            Ok(Value::Null)
        }
        "app.exportText" => export_bytes(app, p, "rtf", "file.exportText"),
        "app.packageDialog" => {
            let name = app.session.active().map(|d| format!("{} Folder", d.doc.title)).unwrap_or_default();
            app.ask_save(&name, Bound::Document, |app, dir| {
                let result = app.run("file.package", json!({"dir":dir}))?;
                app.status(format!("Packaged {} files into {}", result["files"].as_array().map_or(0, Vec::len), result["dir"].as_str().unwrap_or("")));
                Ok(result)
            })
        }
        "app.language" => {
            let v = p.get("lang").and_then(Value::as_str).unwrap_or("");
            if !crate::i18n::LANGUAGES.iter().any(|(c, _)| *c == v) {
                return Some(Err(format!("unknown language `{v}`")));
            }
            app.ui.language = v.to_string();
            Ok(json!(v))
        }
        "app.flattener" => {
            let v = p.get("preset").and_then(Value::as_str).unwrap_or("");
            if !["", "high", "medium", "low"].contains(&v) {
                return Some(Err(format!("unknown preset `{v}`")));
            }
            app.ui.flattener = v.to_string();
            Ok(json!(v))
        }
        "app.graphicCell" => app.ask_open("place", Bound::Document, |app, path| app.run("table.placeGraphic", json!({"path":path}))),
        "effects.dialog" => {
            crate::effects_dialog::open(app, p.get("page").and_then(Value::as_str).unwrap_or("transparency"));
            Ok(Value::Null)
        }
        "app.loadSwatches" => {
            #[cfg(not(target_arch = "wasm32"))]
            if app.services.open_async.is_none() { return Some(app.ask_open("swatches", Bound::Document, |app, path| app.run("swatch.load", json!({"path":path})))); }
            let request = app.import_request("swatches");
            if let Some(open) = app.services.open_async.as_mut() {
                open(request);
            }
            Ok(Value::Null)
        }
        "app.saveSwatches" => {
            let Some(path) = p.get("path").and_then(Value::as_str).map(str::to_owned) else {
                let params = p.clone();
                return Some(app.ask_save("Swatches.ase", Bound::Document, move |app, path| app.run("app.saveSwatches", with_path(&params, "path", path))));
            };
            let r = match app.run("swatch.save", json!({})) {
                Ok(r) => r,
                Err(e) => return Some(Err(e)),
            };
            let bytes = pagenor_engine::cmd::base64_decode(r["base64"].as_str().unwrap_or_default());
            match app.services.write.as_mut() {
                Some(w) => w(&path, &bytes).map(|_| json!({"path": path, "bytes": bytes.len()})),
                None => Err("no writer".into()),
            }
        }
        "app.storyEditor" => {
            let sid = p.get("story").and_then(Value::as_u64).map(pagenor_doc::StoryId).or_else(|| {
                let st = app.session.active()?;
                st.selection.text.map(|t| t.story).or_else(|| st.selection.items.iter().find_map(|i| st.doc.item(*i)?.text_frame().map(|t| t.story)))
            });
            match sid {
                Some(s) => {
                    app.story_editor = if app.story_editor == Some(s) { None } else { Some(s) };
                    Ok(Value::Null)
                }
                None => Err("select a text frame or place the cursor in text".into()),
            }
        }
        "app.findChange" => {
            app.ui.dialog = Some(crate::dialogs::Dialog::new("findChange", json!({})));
            Ok(Value::Null)
        }
        "app.insertTableDialog" => {
            if app.session.active().is_none_or(|d| d.selection.text.is_none()) {
                return Some(Err("place the insertion point in a text frame to create a table".into()));
            }
            app.ui.dialog = Some(crate::dialogs::Dialog::new("insertTable", p.clone()));
            Ok(Value::Null)
        }
        "app.rubyDialog" => {
            let Some(st) = app.session.active() else { return Some(Err("no document open".into())) };
            let staged_eof = st.selection.text.is_some_and(|t| {
                t.cell.is_none()
                    && t.is_caret()
                    && st.doc.story(t.story).is_some_and(|story| {
                        t.focus == story.len()
                            && story.text.ends_with('\n')
                            && story.paras.last().is_some_and(|pf| !pf.chars.is_empty() || pf.eof_inherited_chars.is_some())
                    })
            });
            let cur = if staged_eof {
                match app.session.execute("type.selectionAttrs", &json!({})) {
                    Ok(attrs) => attrs["chars"]["ruby"].as_str().map(str::to_owned),
                    Err(e) => return Some(Err(e.to_string())),
                }
            } else {
                st.selection.text.and_then(|t| {
                    let story = st.doc.text_story(t.story, t.cell)?;
                    let at = if t.range().is_empty() { t.range().start } else { t.range().start + 1 };
                    story.char_format_at(at).over.ruby.clone()
                })
            };
            app.ui.dialog = Some(crate::dialogs::Dialog::new("ruby", json!({"text": cur.unwrap_or_default()})));
            Ok(Value::Null)
        }
        "app.justificationDialog" => {
            let Some(a) = app.session.execute("type.selectionAttrs", &json!({"mixed": true})).ok().filter(|a| !a.is_null()) else {
                return Some(Err("select text or a text frame".into()));
            };
            let mixed: Vec<&str> = a["paraMixed"].as_array().map(|m| m.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            let current: serde_json::Map<String, Value> = crate::dialogs::JUSTIFY_ATTRS
                .iter()
                .map(|k| (k.to_string(), if mixed.contains(k) { Value::Null } else { a["para"][*k].clone() }))
                .collect();
            let st = match app.session.doc() {
                Ok(st) => st,
                Err(e) => return Some(Err(e.to_string())),
            };
            let selection = match serde_json::to_value(&st.selection) {
                Ok(v) => v,
                Err(e) => return Some(Err(e.to_string())),
            };
            app.ui.dialog =
                Some(crate::dialogs::Dialog::new("justification", json!({"current": current, "document": st.uid, "selection": selection})));
            Ok(Value::Null)
        }
        "app.paragraphRulesDialog" => {
            let Some(a) = crate::panels::text_attrs(app) else { return Some(Err("select text or a text frame".into())) };
            let st = app.session.doc().map_err(|e| e.to_string());
            match st {
                Err(e) => Err(e),
                Ok(st) => {
                    let rule = if p.get("rule").and_then(Value::as_str) == Some("ruleBelow") { "ruleBelow" } else { "ruleAbove" };
                    let selection = serde_json::to_value(&st.selection).map_err(|e| e.to_string());
                    match selection {
                        Err(e) => Err(e),
                        Ok(selection) => {
                            app.ui.dialog = Some(crate::dialogs::Dialog::new(
                                "paragraphRules",
                                json!({"rule":rule,"current":a["para"],"document":st.uid,"selection":selection}),
                            ));
                            Ok(Value::Null)
                        }
                    }
                }
            }
        }
        "app.paragraphBordersDialog" | "app.spanColumnsDialog" | "app.bulletsNumberingDialog" | "app.keepOptionsDialog" => {
            let Some(a) = crate::panels::text_attrs(app) else { return Some(Err("select text or a text frame".into())) };
            let section = match id {
                "app.spanColumnsDialog" => "span",
                "app.keepOptionsDialog" => "keep",
                "app.bulletsNumberingDialog" => "bullets",
                _ if p.get("tab").and_then(Value::as_str) == Some("shading") => "shading",
                _ => "border",
            };
            let fields = json!({
                "section": section,
                "current": a["para"],
                "family": a["chars"]["fontFamily"],
                "style": a["chars"]["fontStyle"],
            });
            let mut fields=fields;
            if id=="app.keepOptionsDialog"&&let Some(st)=app.session.active(){fields["document"]=json!(st.uid);fields["selection"]=match serde_json::to_value(&st.selection){Ok(value)=>value,Err(error)=>return Some(Err(error.to_string()))};}
            app.ui.dialog = Some(crate::dialogs::Dialog::new("paragraphLocal", fields));
            Ok(Value::Null)
        }
        "app.footnoteOptionsDialog" => {
            let Some(st) = app.session.active() else { return Some(Err("no document open".into())) };
            let o = serde_json::to_value(&st.doc.footnote_options).unwrap_or_default();
            app.ui.dialog = Some(crate::dialogs::Dialog::new("footnoteOptions", o));
            Ok(Value::Null)
        }
        "app.fontDiscovery" => match app.run("font.diagnostics", json!({})) {
            Ok(report) => {
                app.ui.dialog = Some(crate::dialogs::Dialog::new("fontDiscovery", report.clone()));
                Ok(report)
            }
            Err(e) => Err(e),
        },
        "app.findFontDialog" => {
            if app.session.active().is_none() {
                return Some(Err("no document open".into()));
            }
            app.ui.dialog = Some(crate::dialogs::Dialog::new("findFont", json!({})));
            Ok(Value::Null)
        }
        "app.insertXrefDialog" => {
            if app.session.active().is_none_or(|d| d.selection.text.is_none()) {
                return Some(Err("place the insertion point in text to insert a cross-reference".into()));
            }
            app.ui.dialog = Some(crate::dialogs::Dialog::new("insertXref", json!({})));
            Ok(Value::Null)
        }
        "app.deleteAllGuides" => {
            let Some(st) = app.session.active() else { return Some(Err("no document open".into())) };
            let page = crate::canvas::current_page(app).unwrap_or(0);
            let spread = crate::canvas::current_spread(app).map(|r| json!(r)).unwrap_or_else(|| json!(st.doc.page_loc(page).map_or(0, |l| l.0)));
            return Some(app.run("guide.deleteAll", json!({"spread": spread})));
        }
        "app.deletePage" | "app.duplicateSpread" => {
            let Some(st) = app.session.active() else { return Some(Err("no document open".into())) };
            let page=crate::canvas::current_page(app).unwrap_or(0);let doc=st.doc.clone();
            let pages=crate::panels::pages::selected_pages(app,&doc).filter(|p|!p.is_empty()).unwrap_or_else(||vec![page]);
            let r=if id=="app.deletePage"{crate::dialogs::delete_pages(app,pages)}else{
                let spreads:Vec<_>=pages.into_iter().filter_map(|i|doc.page_loc(i).map(|l|l.0)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
                app.run("layout.pages.duplicateSpread",json!({"spreads":spreads}))
            };
            return Some(r);
        }
        "app.tablePanel" => {
            app.ui.open_panel = if app.ui.open_panel.as_deref() == Some("table") { None } else { Some("table".into()) };
            Ok(Value::Null)
        }
        "app.tabsPanel" => {
            toggle_tabs_panel(app);
            Ok(Value::Null)
        }
        "app.exportBookPdf" => crate::dialogs::open_book_pdf(app),
        "app.exportPdf" => {
            if p.is_null() || p.as_object().is_none_or(|m| m.is_empty()) {
                crate::dialogs::open_pdf_export(app);
                Ok(Value::Null)
            } else {
                export_pdf(app, p)
            }
        }
        "app.palette" => {
            app.ui.palette = Some(String::new());
            Ok(Value::Null)
        }
        "app.preferences" => {
            let mut f = app.session.execute("prefs.set", &json!({})).unwrap_or_default();
            if app.session.active().is_some() {
                let doc = app.session.execute("document.preferences", &json!({})).unwrap_or_default();
                f["horizontalUnits"] = doc["horizontalUnits"].clone();
                f["overprintBlack"] = doc["overprintBlack"].clone();
                f["glyphFallback"] = doc["glyphFallback"].clone();
                for k in ["superscriptSize", "superscriptPosition", "subscriptSize", "subscriptPosition"] {
                    f[format!("adv.{k}")] = json!(format!("{}", doc["advancedType"][k].as_f64().unwrap_or(0.0)));
                }
                f["verticalUnits"] = doc["verticalUnits"].clone();
                let words = app.session.execute("spelling.words", &json!({})).unwrap_or_default();
                f["userWords"] =
                    json!(words.as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default());
                let inc = doc["keyboardIncrement"].as_f64().unwrap_or(1.0);
                f["keyboardIncrement"] = json!(pagenor_geom::format_measure(inc, pagenor_geom::Unit::Points));
                let units = app.session.active().map(|d| d.doc.settings.horizontal_units).unwrap_or_default();
                let m = |v: &Value| json!(pagenor_geom::format_measure(v.as_f64().unwrap_or(0.0), units));
                let (bg, g) = (&doc["baselineGrid"], &doc["grid"]);
                f["bg.start"] = m(&bg["start"]);
                f["bg.increment"] = m(&bg["increment"]);
                f["bg.relativeTo"] = bg["relativeTo"].clone();
                f["bg.viewThreshold"] = json!((bg["viewThreshold"].as_f64().unwrap_or(0.75) * 100.0).round());
                f["bg.color"] = bg["color"].clone();
                f["grid.horizontal"] = m(&g["horizontal"]);
                f["grid.vertical"] = m(&g["vertical"]);
                f["grid.subdivisions"] = g["subdivisions"].clone();
                f["grid.inBack"] = g["inBack"].clone();
                f["grid.color"] = g["color"].clone();
                for k in ["marginColor", "columnColor", "bleedColor", "slugColor"] {
                    f[k] = doc[k].clone();
                }
                f["pasteboard.h"] = m(&doc["pasteboard"][0]);
                f["pasteboard.v"] = m(&doc["pasteboard"][1]);
            }
            f["snap.alignEdges"] = json!(app.ui.align_edges);
            f["snap.alignCenters"] = json!(app.ui.align_centers);
            f["snap.dimensions"] = json!(app.ui.smart_dimensions);
            f["snap.spacing"] = json!(app.ui.smart_spacing);
            f["snap.zone"] = json!(app.ui.snap_zone);
            f["displayQuality"] = json!(match app.ui.display_quality {
                pagenor_render::DisplayQuality::Fast => "fast",
                pagenor_render::DisplayQuality::Typical => "typical",
                pagenor_render::DisplayQuality::High => "high",
            });
            f["uiScale"] = json!((app.ui.ui_scale * 100.0).round());
            f["brightness"] = json!(app.ui.brightness.id());
            f["themeFavorites"] = json!(app.ui.theme_favorites);
            f["openedBrightness"] = json!(app.ui.brightness.id());
            f["toolsColumns"] = json!(if app.ui.tools_double_column { "double" } else { "single" });
            f["controlBarDock"] = json!(app.ui.control_bar_dock);
            f["richBlack"] = json!(app.ui.rich_black);
            f["dynamicSpelling"] = json!(app.ui.dynamic_spelling);
            f["storyEditorSize"] = json!(app.ui.story_editor_size);
            let list = app.session.prefs.autocorrect_list.iter().map(|(a, b)| format!("{a} → {b}")).collect::<Vec<_>>().join("\n");
            f["autocorrectText"] = json!(list);
            f["section"] = json!("general");
            app.ui.dialog = Some(crate::dialogs::Dialog::new("preferences", f));
            Ok(Value::Null)
        }
        "view.zoomIn" | "view.zoomOut" => {
            if let Some(r) = rect {
                crate::canvas::zoom_at(app, r.center(), if id == "view.zoomIn" { 1.5 } else { 1.0 / 1.5 });
            }
            Ok(Value::Null)
        }
        "view.fitSelection" => {
            if let Some(r) = rect {
                crate::canvas::fit(app, r, "selection");
            }
            Ok(Value::Null)
        }
        "view.fitPage" | "view.fitSpread" | "view.entirePasteboard" => {
            if let Some(r) = rect {
                crate::canvas::fit(
                    app,
                    r,
                    if id == "view.fitPage" {
                        "page"
                    } else if id == "view.fitSpread" {
                        "spread"
                    } else {
                        "all"
                    },
                );
            }
            Ok(Value::Null)
        }
        "view.actualSize" => {
            crate::canvas::set_zoom(app, 1.0);
            Ok(Value::Null)
        }
        "view.zoom" => {
            crate::canvas::set_zoom(app, p.get("zoom").and_then(Value::as_f64).unwrap_or(1.0));
            Ok(Value::Null)
        }
        "view.screenMode" => {
            let mode = match p.get("mode").and_then(Value::as_str).unwrap_or("normal") {
                "preview" => ScreenMode::Preview,
                "bleed" => ScreenMode::Bleed,
                "slug" => ScreenMode::Slug,
                "presentation" => ScreenMode::Presentation,
                _ => ScreenMode::Normal,
            };
            set_screen_mode(app, mode);
            Ok(Value::Null)
        }
        "view.togglePreview" => {
            let mode = if app.ui.screen_mode == ScreenMode::Normal { ScreenMode::Preview } else { ScreenMode::Normal };
            set_screen_mode(app, mode);
            Ok(Value::Null)
        }
        "view.togglePresentation" => {
            let mode = match (app.ui.screen_mode, app.ui.presentation_return) {
                (ScreenMode::Presentation, ScreenMode::Presentation) => ScreenMode::Normal,
                (ScreenMode::Presentation, back) => back,
                _ => ScreenMode::Presentation,
            };
            set_screen_mode(app, mode);
            Ok(Value::Null)
        }
        "view.frameEdges" => flag(&mut app.ui.frame_edges),
        "view.overprintPreview" => {
            app.canvas.shown = None;
            flag(&mut app.ui.overprint_preview)
        }
        "view.fastDisplay" | "view.typicalDisplay" | "view.highQualityDisplay" => {
            use pagenor_render::DisplayQuality as Q;
            app.ui.display_quality = match id {
                "view.fastDisplay" => Q::Fast,
                "view.typicalDisplay" => Q::Typical,
                _ => Q::High,
            };
            // Redraw everything at the new quality.
            app.canvas.shown = None;
            Ok(Value::Null)
        }
        "view.rulers" => flag(&mut app.ui.rulers),
        "view.guides" => flag(&mut app.ui.guides),
        "view.snapToGuides" => flag(&mut app.ui.snap_to_guides),
        "view.snapToDocumentGrid" => flag(&mut app.ui.snap_to_document_grid),
        "view.smartGuides" => flag(&mut app.ui.smart_guides),
        "view.baselineGrid" => flag(&mut app.ui.baseline_grid),
        "view.documentGrid" => {
            // The grid is drawn into the canvas texture.
            app.canvas.shown = None;
            flag(&mut app.ui.document_grid)
        }
        "view.textThreads" => flag(&mut app.ui.text_threads),
        "view.hiddenCharacters" => flag(&mut app.ui.hidden_characters),
        "view.taggedFrames" => flag(&mut app.ui.tagged_frames),
        "window.hidePanels" | "window.hidePanelsExceptTools" => {
            let mode = if id == "window.hidePanels" { 1 } else { 2 };
            app.ui.hidden_panels = if app.ui.hidden_panels == mode { 0 } else { mode };
            Ok(json!(app.ui.hidden_panels))
        }
        "window.nextDocument" | "window.previousDocument" => {
            let n = app.session.documents().len();
            if n > 1 {
                let cur = app.session.active_index().unwrap_or(0);
                let next = if id == "window.nextDocument" { (cur + 1) % n } else { (cur + n - 1) % n };
                app.session.set_active(next);
            }
            Ok(json!(app.session.active_index()))
        }
        "app.layerOptionsDialog" => crate::dialogs::open_layer_options(app, p.get("id").and_then(Value::as_u64)).map(|()| Value::Null),
        "app.swatchOptionsDialog" => {
            crate::dialogs::open_swatch_options(app, p.get("name").and_then(Value::as_str).unwrap_or("")).map(|()| Value::Null)
        }
        "app.colorGroupOptionsDialog" => {
            crate::dialogs::open_color_group_options(app, p.get("name").and_then(Value::as_str).unwrap_or("")).map(|()| Value::Null)
        }
        "app.layerOptions" => {
            let layers = match app.session.execute("object.pdfLayers", &json!({})) {
                Ok(v) => v,
                Err(e) => return Some(Err(e.to_string())),
            };
            app.ui.dialog = Some(crate::dialogs::Dialog::new("layerOptions", json!({"layers": layers})));
            Ok(Value::Null)
        }
        "view.rotateSpread" => {
            // Turns the spread in the middle of the view (InDesign's Rotate Spread).
            let angle = p.get("angle").and_then(Value::as_i64).unwrap_or(90);
            let Some(st) = app.session.active() else { return Some(Err("no document".into())) };
            let layout = pagenor_tools::CanvasLayout::new(&st.doc, st.editing_parents);
            let Some(slot) = crate::canvas::current_slot(app, &layout).and_then(|i| layout.slots.get(i).copied()) else {
                return Some(Err("no spread".into()));
            };
            let pagenor_doc::SpreadRef::Doc(si) = slot.spread else { return Some(Err("parent spreads don't turn".into())) };
            let r = app.run("layout.rotateSpreadView", json!({"spread": si, "angle": angle}));
            if let Some(rect) = app.canvas_rect {
                crate::canvas::fit(app, rect, "spread");
            }
            app.canvas.shown = None;
            r.map(|v| v["rotation"].clone())
        }
        "view.proofColors" => {
            app.ui.proof_colors = p.get("on").and_then(Value::as_bool).unwrap_or(!app.ui.proof_colors);
            app.canvas.shown = None;
            Ok(json!(app.ui.proof_colors))
        }
        "view.proofSetup" => {
            if let Some(t) = p.get("target").and_then(Value::as_str) {
                let Some(t) = pagenor_color::cms::ProofTarget::parse(t) else { return Some(Err(format!("unknown proof target `{t}`"))) };
                app.ui.proof_setup.target = t;
                app.ui.proof_colors = true;
            }
            if let Some(i) = p.get("intent").and_then(Value::as_str) {
                let Some(i) = pagenor_color::cms::Intent::parse(i) else { return Some(Err(format!("unknown intent `{i}`"))) };
                app.ui.proof_setup.intent = i;
            }
            match p.get("simulatePaper") {
                Some(Value::Bool(b)) => app.ui.proof_setup.simulate_paper = *b,
                Some(Value::String(s)) if s == "toggle" => app.ui.proof_setup.simulate_paper = !app.ui.proof_setup.simulate_paper,
                _ => {}
            }
            app.canvas.shown = None;
            Ok(json!({"target": app.ui.proof_setup.target.id(), "simulatePaper": app.ui.proof_setup.simulate_paper, "on": app.ui.proof_colors}))
        }
        "app.colorSettings" => {
            let f = app.session.execute("color.settings", &json!({})).unwrap_or_default();
            app.ui.dialog = Some(crate::dialogs::Dialog::new("colorSettings", f));
            Ok(Value::Null)
        }
        "view.separations" => {
            if let Some(v) = p.get("plate") {
                app.ui.separation = v.as_str().and_then(|s| ["cyan", "magenta", "yellow", "black"].iter().position(|x| *x == s)).map(|i| i as u8);
            }
            if let Some(v) = p.get("inkLimit") {
                app.ui.ink_limit = v.as_f64().map(|l| (l / 100.0) as f32);
            }
            app.canvas.shown = None;
            Ok(Value::Null)
        }
        "view.firstPage" | "view.previousPage" | "view.nextPage" | "view.lastPage" => {
            let n = app.session.active().map_or(0, |d| d.doc.page_count());
            if n > 0 {
                let cur = crate::canvas::current_page(app).unwrap_or(0);
                let to = match id {
                    "view.firstPage" => 0,
                    "view.previousPage" => cur.saturating_sub(1),
                    "view.nextPage" => cur.saturating_add(1).min(n - 1),
                    _ => n - 1,
                };
                crate::canvas::go_to_page(app, to);
            }
            Ok(Value::Null)
        }
        "view.nextSpread" | "view.previousSpread" => {
            crate::canvas::step_spread(app, if id == "view.nextSpread" { 1 } else { -1 });
            Ok(Value::Null)
        }
        "links.copyPath" => {
            (|| {
                let st=app.session.active().ok_or("Open a document first")?;
                let id=p.get("asset").and_then(Value::as_u64).ok_or("Choose a link")?;
                let path=st.doc.assets.get(&pagenor_doc::AssetId(id)).and_then(|a|a.link.clone()).ok_or("The graphic is embedded and has no linked file")?;
                app.pending_clipboard_text=Some(path.clone());
                Ok(json!({"path":path}))
            })()
        }
        "links.reveal" => {
            (|| {
                let st = app.session.active().ok_or("Open a document first.")?;
                let id = p.get("asset").and_then(Value::as_u64).ok_or("Choose a link.")?;
                let asset = st.doc.assets.get(&pagenor_doc::AssetId(id)).ok_or("No such graphic.")?;
                let path = asset.link.as_ref().ok_or("The graphic is embedded and has no linked file.")?;
                let mut path = std::path::PathBuf::from(path);
                if path.is_relative() {
                    let folder = st
                        .path
                        .as_deref()
                        .and_then(|path| std::path::Path::new(path).parent())
                        .ok_or("Save the document before revealing a relative link.")?;
                    path = folder.join(path);
                }
                let path = path.to_string_lossy().to_string();
                let reveal = app.services.reveal.as_mut().ok_or("Show in Folder isn't available in this build.")?;
                reveal(&path)?;
                Ok(json!({"path":path}))
            })()
        }
        "app.tocDialog" => {
            match app.session.active() {
                None => Err("no document".into()),
                Some(st) => {
                    let definition=st.doc.toc.clone();
                    let fields=json!({"documentUid":st.uid,"title":definition.as_ref().map(|t|t.title.as_str()).unwrap_or("Contents"),"scope":definition.as_ref().map(|t|t.scope).unwrap_or_default(),"pageNumbers":definition.as_ref().is_none_or(|t|t.page_numbers),"entries":definition.as_ref().map(|t|t.entries.clone()).unwrap_or_default(),"page":"1"});
                    let mut dialog=crate::dialogs::Dialog::new("toc",fields);
                    let styles=app.run("toc.styles",json!({"scope":dialog.s("scope")}));
                    match styles {Ok(styles)=>{dialog.fields.insert("styles".into(),styles);}, Err(error)=>{dialog.fields.insert("error".into(),json!(error));}}
                    app.ui.dialog=Some(dialog);Ok(Value::Null)
                }
            }
        }
        "app.contactSheet" => {
            if app.session.loaded.is_none() {Err("Load images with File → Place first".into())}
            else {
                app.ui.dialog=Some(crate::dialogs::Dialog::new("contactSheet",json!({"documentUid":app.session.active().map(|d|d.uid),"columns":"3","rows":"4","gutter":"6 pt","margin":"36 pt"})));
                Ok(Value::Null)
            }
        }
        "app.newCover" | "app.resizeCover" => {
            let dialog = if id == "app.newCover" { "newCover" } else { "coverResize" };
            app.ui.dialog = Some(crate::dialogs::Dialog::new(
                dialog,
                json!({"printer":"other","trimWidth":"6 in","trimHeight":"9 in","pages":"224","spine":"0.5 in","safe":"0.5 in","bleed":"0.125 in","page":"1","oldSpine":"0.5 in","newSpine":"0.5 in","oldPages":"224","newPages":"240"}),
            ));
            Ok(Value::Null)
        }
        "view.goBack" | "view.goForward" => {
            crate::canvas::go_through_history(app, if id == "view.goBack" { -1 } else { 1 });
            Ok(Value::Null)
        }
        "view.goToPage" => {
            match p.get("page") {
                Some(Value::Number(n)) => crate::canvas::go_to_page(app, (n.as_u64().unwrap_or(1) as usize).saturating_sub(1)),
                Some(Value::String(s)) => match app.session.resolve_page(s) {
                    Some(abs) => crate::canvas::go_to_page(app, abs),
                    None => return Some(Err(format!("no page \"{s}\""))),
                },
                _ => app.ui.dialog = Some(crate::dialogs::Dialog::new("goToPage", json!({}))),
            }
            Ok(Value::Null)
        }
        "window.collapseToIcons" => {
            let collapsed = match p.get("collapsed") {
                None => true,
                Some(v) => match v.as_bool() {
                    Some(v) => v,
                    None => return Some(Err("collapsed must be a boolean".into())),
                },
            };
            app.ui.dock_expanded = !collapsed;
            if collapsed {
                app.ui.open_panel = None;
            }
            Ok(json!({"collapsed": collapsed}))
        }
        "window.panel" => {
            let panel = p.get("panel").and_then(Value::as_str).unwrap_or("properties").to_string();
            if panel == "tabs" {
                toggle_tabs_panel(app);
            } else if crate::dock::DOCK_TABS.iter().any(|(id, _, _)| *id == panel) {
                app.ui.dock_tab = panel;
                app.ui.dock_expanded = true;
                app.ui.open_panel = None;
            } else if !app.ui.floating.iter().any(|(p, _)| *p == panel) {
                app.ui.open_panel = if app.ui.open_panel.as_deref() == Some(panel.as_str()) { None } else { Some(panel) };
            }
            Ok(Value::Null)
        }
        "app.keyboardShortcuts" => {
            app.ui.dialog = Some(crate::dialogs::Dialog::new("keyboardShortcuts", json!({"query": "", "recording": ""})));
            Ok(Value::Null)
        }
        "window.setShortcut" => {
            let Some(cmd) = p.get("id").and_then(Value::as_str) else { return Some(Err("missing id".into())) };
            if pagenor_engine::find_command(cmd).is_none() && ui_label(cmd).is_none() {
                return Some(Err(format!("unknown command `{cmd}`")));
            }
            match p.get("shortcut") {
                None | Some(Value::Null) => {
                    app.ui.shortcuts.remove(cmd);
                }
                Some(Value::String(sc)) if sc.is_empty() => {
                    app.ui.shortcuts.insert(cmd.to_string(), String::new());
                }
                Some(Value::String(sc)) => {
                    if parse_shortcut(sc).is_none() {
                        return Some(Err(format!("can't read shortcut `{sc}`")));
                    }
                    app.ui.shortcuts.insert(cmd.to_string(), sc.clone());
                }
                Some(_) => return Some(Err("shortcut: a string or null".into())),
            }
            let sc = shortcut_of(app, cmd);
            let conflicts: Vec<String> = effective_shortcuts(app)
                .into_iter()
                .filter(|(i, s)| i != cmd && sc.as_deref().and_then(parse_shortcut).is_some_and(|binding| Some(binding) == parse_shortcut(s)))
                .map(|(i, _)| i)
                .collect();
            Ok(json!({"shortcut": sc, "conflicts": conflicts}))
        }
        "window.resetShortcuts" => {
            app.ui.shortcuts.clear();
            Ok(Value::Null)
        }
        "view.snapPreferences" => {
            let b = |k: &str| p.get(k).and_then(Value::as_bool);
            let ui = &mut app.ui;
            ui.align_edges = b("alignEdges").unwrap_or(ui.align_edges);
            ui.align_centers = b("alignCenters").unwrap_or(ui.align_centers);
            ui.smart_dimensions = b("smartDimensions").unwrap_or(ui.smart_dimensions);
            ui.smart_spacing = b("smartSpacing").unwrap_or(ui.smart_spacing);
            if let Some(z) = p.get("zone").and_then(Value::as_f64).filter(|z| z.is_finite()) {
                ui.snap_zone = z.max(0.0);
            }
            Ok(json!({
                "alignEdges": ui.align_edges,
                "alignCenters": ui.align_centers,
                "smartDimensions": ui.smart_dimensions,
                "smartSpacing": ui.smart_spacing,
                "zone": ui.snap_zone,
            }))
        }
        "app.formattingAffectsText" => {
            app.ui.formatting_affects_text = p.get("on").and_then(Value::as_bool).unwrap_or(!app.ui.formatting_affects_text);
            Ok(json!({"on": app.ui.formatting_affects_text}))
        }
        "window.richBlack" => {
            app.ui.rich_black = p.get("on").and_then(Value::as_bool).unwrap_or(!app.ui.rich_black);
            app.canvas.shown = None;
            Ok(json!({"on": app.ui.rich_black}))
        }
        "window.uiScale" => {
            let v = p.get("scale").and_then(Value::as_f64).unwrap_or(1.0) as f32;
            app.ui.ui_scale = v.clamp(0.5, 3.0);
            Ok(json!({"scale": app.ui.ui_scale}))
        }
        "window.floatPanel" | "window.dockPanel" => {
            let panel = p.get("panel").and_then(Value::as_str).unwrap_or("");
            if !crate::dock::ICON_PANELS.iter().any(|(id, _, _)| *id == panel) && !crate::dock::FLOATING_PANELS.iter().any(|(id, _)| *id == panel) {
                return Some(Err(format!("{id}: unknown panel `{panel}`")));
            }
            if id == "window.floatPanel" {
                let at = egui::pos2(
                    p.get("x").and_then(Value::as_f64).unwrap_or(400.0) as f32,
                    p.get("y").and_then(Value::as_f64).unwrap_or(160.0) as f32,
                );
                crate::dock::float_panel(app, panel, at);
            } else {
                crate::dock::dock_panel(app, panel);
            }
            Ok(json!({"floating": app.ui.floating.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>()}))
        }
        "window.controlBar" => flag(&mut app.ui.control_bar),
        "window.controlBarDock" => {
            let next = match p.get("dock") {
                None | Some(Value::Null) => app.ui.control_bar_dock.toggled(),
                Some(v) => match v.as_str().and_then(crate::ControlBarDock::parse) {
                    Some(dock) => dock,
                    None => return Some(Err("window.controlBarDock: `dock` must be top or bottom".into())),
                },
            };
            app.ui.control_bar_dock = next;
            Ok(json!(next))
        }
        "view.flattenerPreview" => flag(&mut app.ui.flattener_preview),
        "view.tagMarkers" => {
            app.canvas.shown = None;
            flag(&mut app.ui.tag_markers)
        }
        "edit.dynamicSpelling" => flag(&mut app.ui.dynamic_spelling),
        "preflight.live" => {
            if p.get("on").is_some_and(|v|!v.is_boolean()) {return Some(Err("preflight.live: on must be a boolean".into()));}
            let on=p.get("on").and_then(Value::as_bool).unwrap_or(!app.ui.live_preflight);
            app.ui.live_preflight=on;
            if !on {app.preflight.stop();}
            Ok(json!(on))
        },
        "window.split" => {
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(!app.split);
            app.split = on;
            if on {
                app.second_window = false;
            } else {
                app.switch_pane(0);
                app.focus_pane = 0;
            }
            Ok(json!(on))
        }
        "window.newWindow" => {
            // The second view moves into its own window (on the web: a floating window).
            app.second_window = p.get("on").and_then(Value::as_bool).unwrap_or(true);
            app.split = false;
            if !app.second_window {
                app.switch_pane(0);
                app.focus_pane = 0;
            }
            Ok(json!(app.second_window))
        }
        "window.taskBar" => flag(&mut app.ui.task_bar),
        "window.taskBarPin" => {
            let at = match p.get("at") {
                None | Some(Value::Null) => None,
                Some(v) => match v.as_array().map(|a| a.iter().map(Value::as_f64).collect::<Vec<_>>()).as_deref() {
                    Some([Some(x), Some(y)]) if x.is_finite() && y.is_finite() => Some([x.clamp(-1e6, 1e6) as f32, y.clamp(-1e6, 1e6) as f32]),
                    _ => return Some(Err("window.taskBarPin: `at` is [x, y] in points".into())),
                },
            };
            let on = p.get("on").and_then(Value::as_bool).unwrap_or(at.is_some() || app.ui.task_bar_pin.is_none());
            app.ui.task_bar_pin = match (on, at.or(app.ui.task_bar_pin).or(app.ui.task_bar_at)) {
                (false, _) => None,
                (true, Some(at)) => Some(at),
                (true, None) => return Some(Err("window.taskBarPin: the Contextual Task Bar isn't showing; give `at`".into())),
            };
            Ok(json!(app.ui.task_bar_pin))
        }
        "window.taskBarReset" => {
            app.ui.task_bar_pin = None;
            Ok(Value::Null)
        }
        "help.about" => {
            if let Some(tab) = p.get("tab").and_then(Value::as_str) {
                let Some(i) = crate::about::ABOUT_TABS.iter().position(|t| t.eq_ignore_ascii_case(tab)) else {
                    return Some(Err(format!("help.about: unknown tab `{tab}` (about, contributors, models)")));
                };
                app.ui.about_tab = u8::try_from(i).unwrap_or(0);
            }
            app.ui.about = p.get("open").and_then(Value::as_bool).unwrap_or(true);
            Ok(json!(app.ui.about))
        }
        "help.app" => match p.get("app").and_then(Value::as_str) {
            Some(pagenor_engine::links::APP) => {
                let url = pagenor_engine::links::GITHUB.to_string();
                app.ui.pending_urls.push(url.clone());
                Ok(json!({"url": url}))
            }
            _ => Err("help.app: only the Pagenor project page is configured".into()),
        },
        "help.discord" => Err("Pagenor has no configured community destination".into()),
        h if h.starts_with("help.") && pagenor_engine::links::get(&h[5..]).is_some() => {
            let url = pagenor_engine::links::get(&h[5..]).unwrap_or_default().to_string();
            app.ui.pending_urls.push(url.clone());
            Ok(json!({"url": url}))
        }
        "window.toolsDoubleColumn" => {
            app.ui.tools_double_column = p.get("on").and_then(Value::as_bool).unwrap_or(!app.ui.tools_double_column);
            Ok(json!(app.ui.tools_double_column))
        }
        "window.panelsDoubleColumn" => flag(&mut app.ui.panels_double_column),
        "window.newWorkspace" => {
            let Some(name) = p.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) else {
                app.ui.dialog = Some(crate::dialogs::Dialog::new("newWorkspace", json!({"name": ""})));
                return Some(Ok(Value::Null));
            };
            let u = &app.ui;
            let w = crate::SavedWorkspace {
                name: name.to_string(),
                control_bar: u.control_bar,
                control_bar_dock: u.control_bar_dock,
                task_bar: u.task_bar,
                task_bar_pin: u.task_bar_pin,
                tools_double_column: u.tools_double_column,
                panels_double_column: u.panels_double_column,
                dock_tab: u.dock_tab.clone(),
                dock_expanded: u.dock_expanded,
                open_panel: u.open_panel.clone(),
                floating: u.floating.clone(),
                docking: u.docking.clone(),
                docking_hidden: u.docking_hidden.clone(),
            };
            app.ui.custom_workspaces.retain(|x| x.name != name);
            app.ui.custom_workspaces.push(w);
            app.ui.workspace = name.to_string();
            Ok(Value::Null)
        }
        "window.deleteWorkspace" => {
            let name = p.get("name").and_then(Value::as_str).unwrap_or("");
            let n = app.ui.custom_workspaces.len();
            app.ui.custom_workspaces.retain(|x| x.name != name);
            if app.ui.custom_workspaces.len() == n {
                return Some(Err(format!("no saved workspace `{name}`")));
            }
            if app.ui.workspace == name {
                app.ui.workspace = "Essentials".into();
            }
            Ok(Value::Null)
        }
        "window.resetWorkspace" => {
            let name = app.ui.workspace.clone();
            return run_ui(app, "window.workspace", &json!({"name": name}));
        }
        "window.workspace" => {
            app.ui.docking_generation = app.ui.docking_generation.wrapping_add(1);
            app.ui.docking_raise = None;
            app.ui.docking_opened = None;
            let name = p.get("name").and_then(Value::as_str).unwrap_or("Essentials");
            if let Some(w) = app.ui.custom_workspaces.iter().find(|w| w.name == name).cloned() {
                app.ui.control_bar = w.control_bar;
                app.ui.control_bar_dock = w.control_bar_dock;
                app.ui.task_bar = w.task_bar;
                app.ui.task_bar_pin = w.task_bar_pin;
                app.ui.tools_double_column = w.tools_double_column;
                app.ui.panels_double_column = w.panels_double_column;
                app.ui.dock_tab = w.dock_tab;
                app.ui.dock_expanded = w.dock_expanded;
                app.ui.open_panel = w.open_panel;
                app.ui.floating = w.floating;
                app.ui.docking = w.docking;
                app.ui.docking_hidden = w.docking_hidden;
                app.ui.workspace = w.name;
                return Some(Ok(Value::Null));
            }
            // Workspaces choose which bars and panels are visible.
            if app.ui.docking.is_some() {
                app.ui.floating.clear();
            }
            app.ui.docking = None;
            app.ui.docking_hidden.clear();
            app.ui.control_bar = matches!(name, "Advanced" | "Typography" | "Printing and Proofing" | "Book" | "Interactive for PDF");
            let groups = match name {
                "Typography" => Some(TYPOGRAPHY_GROUPS),
                _ => None,
            };
            app.ui.icon_groups = groups.map(|groups| groups.iter().map(|g| g.iter().map(|p| p.to_string()).collect()).collect());
            app.ui.dock_expanded = groups.is_none();
            let dock_tab = match name {
                "Interactive for PDF" | "Digital Publishing" => Some("pages"),
                _ => None,
            };
            if let Some(tab) = dock_tab {
                app.ui.dock_tab = tab.into();
                app.ui.dock_expanded = true;
            }
            app.ui.open_panel = match name {
                "Printing and Proofing" => Some("swatches".into()),
                "Interactive for PDF" => Some("buttons".into()),
                "Digital Publishing" => Some("liquid".into()),
                _ => None,
            };
            app.ui.workspace = name.to_string();
            Ok(Value::Null)
        }
        "window.brightness" => {
            let b = p.get("brightness").and_then(Value::as_str).and_then(crate::theme::Brightness::parse).unwrap_or(crate::theme::Brightness::Dark);
            app.ui.brightness = b;
            app.restyle = true;
            Ok(Value::Null)
        }
        "window.nextAppearanceMode" => {
            use crate::theme::Brightness;
            app.ui.brightness = match app.ui.brightness {
                Brightness::System => Brightness::Light,
                Brightness::Light | Brightness::MediumLight => Brightness::MediumDark,
                _ => Brightness::System,
            };
            app.restyle = true;
            Ok(json!({"brightness": app.ui.brightness.id()}))
        }
        _ => return None,
    })
}

fn set_screen_mode(app: &mut DesignApp, mode: ScreenMode) {
    if mode == ScreenMode::Presentation && app.ui.screen_mode != ScreenMode::Presentation {
        app.ui.presentation_return = app.ui.screen_mode;
    }
    app.ui.screen_mode = mode;
}

/// Save by handing the serialized document to the host as a download (web).
fn download_document(app: &mut DesignApp) -> Result<Value, String> {
    let name = app.session.active().map(|d| format!("{}.{}", d.doc.title, pagenor_doc::file_type::EXTENSION)).ok_or("no document")?;
    let ser = app.run("file.serialize", json!({}))?;
    let bytes = pagenor_engine::cmd::base64_decode(ser["base64"].as_str().unwrap_or_default());
    if let Some(download) = app.services.download.as_mut() {
        download(&name, &bytes);
    }
    // Marks the document saved; on the web the engine doesn't touch a file system.
    app.run("file.saveAs", json!({"path": name}))
}

fn export_png(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    if p.get("path").and_then(Value::as_str).is_none() {
        let st = app.session.active().ok_or("no document")?;
        let name = format!("{}.png", st.doc.title);
        let params = p.clone();
        return app.ask_save(&name, Bound::Document, move |app, path| export_png(app, &with_path(&params, "path", path)));
    }
    let st = app.session.active().ok_or("no document")?;
    let page = crate::control::page_index(p, crate::canvas::current_page(app).unwrap_or(0), st.doc.page_count())?;
    let scale = p.get("scale").and_then(Value::as_f64).unwrap_or(2.0);
    let mut r = pagenor_render::Renderer::new();
    let img = r
        .render_page(
            &st.doc,
            &app.session.cache,
            page,
            scale,
            false,
            &pagenor_render::RenderOptions { printing_only: true, rich_black: app.session.prefs.rich_black_output, ..Default::default() },
        )
        .ok_or("no such page")?;
    let png = img.to_png();
    let path = match p.get("path").and_then(Value::as_str) {
        Some(s) => Some(s.to_string()),
        None => {
            let name = format!("{}-p{}.png", st.doc.title, page + 1);
            Some(name)
        }
    };
    let Some(path) = path else { return Ok(Value::Null) };
    match app.services.write.as_mut() {
        Some(w) => w(&path, &png).map(|_| json!({"path": path, "width": img.width, "height": img.height})),
        None => Err("no writer".into()),
    }
}

/// File › Export IDML…: ask for a path, export through `file.exportIdml` and write the bytes with
/// the platform writer (a download on the web).
fn export_idml(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    if p.get("path").and_then(Value::as_str).is_none() {
        let st = app.session.active().ok_or("no document")?;
        let name = format!("{}.idml", st.doc.title);
        let params = p.clone();
        return app.ask_save(&name, Bound::Document, move |app, path| export_idml(app, &with_path(&params, "path", path)));
    }
    let st = app.session.active().ok_or("no document")?;
    let path = match p.get("path").and_then(Value::as_str) {
        Some(s) => Some(s.to_string()),
        None => {
            let name = format!("{}.idml", st.doc.title);
            Some(name)
        }
    };
    let Some(path) = path else { return Ok(Value::Null) };
    #[cfg(not(target_arch = "wasm32"))]
    {
        app.run("file.exportIdml", json!({"path":path, "embedImages":p.get("embedImages").and_then(Value::as_bool).unwrap_or(true)}))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let r = app.run("file.exportIdml", json!({}))?;
        let bytes = pagenor_engine::cmd::base64_decode(r["base64"].as_str().unwrap_or_default());
        match app.services.write.as_mut() {
            Some(w) => w(&path, &bytes).map(|_| json!({"path": path, "bytes": bytes.len()})),
            None => Err("no writer".into()),
        }
    }
}

/// Export EPUB / Text: ask for a path (default extension `ext`), run `cmd` without one and write
/// what it returns (`base64` or `text`) with the platform writer.
fn export_bytes(app: &mut DesignApp, p: &Value, ext: &str, cmd: &str) -> Result<Value, String> {
    if p.get("path").and_then(Value::as_str).is_none() {
        let st = app.session.active().ok_or("no document")?;
        let name = format!("{}.{ext}", st.doc.title);
        let (params, ext, cmd) = (p.clone(), ext.to_owned(), cmd.to_owned());
        return app.ask_save(&name, Bound::Document, move |app, path| export_bytes(app, &with_path(&params, "path", path), &ext, &cmd));
    }
    let st = app.session.active().ok_or("no document")?;
    let path = match p.get("path").and_then(Value::as_str) {
        Some(s) => Some(s.to_string()),
        None => {
            let name = format!("{}.{ext}", st.doc.title);
            Some(name)
        }
    };
    let Some(path) = path else { return Ok(Value::Null) };
    let mut params = if p.is_object() { p.clone() } else { json!({}) };
    params.as_object_mut().ok_or("export parameters must be an object")?.remove("path");
    if cmd == "file.exportText" && params.get("format").is_none() {
        let txt = path.to_ascii_lowercase().ends_with(".txt");
        params["format"] = json!(if txt { "txt" } else { "rtf" });
    }
    let r = app.run(cmd, params)?;
    let bytes = match r["text"].as_str() {
        Some(t) => t.as_bytes().to_vec(),
        None => pagenor_engine::cmd::base64_decode(r["base64"].as_str().unwrap_or_default()),
    };
    let browser = app.services.download.is_some() && app.services.pick_save.is_none();
    if browser {
        if let Some(download) = app.services.download.as_mut() {
            download(&path, &bytes);
        }
    } else {
        app.services.write.as_mut().ok_or("no writer")?(&path, &bytes)?;
    }
    if !crate::export_warnings::show(app, &path, &r) {
        app.status("Export completed.");
    }
    Ok(json!({"path":path,"bytes":bytes.len(),"slides":r["slides"],"warnings":r["warnings"]}))
}

/// File › Export PDF…: ask for a path, export through `file.exportPdf` and write the bytes with the
/// platform writer (a download on the web).
pub(crate) fn export_pdf(app: &mut DesignApp, p: &Value) -> Result<Value, String> {
    if p.get("path").and_then(Value::as_str).is_none() {
        app.session.active().ok_or("no document")?;
        let name = crate::pdf_export_names::suggested(app, p);
        let params = p.clone();
        return app.ask_save(&name, Bound::Document, move |app, path| {
            let mut params = with_path(&params, "path", path);
            params["background"] = json!(true);
            export_pdf(app, &params)
        });
    }
    let uid = app.session.active().ok_or("no document")?.uid;
    let name = crate::pdf_export_names::suggested(app, p);
    let browser = app.services.download.is_some() && app.services.pick_save.is_none();
    let path = if browser {
        name
    } else {
        let path = match p.get("path").and_then(Value::as_str) {
            Some(s) => Some(s.to_string()),
            None => Some(name),
        };
        let Some(path) = path else { return Ok(Value::Null) };
        path
    };
    let mut params = if p.is_object() { p.clone() } else { json!({}) };
    if let Some(o) = params.as_object_mut() {
        o.remove("path");
        o.remove("_pdfFileName");
        o.entry("bleed").or_insert(json!(true));
        o.entry("tagged").or_insert(json!(true));
        if !app.ui.flattener.is_empty() {
            o.entry("flatten").or_insert(json!(app.ui.flattener));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    if !browser && params.get("background").and_then(Value::as_bool) == Some(true) {
        return crate::pdf_export_job::start(app, path, params);
    }
    let r = app.run("file.exportPdf", params)?;
    let bytes = pagenor_engine::cmd::base64_decode(r["base64"].as_str().unwrap_or_default());
    if browser && let Some(download) = app.services.download.as_mut() {
        download(&path, &bytes);
        crate::pdf_export_names::remember(app, uid, &path);
        if !crate::export_warnings::show(app, &path, &r) {
            app.status("PDF export completed.");
        }
        return Ok(json!({"path":path,"bytes":bytes.len(),"pages":r["pages"],"warnings":r["warnings"]}));
    }
    let write = app.services.write.as_mut().ok_or("no writer")?;
    write(&path, &bytes)?;
    crate::pdf_export_names::remember(app, uid, &path);
    if !crate::export_warnings::show(app, &path, &r) {
        app.status("PDF export completed.");
    }
    Ok(json!({"path": path, "bytes": bytes.len(), "pages": r["pages"], "warnings": r["warnings"]}))
}

/// Is a command enabled (for menu greying)?
pub fn enabled(app: &DesignApp, id: &str) -> bool {
    if app.pdf_export_job.busy() && matches!(id, "app.exportPdf" | "app.exportInteractivePdf") {
        return false;
    }
    if id == "app.exportBookPdf" {
        return app.session.book.as_ref().is_some_and(|b| !b.documents.is_empty());
    }
    if id == "edit.paste" && app.services.request_paste.is_some() {
        return app.session.active().is_some();
    }
    if id == "app.alternatingFillsDialog" {
        return enabled(app, "table.selectTable");
    }
    if id == "app.graphicCell" {
        return enabled(app, "table.placeGraphic");
    }
    if id == "app.contactSheet" {
        return app.session.active().is_some() && app.session.loaded.is_some();
    }
    if id == "app.tocDialog" {
        return enabled(app, "toc.generate");
    }
    if id == "app.resizeCover" {
        return enabled(app, "layout.coverResize");
    }

    if id == "object.textFrameOptions" {
        return !crate::dialogs::text_frame_options_targets(app).is_empty();
    }
    if matches!(id, "window.minimize" | "window.maximize" | "window.close" | "window.drag" | "window.resize") {
        return app.custom_titlebar;
    }

    if id == "app.fontDiscovery" {
        return enabled(app, "font.diagnostics");
    }
    match pagenor_engine::find_command(id) {
        Some(c) => (c.enabled)(&app.session).is_ok(),
        None => true,
    }
}

/// The default shortcut of a command.
pub fn default_shortcut(id: &str) -> Option<&'static str> {
    pagenor_engine::find_command(id).and_then(|c| c.shortcut).or_else(|| ui_label(id).and_then(|(_, s)| s))
}

/// The shortcut in effect for a command (the user's, else the default).
pub fn shortcut_of(app: &DesignApp, id: &str) -> Option<String> {
    match app.ui.shortcuts.get(id) {
        Some(s) if s.is_empty() => None,
        Some(s) => Some(s.clone()),
        None => default_shortcut(id).map(str::to_string),
    }
}

/// Every command with a shortcut in effect: (id, shortcut). UI commands come first: where one
/// shares keys with an engine command (⌘N, ⌘O…) it's the one with the dialog.
pub fn effective_shortcuts(app: &DesignApp) -> Vec<(String, String)> {
    UI_COMMANDS
        .iter()
        .map(|c| c.0)
        .chain(pagenor_engine::command_specs().iter().map(|c| c.id))
        .filter_map(|id| shortcut_of(app, id).map(|s| (id.to_string(), s)))
        .collect()
}

/// A shortcut as written in this app ("Cmd+Alt+Shift+K") from a key press.
pub fn shortcut_string(m: egui::Modifiers, key: egui::Key) -> String {
    shortcut_string_for(m, key, cfg!(target_os = "macos"))
}

fn shortcut_string_for(m: egui::Modifiers, key: egui::Key, mac: bool) -> String {
    let mut s = String::new();
    if m.command || (!mac && m.ctrl) {
        s += "Cmd+";
    }
    if mac && m.ctrl {
        s += "Ctrl+";
    }
    if m.alt {
        s += "Alt+";
    }
    if m.shift {
        s += "Shift+";
    }
    s += key.name();
    s
}

/// A shortcut for display: ⌃⌥⇧⌘ order on macOS, Ctrl+Alt+Shift+ elsewhere.
pub fn shortcut_text(sc: &str) -> String {
    let mac = cfg!(target_os = "macos");
    // The key is the last part ("Cmd+-" ends in an empty part before "-").
    let (mods, key) = match sc.rsplit_once('+') {
        Some((m, "")) => (m.trim_end_matches('+'), "+"),
        Some((m, k)) => (m, k),
        None => ("", sc),
    };
    let has = |m: &str| mods.split('+').any(|x| x == m);
    if mac {
        let mut out = String::new();
        for (m, sym) in [("Ctrl", "⌃"), ("Alt", "⌥"), ("Shift", "⇧"), ("Cmd", "⌘")] {
            if has(m) {
                out += sym;
            }
        }
        return out + key;
    }
    // Windows and Linux, as InDesign writes them: Ctrl (Cmd's key here) first, then Alt, Shift.
    let mut out = String::new();
    if has("Cmd") || has("Ctrl") {
        out += "Ctrl+";
    }
    for m in ["Alt", "Shift"] {
        if has(m) {
            out += m;
            out += "+";
        }
    }
    out + key
}

/// A menu entry, shared by the in-window menu bar and the native macOS menu.
#[derive(Clone, Debug)]
pub enum Item {
    Sep,
    Sub(String, Vec<Item>),
    Cmd { label: String, id: String, params: Value, shortcut: Option<&'static str> },
}

fn cmd_item(id: &str, params: Value) -> Item {
    let (label, shortcut) = match ui_label(id) {
        Some((l, sc)) => (l.to_string(), sc),
        None => match pagenor_engine::find_command(id) {
            Some(c) => (c.label.to_string(), c.shortcut),
            None => (id.to_string(), None),
        },
    };
    Item::Cmd { label, id: id.to_string(), params, shortcut }
}

fn parse_entries(entries: &[&str]) -> Vec<Item> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < entries.len() {
        let e = entries[i];
        i += 1;
        if e == "-" {
            out.push(Item::Sep);
        } else if let Some(name) = e.strip_prefix('>') {
            // Find the matching `<` (submenus nest).
            let start = i;
            let mut depth = 1;
            while i < entries.len() {
                if entries[i].starts_with('>') {
                    depth += 1;
                } else if entries[i] == "<" {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                i += 1;
            }
            let sub = parse_entries(&entries[start..i]);
            i += 1;
            out.push(Item::Sub(name.to_string(), sub));
        } else if e == "ui:window.panel" {
            let mut items: Vec<_> = crate::dock::PANEL_GROUPS
                .iter()
                .map(|(group, _, ids)| {
                    Item::Sub(
                        (*group).into(),
                        ids.iter()
                            .map(|id| {
                                let label = crate::dock::panel_entry(id).map_or_else(|| crate::dock::panel_label(id), |p| p.1);
                                Item::Cmd { label: label.into(), id: "window.panel".into(), params: json!({"panel": id}), shortcut: None }
                            })
                            .collect(),
                    )
                })
                .collect();
            items.push(Item::Sep);
            items.push(Item::Cmd { label: "Arrange Vertically".into(), id: "window.panel.stack".into(), params: Value::Null, shortcut: None });
            out.push(Item::Sub("Panels".into(), items));
        } else if e == "ui:window.brightness" {
            let items = crate::theme::Brightness::ALL
                .iter()
                .map(|b| Item::Cmd {
                    label: b.label().to_string(),
                    id: "window.brightness".into(),
                    params: json!({"brightness": b.id()}),
                    shortcut: None,
                })
                .collect();
            out.push(Item::Sub("Interface Color Theme".into(), items));
        } else {
            let (_, id) = e.split_once(':').unwrap_or(("cmd", e));
            // `id|Label|{params}`: a fixed-parameter variant of a command.
            let mut parts = id.splitn(3, '|');
            let id = parts.next().unwrap_or(id);
            match (parts.next(), parts.next().and_then(|j| serde_json::from_str::<Value>(j).ok())) {
                (Some(label), Some(params)) => {
                    let mut it = cmd_item(id, params);
                    if let Item::Cmd { label: l, .. } = &mut it {
                        *l = label.to_string();
                    }
                    out.push(it);
                }
                _ => out.push(cmd_item(id, Value::Null)),
            }
        }
    }
    out
}

/// The whole menu tree (InDesign order).
pub fn menu_tree() -> Vec<(&'static str, Vec<Item>)> {
    MENUS.iter().map(|(m, e)| (*m, parse_entries(e))).collect()
}

/// Shared dynamic history for native desktop menus and the in-window menu bar.
pub fn recent_document_items(app: &DesignApp) -> Vec<Item> {
    let rows = app.ui.recent_documents.rows(&app.session);
    if rows.is_empty() {
        return vec![Item::Cmd {
            label: "No recent documents yet.".into(),
            id: "app.openRecentDocument".into(),
            params: Value::Null,
            shortcut: None,
        }];
    }
    rows.into_iter()
        .map(|row| Item::Cmd {
            label: row.name,
            id: "app.openRecentDocument".into(),
            params: json!({"uid": row.uid, "path": row.path}),
            shortcut: None,
        })
        .collect()
}

pub fn menu_tree_for(app: &DesignApp) -> Vec<(&'static str, Vec<Item>)> {
    let mut tree = menu_tree();
    if let Some((_, entries)) = tree.iter_mut().find(|(title, _)| *title == "File") {
        for entry in entries {
            if let Item::Sub(label, children) = entry
                && label == "Open Recent"
            {
                *children = recent_document_items(app);
            }
        }
    }
    tree
}

/// A row of the macOS application menu (the menu named after the app).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMenuItem {
    /// Runs `command` (no parameters); `id` is the native menu item id, `label` goes through `i18n::tr`.
    Cmd {
        id: &'static str,
        label: &'static str,
        command: &'static str,
    },
    Sep,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
}

/// The macOS application menu. Settings… is `app.preferences`, which `native_menu_tree` leaves out of Edit.
pub const MAC_APP_MENU: &[AppMenuItem] = &[
    AppMenuItem::Cmd { id: "pagenor-about", label: "About Pagenor", command: "help.about" },
    AppMenuItem::Sep,
    AppMenuItem::Cmd { id: "pagenor-settings", label: "Settings…", command: "app.preferences" },
    AppMenuItem::Sep,
    AppMenuItem::Services,
    AppMenuItem::Sep,
    AppMenuItem::Hide,
    AppMenuItem::HideOthers,
    AppMenuItem::ShowAll,
    AppMenuItem::Sep,
    AppMenuItem::Quit,
];

/// The menu tree for the macOS menu bar: `menu_tree` without the commands `MAC_APP_MENU` holds,
/// so each command (and its shortcut) appears once.
pub fn native_menu_tree() -> Vec<(&'static str, Vec<Item>)> {
    let in_app_menu = |id: &str| MAC_APP_MENU.iter().any(|m| matches!(m, AppMenuItem::Cmd { command, .. } if *command == id));
    let mut tree = menu_tree();
    for (_, entries) in &mut tree {
        without_commands(entries, &in_app_menu);
    }
    tree
}

/// Native menu tree with Pagenor's dynamic recent documents.
pub fn native_menu_tree_for(app: &DesignApp) -> Vec<(&'static str, Vec<Item>)> {
    let mut tree = menu_tree_for(app);
    for (_, entries) in &mut tree {
        without_commands(entries, &|id| MAC_APP_MENU.iter().any(|m| matches!(m, AppMenuItem::Cmd { command, .. } if *command == id)));
    }
    tree
}

/// Drops the parameterless commands `drop` matches from `entries` (recursively), then any separator
/// the removal left at an end or next to another.
fn without_commands(entries: &mut Vec<Item>, drop: &dyn Fn(&str) -> bool) {
    let before = entries.len();
    entries.retain(|e| !matches!(e, Item::Cmd { id, params, .. } if params.is_null() && drop(id)));
    for e in entries.iter_mut() {
        if let Item::Sub(_, children) = e {
            without_commands(children, drop);
        }
    }
    if entries.len() == before {
        return;
    }
    let mut tidy: Vec<Item> = Vec::with_capacity(entries.len());
    for e in entries.drain(..) {
        if matches!(e, Item::Sep) && tidy.last().is_none_or(|l| matches!(l, Item::Sep)) {
            continue;
        }
        tidy.push(e);
    }
    if matches!(tidy.last(), Some(Item::Sep)) {
        tidy.pop();
    }
    *entries = tidy;
}

/// Check state of a toggle command (None = not a toggle).
pub fn checked(app: &DesignApp, id: &str, params: &Value) -> Option<bool> {
    Some(match id {
        "window.panel" => {
            let panel = params.get("panel").and_then(Value::as_str)?;
            if panel == "ai" && app.ui.ai.floating {
                return Some(app.ui.ai.open);
            }
            if let Some(layout) = &app.ui.docking {
                layout.contains(&panel.to_owned())
            } else {
                app.ui.open_panel.as_deref() == Some(panel)
                    || app.ui.floating.iter().any(|(id, _)| id == panel)
                    || (app.ui.dock_expanded && app.ui.dock_tab == panel)
            }
        }
        "window.ai" => app.ui.ai.open,
        "view.rulers" => app.ui.rulers,
        "view.frameEdges" => app.ui.frame_edges,
        "view.overprintPreview" => app.ui.overprint_preview,
        "view.fastDisplay" => app.ui.display_quality == pagenor_render::DisplayQuality::Fast,
        "view.typicalDisplay" => app.ui.display_quality == pagenor_render::DisplayQuality::Typical,
        "view.highQualityDisplay" => app.ui.display_quality == pagenor_render::DisplayQuality::High,
        "view.guides" => app.ui.guides,
        "view.snapToGuides" => app.ui.snap_to_guides,
        "view.snapToDocumentGrid" => app.ui.snap_to_document_grid,
        "view.smartGuides" => app.ui.smart_guides,
        "view.baselineGrid" => app.ui.baseline_grid,
        "view.documentGrid" => app.ui.document_grid,
        "view.textThreads" => app.ui.text_threads,
        "view.hiddenCharacters" => app.ui.hidden_characters,
        "view.taggedFrames" => app.ui.tagged_frames,
        "plugin.naturalSpacing" => {
            let strength = params.get("strength").and_then(Value::as_str)?;
            pagenor_engine::plugins::natural_spacing::current(&app.session) == Some(strength)
        }
        "changes.track" => app.session.active().is_some_and(|d| d.doc.settings.track_changes),
        "window.controlBar" => app.ui.control_bar,
        "window.controlBarDock" => match params.get("dock").and_then(Value::as_str) {
            Some("top") => app.ui.control_bar_dock == crate::ControlBarDock::Top,
            None | Some("bottom") => app.ui.control_bar_dock == crate::ControlBarDock::Bottom,
            Some(_) => return None,
        },
        "window.split" => app.split,
        "window.newWindow" => app.second_window,
        "view.proofColors" => app.ui.proof_colors,
        "view.flattenerPreview" => app.ui.flattener_preview,
        "view.tagMarkers" => app.ui.tag_markers,
        "view.screenMode" => {
            let mode = match params.get("mode").and_then(Value::as_str) {
                Some("normal") => crate::ScreenMode::Normal,
                Some("preview") => crate::ScreenMode::Preview,
                Some("bleed") => crate::ScreenMode::Bleed,
                Some("slug") => crate::ScreenMode::Slug,
                Some("presentation") => crate::ScreenMode::Presentation,
                _ => return None,
            };
            app.ui.screen_mode == mode
        }
        "view.rotateSpread" => match params.get("angle").and_then(Value::as_i64) {
            Some(0) => app.session.active().is_some_and(|st| st.doc.spreads.iter().all(|sp| sp.pages.first().is_none_or(|p| p.view_rotation == 0))),
            _ => return None,
        },
        "view.proofSetup" => match (params.get("target").and_then(Value::as_str), params.get("simulatePaper")) {
            (Some(t), _) => app.ui.proof_setup.target.id() == t,
            (None, Some(_)) => app.ui.proof_setup.simulate_paper,
            _ => return None,
        },
        "edit.dynamicSpelling" => app.ui.dynamic_spelling,
        "preflight.live" => app.ui.live_preflight,
        "app.language" => app.ui.language == params.get("lang").and_then(Value::as_str).unwrap_or(""),
        "app.flattener" => app.ui.flattener == params.get("preset").and_then(Value::as_str).unwrap_or(""),
        "window.taskBar" => app.ui.task_bar,
        "window.taskBarPin" => app.ui.task_bar_pin.is_some(),
        "window.toolsDoubleColumn" => app.ui.tools_double_column,
        "window.panelsDoubleColumn" => app.ui.panels_double_column,
        "view.togglePreview" => app.ui.screen_mode == crate::ScreenMode::Preview,
        "view.togglePresentation" => app.ui.screen_mode == crate::ScreenMode::Presentation,
        "window.brightness" => params.get("brightness").and_then(Value::as_str) == Some(app.ui.brightness.id()),
        "type.storyDirection" => {
            let st = app.session.active()?;
            let sid = st
                .selection
                .text
                .map(|t| t.story)
                .or_else(|| st.selection.items.iter().find_map(|i| st.doc.item(*i)?.text_frame().map(|t| t.story)))?;
            st.doc.story(sid)?.vertical == params.get("vertical").and_then(Value::as_bool)?
        }
        _ => return None,
    })
}

/// Enablement for menu display (UI commands need a document unless they're app/window-level).
pub fn menu_enabled(app: &DesignApp, id: &str) -> bool {
    if id == "app.insertIndentToHere" {
        return enabled(app, "text.insert");
    }
    if id == "edit.paste" && app.services.request_paste.is_some() {
        return app.session.active().is_some();
    }
    if id == "app.graphicCell" {
        return enabled(app, "table.placeGraphic");
    }
    if matches!(id, "view.goBack" | "view.goForward") {
        return crate::canvas::can_go_through_history(app, if id == "view.goBack" { -1 } else { 1 });
    }
    if matches!(id, "app.justificationDialog" | "app.keepOptionsDialog") {
        return enabled(app, "type.para");
    }
    if id == "app.openRecentDocument" {
        return !app.ui.recent_documents.rows(&app.session).is_empty();
    }
    if matches!(id, "window.minimize" | "window.maximize" | "window.close" | "window.drag" | "window.resize") {
        return app.custom_titlebar;
    }

    if id == "help.about" || id == "help.app" {
        return true;
    }
    if let Some(key) = id.strip_prefix("help.") {
        return pagenor_engine::links::get(key).is_some();
    }
    if ui_label(id).is_some() {
        return app.session.active().is_some() || id.starts_with("app.") || id.starts_with("window.");
    }
    enabled(app, id)
}

/// Close document `index` (the active one when `None`) the way the user asks for it: with the
/// tab's ×, File ▸ Close or its shortcut. A document with unsaved changes asks first, because
/// closing also discards its recovery data. Scripts and agents use `file.close`, which never asks.
pub fn close_document(app: &mut DesignApp, index: Option<usize>) {
    let Some(i) = index.or(app.session.active_index()) else { return };
    match app.session.documents().get(i) {
        Some(d) if d.is_dirty() => {
            app.ui.dialog = Some(crate::dialogs::Dialog::new("closeDocument", json!({"uid": d.uid, "title": d.title(), "discard": false})));
        }
        _ => {
            let _ = app.run("file.close", json!({"index": i}));
        }
    }
}

/// A menu item was chosen. An engine command whose label ends in "…" and that takes parameters
/// opens a dialog built from its parameter documentation (see [`crate::dialogs::command_fields`]).
pub fn activate(app: &mut DesignApp, id: &str, params: &Value) {
    if params.is_null() && id == "swatch.addColorTheme" {
        crate::dialogs::open_color_theme(app, json!({}));
        return;
    }
    if params.is_null()
        && let Some(page) = crate::effects_dialog::page_of_command(id)
    {
        crate::effects_dialog::open(app, page);
        return;
    }
    if params.is_null() && id == "edit.paste" && (app.session.wants_text() || app.services.request_paste.is_some()) {
        // User Paste must read the system clipboard before the engine can choose a payload.
        // Explicit app.run/engine calls with no text keep their internal-clipboard semantics.
        app.queue_clipboard_paste();
        return;
    }
    if params.is_null() && id == "file.close" {
        close_document(app, None);
        return;
    }
    if params.is_null() && id == "layout.documentSetup" {
        crate::dialogs::open_document_setup(app);
        return;
    }
    if params.is_null() && id == "file.print" {
        crate::dialogs::open_print(app);
        return;
    }
    if params.is_null() && id == "layout.section" {
        crate::section_options::open(app);
        return;
    }
    if params.is_null() && id == "layout.pages.move" {
        let pages = app.session.active().and_then(|st| crate::panels::pages::selected_pages(app, &st.doc)).filter(|p| !p.is_empty());
        if let Some(pages) = pages {
            crate::dialogs::open_move_pages(app, &pages);
        } else {
            let uid = app.session.active().map(|st| st.uid);
            crate::dialogs::cancel(app);
            app.ui.dialog = Some(crate::dialogs::Dialog::new("cmd:layout.pages.move", json!({"documentUid":uid})));
        }
        return;
    }
    if params.is_null() && id == "layout.pages.applyParent" {
        crate::dialogs::open_apply_master(app, &[]);
        return;
    }
    if params.is_null() && id == "layout.pages.insert" {
        let cur = crate::canvas::current_page(app).unwrap_or(0);
        crate::dialogs::open_insert_pages(app, cur);
        return;
    }
    if params.is_null() && id == "layout.createGuides" {
        crate::dialogs::open_create_guides(app);
        return;
    }
    if params.is_null() && id == "layout.marginsAndColumns" {
        crate::dialogs::open_margins_and_columns(app);
        return;
    }
    if params.is_null() && id == "object.textFrameOptions" {
        crate::dialogs::open_text_frame_options(app);
        return;
    }
    // New Paragraph/Character Style…: the style options for the new style.
    if params.is_null() && matches!(id, "style.paragraph.create" | "style.character.create") {
        crate::dialogs::open_new_style(app, id == "style.paragraph.create");
        return;
    }
    // Paragraph/Character Style Options…: those of the selected text's style.
    if params.is_null() && matches!(id, "style.paragraph.edit" | "style.character.edit") {
        let para = id == "style.paragraph.edit";
        let cur = crate::panels::text_attrs(app).and_then(|a| a[if para { "paragraphStyle" } else { "characterStyle" }].as_str().map(str::to_string));
        if let Some(name) = cur {
            crate::dialogs::open_style_options(app, para, &name);
            return;
        }
    }
    if params.is_null()
        && ui_label(id).is_none()
        && let Some(c) = pagenor_engine::find_command(id)
        && !crate::dialogs::command_fields(c.params).is_empty()
        && (c.label.ends_with('…') || crate::dialogs::command_fields(c.params).iter().any(|f| !f.optional))
    {
        app.ui.dialog = Some(crate::dialogs::Dialog::new(&format!("cmd:{id}"), json!({})));
        return;
    }
    let p = if params.is_null() { json!({}) } else { params.clone() };
    let _ = app.run(id, p);
}

/// A native menu bar item was chosen (macOS): like [`activate`], except that the menu bar takes
/// ⌘A, ⌘C, ⌘X, ⌘V, ⌘Z and ⇧⌘Z before the window sees them, so while a text field has keyboard
/// focus, Select All, Copy, Cut, Paste, Undo and Redo act on that field, as in any Mac app.
pub fn activate_native(app: &mut DesignApp, ctx: &egui::Context, id: &str, params: &Value) {
    if id == "app.insertIndentToHere" && (ctx.text_edit_focused() || app.ui.dialog.is_some()) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if id == "app.quit" {
        app.finish_canvas_input_before_quit(ctx);
    }
    if !(ctx.text_edit_focused() && params.is_null() && forward_to_text_field(app, ctx, id)) {
        activate(app, id, params);
    }
}

/// Whether a native menu bar item can be chosen: as in the in-window menus, but the editing
/// commands a focused text field takes are always available to it.
pub fn native_menu_enabled(app: &DesignApp, ctx: &egui::Context, id: &str) -> bool {
    if id == "app.insertIndentToHere" && (ctx.text_edit_focused() || app.ui.dialog.is_some()) {
        return false;
    }
    (ctx.text_edit_focused() && TEXT_FIELD_COMMANDS.contains(&id)) || menu_enabled(app, id)
}

/// The editing commands a focused text field takes from the native menu bar.
const TEXT_FIELD_COMMANDS: [&str; 6] = ["edit.selectAll", "edit.copy", "edit.cut", "edit.paste", "edit.undo", "edit.redo"];

/// Hand a standard editing command to the focused text field as next frame's input; false when
/// `id` isn't one of them.
fn forward_to_text_field(app: &mut DesignApp, ctx: &egui::Context, id: &str) -> bool {
    let key = |key: egui::Key, modifiers: egui::Modifiers| {
        [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers })
    };
    match id {
        "edit.selectAll" => app.synthetic.extend(key(egui::Key::A, egui::Modifiers::COMMAND)),
        "edit.undo" => app.synthetic.extend(key(egui::Key::Z, egui::Modifiers::COMMAND)),
        "edit.redo" => app.synthetic.extend(key(egui::Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT)),
        "edit.copy" => app.synthetic.push(egui::Event::Copy),
        "edit.cut" => app.synthetic.push(egui::Event::Cut),
        // Only the integration reads the system clipboard: it answers with an `Event::Paste`.
        "edit.paste" => ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste),
        _ => return false,
    }
    ctx.request_repaint();
    true
}

/// A menu button whose popup stays within the viewport and scrolls when needed.
/// All menu buttons share this wrapper, including workspace, zoom and panel menus.
pub fn menu_button<'a, R>(
    ui: &mut egui::Ui,
    atoms: impl egui::IntoAtoms<'a>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    use egui::containers::menu::{MenuButton, MenuConfig};

    // A menu opens from a button already shown in the previous frame. Base its height on
    // that anchor, not the popup's eventual position, so placement cannot oscillate.
    let button = ui.ctx().read_response(ui.next_auto_id()).map(|response| response.rect);
    let max_height = menu_max_height(ui, button);
    let contents = |ui: &mut egui::Ui| {
        // Override the popup's initial available height, including when it opens upwards.
        ui.set_max_height(max_height);
        let mut scroll = egui::ScrollArea::vertical().max_height(max_height).min_scrolled_height(1.0);
        if ui.is_sizing_pass() {
            // Closing and reopening a menu starts at its first command again.
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show(ui, add_contents).inner
    };
    // Scrollbar clicks must not dismiss the popup; command rows close it explicitly.
    let config = MenuConfig::find(ui).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let (response, inner) = if egui::containers::menu::is_in_menu(ui) {
        clipped_submenu(ui, atoms, config, contents)
    } else {
        MenuButton::new(atoms).config(config).ui(ui, contents)
    };
    egui::InnerResponse { response, inner: inner.map(|response| response.inner) }
}

/// The tallest menu that fits on either side of its anchor, including the popup frame.
fn menu_max_height(ui: &egui::Ui, button: Option<egui::Rect>) -> f32 {
    let screen = ui.ctx().content_rect();
    let space = match button {
        // Submenus open beside their row, aligned with its top or bottom.
        Some(rect) if egui::containers::menu::is_in_menu(ui) => (screen.bottom() - rect.top()).max(rect.bottom() - screen.top()),
        Some(rect) => (screen.bottom() - rect.bottom()).max(rect.top() - screen.top()),
        None => screen.height(),
    };
    let chrome = egui::Frame::menu(ui.style()).total_margin().sum().y + 8.0;
    (space.min(screen.height()) - chrome).max(1.0)
}

/// egui's submenu hover test uses the full row rect, even outside a scroll area's clip.
fn clipped_submenu<'a, R>(
    ui: &mut egui::Ui,
    atoms: impl egui::IntoAtoms<'a>,
    config: egui::containers::menu::MenuConfig,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::Response, Option<egui::InnerResponse<R>>) {
    use egui::containers::menu::{MenuState, SubMenu, SubMenuButton};

    let id = SubMenu::id_from_widget_id(ui.next_auto_id());
    let open = MenuState::from_ui(ui, |state, _| state.open_item == Some(id));
    let inactive = ui.style().visuals.widgets.inactive;
    if open {
        ui.style_mut().visuals.widgets.inactive = ui.style().visuals.widgets.open;
    }
    let button = SubMenuButton::new(atoms).config(config);
    let response = ui.add(button.button);
    ui.style_mut().visuals.widgets.inactive = inactive;
    let clip = ui.clip_rect();
    if !response.rect.intersect(clip).is_positive() {
        if open {
            MenuState::from_ui(ui, |state, _| state.open_item = None);
        }
        return (response, None);
    }
    // Undo the half-spacing expansion used by SubMenu::show after clamping to the clip.
    let hover_margin = ui.spacing().item_spacing / 2.0;
    let mut clipped = response.clone();
    clipped.rect = response.rect.expand2(hover_margin).intersect(clip).shrink2(hover_margin);
    clipped.interact_rect = response.interact_rect.intersect(clip);
    let inner = button.sub_menu.show(ui, &clipped, contents);
    (response, inner)
}

/// The menu bar contents (inside the app bar; macOS uses the native menu instead).
pub fn menu_bar(app: &mut DesignApp, ui: &mut egui::Ui) {
    let lang = app.ui.language.clone();
    let mut menus = menu_tree_for(app);
    if crate::i18n::is_rtl(&lang) {
        menus.reverse();
    }
    for (menu, entries) in menus {
        menu_button(ui, crate::rtl::widget(ui, crate::i18n::tr(&lang, menu)), |ui| menu_column(app, ui, &[(menu, entries)]));
    }
}

/// One menu's rows, as the menu bar and the canvas context menus show them: runs of items, each
/// with the menu path its rows are hidden by (Edit › Menus).
fn menu_column<P: AsRef<str>>(app: &mut DesignApp, ui: &mut egui::Ui, runs: &[(P, Vec<Item>)]) {
    let lang = app.ui.language.clone();
    let rtl = crate::i18n::is_rtl(&lang);
    if rtl {
        ui.set_max_width(320.0);
    }
    ui.with_layout(egui::Layout::top_down_justified(if rtl { egui::Align::Max } else { egui::Align::Min }), |ui| {
        ui.set_min_width(240.0);
        let mut hidden = 0;
        for (path, items) in runs {
            hidden += menu_items(app, ui, items, path.as_ref());
        }
        if hidden > 0 && !app.ui.show_full_menus {
            ui.separator();
            if ui.button(crate::rtl::widget(ui, crate::i18n::tr(&lang, "Show All Menu Items"))).clicked() {
                app.ui.show_full_menus = true;
            }
        }
    });
}

/// What a right-click on the canvas opens a menu for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMenu {
    /// The selected objects.
    Object,
    /// The text being edited with the Type tool.
    Text,
    /// The page or pasteboard, where nothing was hit.
    Canvas,
}

// Canvas context menus, in the menu bar's entry syntax; `menu:Menu/Submenu` inserts that menu bar
// submenu as it is.
const CONTEXT_OBJECT: &[&str] = &[
    "cmd:edit.undo",
    "cmd:edit.redo",
    "-",
    "cmd:edit.cut",
    "cmd:edit.copy",
    "cmd:edit.paste",
    "cmd:edit.pasteInto",
    "cmd:edit.pasteInPlace",
    "cmd:edit.duplicate",
    "cmd:edit.clear",
    "-",
    ">Transform",
    "cmd:transform.rotate|Rotate 90° Clockwise|{\"angle\": -90}",
    "cmd:transform.rotate|Rotate 90° Counterclockwise|{\"angle\": 90}",
    "cmd:transform.rotate|Rotate 180°|{\"angle\": 180}",
    "-",
    "cmd:transform.flip|Flip Horizontal|{\"axis\": \"horizontal\"}",
    "cmd:transform.flip|Flip Vertical|{\"axis\": \"vertical\"}",
    "-",
    "cmd:transform.clear",
    "<",
    "menu:Object/Arrange",
    "menu:Object/Select",
    "-",
    "cmd:object.group",
    "cmd:object.ungroup",
    "cmd:object.lock",
    "cmd:object.unlockAll",
    "cmd:object.hide",
    "cmd:object.showAll",
    "-",
];
/// Added to the object menu when a graphic frame is selected.
const CONTEXT_FITTING: &[&str] = &["menu:Object/Fitting"];
const CONTEXT_OBJECT_TAIL: &[&str] = &["menu:Object/Content", "menu:Object/Effects"];
/// Added to the object menu when a text frame is selected.
const CONTEXT_TEXT_FRAME: &[&str] = &["-", "cmd:type.fillWithPlaceholder", "cmd:object.textFrameOptions"];
const CONTEXT_TEXT: &[&str] = &[
    "cmd:edit.cut",
    "cmd:edit.copy",
    "cmd:edit.paste",
    "cmd:edit.pasteWithoutFormatting",
    "-",
    "menu:Type/Insert Special Character",
    "menu:Type/Insert White Space",
    "menu:Type/Insert Break Character",
    "cmd:type.fillWithPlaceholder",
    "-",
    "menu:Type/Change Case",
    "-",
    "ui:view.hiddenCharacters",
    "ui:app.storyEditor",
    "-",
    "cmd:edit.selectAll",
];
const CONTEXT_CANVAS: &[&str] = &[
    "cmd:edit.undo",
    "cmd:edit.redo",
    "-",
    "cmd:edit.paste",
    "cmd:edit.pasteInPlace",
    "-",
    "ui:view.zoomIn",
    "ui:view.zoomOut",
    "ui:view.fitPage",
    "ui:view.fitSpread",
    "ui:view.actualSize",
    "-",
    "ui:view.rulers",
    "menu:View/Grids & Guides",
    "-",
    "cmd:edit.selectAll",
];

/// The menu-bar path context menu rows are keyed by (Edit › Menus doesn't list them); rows
/// inserted with `menu:` keep their menu bar path.
const CONTEXT_PATH: &str = "Context";

/// The entries of a canvas context menu for the current selection.
fn context_entries(app: &DesignApp, kind: ContextMenu) -> Vec<&'static str> {
    match kind {
        ContextMenu::Object => {
            let (graphic, text) = app.session.active().map_or((false, false), |st| {
                let items = || st.selection.items.iter().filter_map(|i| st.doc.item(*i));
                (items().any(|it| matches!(it.content, pagenor_doc::Content::Graphic(_))), items().any(|it| it.is_text_frame()))
            });
            let mut v = CONTEXT_OBJECT.to_vec();
            if graphic || text {
                v.extend(CONTEXT_FITTING);
            }
            v.extend(CONTEXT_OBJECT_TAIL);
            if text {
                v.extend(CONTEXT_TEXT_FRAME);
            }
            v
        }
        ContextMenu::Text => CONTEXT_TEXT.to_vec(),
        ContextMenu::Canvas => CONTEXT_CANVAS.to_vec(),
    }
}

/// Parses context menu entries: the menu bar's syntax plus `menu:Menu/Submenu` (not inside a `>`
/// submenu). Returns runs of items with the menu path they are hidden by: `Context`, or for an
/// inserted submenu its menu bar menu, so hiding a row in the menu bar hides it here too.
fn context_parse(entries: &[&str]) -> Vec<(String, Vec<Item>)> {
    let tree = menu_tree();
    let mut out = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    for e in entries {
        if let Some(path) = e.strip_prefix("menu:") {
            out.push((CONTEXT_PATH.to_owned(), parse_entries(&std::mem::take(&mut run))));
            let menu = path.rsplit_once('/').map_or(path, |(menu, _)| menu);
            out.push((menu.to_owned(), menu_bar_submenu(&tree, path).into_iter().collect()));
        } else {
            run.push(e);
        }
    }
    out.push((CONTEXT_PATH.to_owned(), parse_entries(&run)));
    out
}

/// The menu bar's submenu at `Menu/Submenu`.
fn menu_bar_submenu(tree: &[(&str, Vec<Item>)], path: &str) -> Option<Item> {
    let (menu, sub) = path.split_once('/')?;
    tree.iter().find(|(m, _)| *m == menu)?.1.iter().find(|it| matches!(it, Item::Sub(name, _) if name == sub)).cloned()
}

/// A canvas context menu: the menu bar's rows (labels, shortcuts, check marks, greyed when they
/// can't run), scrolling when taller than the window.
pub fn context_menu(app: &mut DesignApp, ui: &mut egui::Ui, kind: ContextMenu) {
    let runs = context_parse(&context_entries(app, kind));
    let max_height = menu_max_height(ui, None);
    let mut scroll = egui::ScrollArea::vertical().max_height(max_height).min_scrolled_height(1.0);
    if ui.is_sizing_pass() {
        scroll = scroll.vertical_scroll_offset(0.0);
    }
    scroll.show(ui, |ui| menu_column(app, ui, &runs));
}

/// The key a menu item is hidden by (Edit › Menus).
pub fn menu_key(menu: &str, label: &str) -> String {
    format!("{menu}/{label}")
}

/// Draws a menu's items; returns how many were hidden.
fn menu_items(app: &mut DesignApp, ui: &mut egui::Ui, items: &[Item], path: &str) -> usize {
    let mut hidden = 0;
    for it in items {
        match it {
            Item::Sep => {
                ui.separator();
            }
            Item::Sub(name, children) => {
                let sub = format!("{path}/{name}");
                let shown = crate::i18n::tr(&app.ui.language, name).to_owned();
                menu_button(ui, crate::rtl::widget(ui, shown), |ui| {
                    hidden += menu_items(app, ui, children, &sub);
                });
            }
            Item::Cmd { label, .. } if !app.ui.show_full_menus && app.ui.hidden_menu_items.contains(&menu_key(path, label)) => hidden += 1,
            Item::Cmd { label, id, params, shortcut: _ } => {
                let label = crate::i18n::tr(&app.ui.language, label);
                let text = match checked(app, id, params) {
                    Some(true) => format!("✓ {label}"),
                    Some(false) => format!("   {label}"),
                    None => label.to_owned(),
                };
                let mut b = egui::Button::new(crate::rtl::widget(ui, text));
                if let Some(sc) = shortcut_of(app, id) {
                    b = b.shortcut_text(shortcut_text(&sc));
                }
                if ui.add_enabled(menu_enabled(app, id), b).clicked() {
                    activate(app, id, params);
                    ui.close();
                }
            }
        }
    }
    hidden
}

/// Every menu item as (menu path, label), for Edit › Menus.
pub fn all_menu_items() -> Vec<(String, String)> {
    fn walk(items: &[Item], path: &str, out: &mut Vec<(String, String)>) {
        for it in items {
            match it {
                Item::Sub(name, children) => walk(children, &format!("{path}/{name}"), out),
                Item::Cmd { label, .. } => out.push((path.to_string(), label.clone())),
                Item::Sep => {}
            }
        }
    }
    let mut out = Vec::new();
    for (menu, entries) in menu_tree() {
        walk(&entries, menu, &mut out);
    }
    out
}

fn parse_shortcut(sc: &str) -> Option<(egui::Modifiers, egui::Key)> {
    parse_shortcut_for(sc, cfg!(target_os = "macos"))
}

fn parse_shortcut_for(sc: &str, mac: bool) -> Option<(egui::Modifiers, egui::Key)> {
    let mut m = egui::Modifiers::NONE;
    let mut key = None;
    for part in sc.split('+').filter(|s| !s.is_empty()) {
        match part {
            "Cmd" => m.command = true,
            "Shift" => m.shift = true,
            "Alt" => m.alt = true,
            "Ctrl" if mac => m.ctrl = true,
            "Ctrl" => m.command = true,
            "=" => key = Some(egui::Key::Equals),
            "-" => key = Some(egui::Key::Minus),
            "[" => key = Some(egui::Key::OpenBracket),
            "]" => key = Some(egui::Key::CloseBracket),
            ";" => key = Some(egui::Key::Semicolon),
            "'" => key = Some(egui::Key::Quote),
            "," => key = Some(egui::Key::Comma),
            "." => key = Some(egui::Key::Period),
            "\\" => key = Some(egui::Key::Backslash),
            "Delete" => key = Some(egui::Key::Delete),
            k => key = egui::Key::from_name(k),
        }
    }
    if sc.ends_with("+-") || sc == "-" {
        key = Some(egui::Key::Minus);
    }
    key.map(|k| (m, k))
}

/// Command is the portable primary accelerator. On macOS Control is independent;
/// Windows/Linux report Control both as `ctrl` and `command`.
fn shortcut_modifiers_match(required: egui::Modifiers, actual: egui::Modifiers, mac: bool) -> bool {
    required.command == (actual.command || (!mac && actual.ctrl))
        && required.ctrl == (mac && actual.ctrl)
        && required.shift == actual.shift
        && required.alt == actual.alt
}

/// Resolve punctuation accelerators without changing text input or logical letters.
/// Some layouts report `:` for the physical period key. Letters (including Dvorak
/// V/W on punctuation positions) must keep their logical shortcut meaning.
fn accelerator_key(key: egui::Key, physical: Option<egui::Key>, modifiers: egui::Modifiers, mac: bool) -> egui::Key {
    let name = key.name();
    let letter = name.len() == 1 && name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
    if !(modifiers.command || (!mac && modifiers.ctrl)) || modifiers.alt || letter {
        return key;
    }
    match physical {
        Some(k @ (egui::Key::Comma | egui::Key::Period | egui::Key::Semicolon)) => k,
        _ => key,
    }
}

/// The command a paste event stands for besides plain Paste. egui-winit turns every ⌘+V chord into
/// `Event::Paste` with the clipboard's text and drops the key press, so the shortcut table never
/// sees Paste in Place's chord; the modifiers held when it went down tell them apart. `None` when
/// the chord is another one, or the native menu's accelerator takes it.
#[cfg(not(target_arch = "wasm32"))]
pub fn paste_chord_command(app: &DesignApp, modifiers: egui::Modifiers) -> Option<&'static str> {
    let id = "edit.pasteInPlace";
    if app.native_menu && !app.ui.shortcuts.contains_key(id) {
        return None;
    }
    let (m, k) = shortcut_of(app, id).as_deref().and_then(parse_shortcut)?;
    (k == egui::Key::V && shortcut_modifiers_match(m, modifiers, cfg!(target_os = "macos"))).then_some(id)
}

/// Global keyboard shortcuts: menu commands and single-key tool shortcuts.
pub fn shortcuts(app: &mut DesignApp, ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    if quit_shortcut(app, ctx) {
        return;
    }
    // Presentation can retain the previous canvas/text-field focus although controls are
    // hidden. Consume Esc before routing it to any tool or hidden text editor.
    if app.ui.screen_mode == ScreenMode::Presentation
        && app.ui.dialog.is_none()
        && app.ui.palette.is_none()
        && let Some(modifiers) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key: egui::Key::Escape, pressed: true, repeat: false, modifiers, .. } => Some(*modifiers),
                _ => None,
            })
        })
    {
        ctx.input_mut(|i| i.consume_key(modifiers, egui::Key::Escape));
        let _ = app.run("view.togglePresentation", json!({}));
        return;
    }
    if app.ui.flyout.is_some() && app.ui.dialog.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        app.ui.flyout = None;
        return;
    }
    // Only a focused text field takes the keys: the canvas (or a button) having focus after a click
    // must not swallow tool shortcuts until Esc clears it.
    // An open canvas context menu takes the keys (Escape closes it), as a native menu would.
    if ctx.text_edit_focused()
        || app.ui.dialog.is_some()
        || app.ui.palette.is_some()
        || crate::chrome::search_had_focus(ctx)
        || crate::chrome::zoom_takes_keyboard(ctx)
        || app.canvas_composing(ctx)
        || crate::canvas::context_menu_open(ctx)
    {
        return;
    }
    let typing = app.session.wants_text();
    let events = ctx.input(|i| i.events.clone());
    let layout_text = typing && events.iter().any(|e| matches!(e, egui::Event::Text(t) if !t.is_empty()));
    // Order idle object-selection keys together: canvas would otherwise replay an
    // earlier Escape after the menu's later Select All. Keep mixed input, gestures
    // and UI-owned keys on their existing paths.
    let ordered_selection_keys = !typing
        && app.session.tool_id() == "selection"
        && !app.session.tool_busy()
        && app.session.active().is_some_and(|st| st.interaction.is_none())
        && app.canvas_rect.is_some()
        && app.view().is_some()
        && !app.split
        && !app.second_window
        && ctx.memory(|m| m.top_modal_layer().is_none())
        && !egui::Popup::is_any_open(ctx)
        && ctx.input(|i| i.raw.focused && !i.pointer.any_down())
        && events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, repeat: false, .. }))
        && {
            let shortcuts = effective_shortcuts(app);
            events.iter().enumerate().all(|(index, e)| match e {
                egui::Event::ModifiersChanged(_) | egui::Event::Key { pressed: false, .. } => true,
                egui::Event::Key { key, modifiers, pressed: true, repeat: false, .. } => {
                    let command = shortcuts.iter().find(|(_, sc)| {
                        parse_shortcut(sc).is_some_and(|(m, k)| k == *key && shortcut_modifiers_match(m, *modifiers, cfg!(target_os = "macos")))
                    });
                    if let Some((id, _)) = command {
                        *key != egui::Key::Escape && matches!(id.as_str(), "edit.selectAll" | "edit.deselectAll")
                    } else {
                        // eframe emits this unbound modifier key in addition to ModifiersChanged.
                        (*key == egui::Key::ControlLeft && modifiers.ctrl)
                            || (*modifiers == egui::Modifiers::NONE
                                && (*key == egui::Key::Escape || pagenor_tools::tool_for_shortcut(key.name()) == Some("selection")))
                    }
                }
                // Web emits Text before Key; winit emits Key before Text. Admit
                // only the text paired with an otherwise-unbound plain Selection key.
                egui::Event::Text(text) if matches!(text.as_str(), "v" | "V") => {
                    let before = events.iter().take(index).rev().find(|e| !matches!(e, egui::Event::ModifiersChanged(_)));
                    let after = events.iter().skip(index.saturating_add(1)).find(|e| !matches!(e, egui::Event::ModifiersChanged(_)));
                    before.into_iter().chain(after).any(|e| {
                        let egui::Event::Key { key: egui::Key::V, modifiers, pressed: true, repeat: false, .. } = e else { return false };
                        *modifiers == egui::Modifiers::NONE
                            && pagenor_tools::tool_for_shortcut("V") == Some("selection")
                            && !shortcuts.iter().any(|(_, sc)| {
                                parse_shortcut(sc)
                                    .is_some_and(|(m, k)| k == egui::Key::V && shortcut_modifiers_match(m, *modifiers, cfg!(target_os = "macos")))
                            })
                    })
                }
                _ => false,
            })
        };
    let mut handled_escapes = Vec::new();
    let mut consumed_shortcuts = Vec::new();
    for (index, e) in events.into_iter().enumerate() {
        let egui::Event::Key { key, physical_key, pressed: true, modifiers, repeat: false, .. } = e else { continue };
        // Option/AltGr may produce a character in the selected layout. That character
        // belongs to text entry, rather than an Alt shortcut sharing its physical key.
        if layout_text && modifiers.alt && !modifiers.mac_cmd {
            continue;
        }
        let shortcut_key = accelerator_key(key, physical_key, modifiers, cfg!(target_os = "macos"));
        // Command shortcuts.
        let mut fired: Option<String> = None;
        let all = effective_shortcuts(app);
        for (id, sc) in &all {
            let id = id.as_str();
            if let Some((m, k)) = parse_shortcut(sc)
                && k == shortcut_key
                && shortcut_modifiers_match(m, modifiers, cfg!(target_os = "macos"))
                && (m.command || m.ctrl || m.alt || !typing)
                && !(id == "edit.clear" && typing)
                && (id != "object.textFrameOptions" || enabled(app, id))
            {
                // Single-key shortcuts (W) only when not typing.
                if !m.command && !m.ctrl && !m.alt && !m.shift && typing {
                    continue;
                }
                if id == "edit.clear" || (typing && matches!(id, "edit.copy" | "edit.cut" | "edit.paste" | "edit.pasteInPlace")) {
                    continue; // Handled by the active tool / text clipboard events.
                }
                fired = Some(id.to_string());
                break;
            }
        }
        if let Some(id) = fired {
            if app.native_shortcuts.contains(&id) && !app.ui.shortcuts.contains_key(&id) && shortcut_key == key {
                continue; // The native menu handles it.
            }
            // The opening shortcut belongs to this action, not to a newly opened dialog.
            consumed_shortcuts.push((modifiers, key));
            // Like choosing the menu item: "…" commands open their dialog.
            activate(app, &id, &Value::Null);
            continue;
        }
        if ordered_selection_keys && key == egui::Key::Escape {
            // Use the same tool action/fallback as canvas, including an empty selection.
            let vi = app.view_info();
            let handled = app.session.tool_key(pagenor_tools::ToolKey::Escape, pagenor_tools::Mods::default(), vi).unwrap_or(false);
            if !handled {
                let _ = app.run("edit.deselectAll", json!({}));
            }
            app.after_engine();
            handled_escapes.push(index);
            continue;
        }
        // Tool shortcuts (single keys, Shift+key).
        if !typing && !modifiers.command && !modifiers.ctrl && !modifiers.alt {
            let name = key.name();
            let sc = if modifiers.shift { format!("Shift+{name}") } else { name.to_string() };
            if let Some(tool) = pagenor_tools::tool_for_shortcut(&sc) {
                log::debug!("tool shortcut {sc} -> {tool}");
                if std::env::var_os("PAGENOR_DEBUG_KEYS").is_some() {
                    eprintln!("tool shortcut {sc} ({key:?}, {modifiers:?}) -> {tool}");
                }
                app.select_tool(tool);
            } else if key == egui::Key::Escape && app.session.tool_id() != "selection" && !app.session.tool_busy() {
                app.select_tool("selection");
            }
        }
    }
    if !handled_escapes.is_empty() {
        ctx.input_mut(|i| {
            let mut index = 0;
            i.events.retain(|_| {
                let keep = handled_escapes.binary_search(&index).is_err();
                index += 1;
                keep
            });
        });
    }
    // Escape indices refer to the original event list. Consume command keys only
    // after removing those Escapes, before the canvas or newly opened UI sees them.
    if !consumed_shortcuts.is_empty() {
        ctx.input_mut(|i| {
            for (modifiers, key) in consumed_shortcuts {
                i.consume_key(modifiers, key);
            }
        });
    }
}

/// Quit remains available during composition. AppKit/winit can consume its key-down
/// to commit a dead key; macOS still forwards the Command key-up. Only this lifecycle
/// action uses that fallback, and request_quit is idempotent with native menu delivery.
#[cfg(not(target_arch = "wasm32"))]
fn quit_shortcut(app: &mut DesignApp, ctx: &egui::Context) -> bool {
    if app.ui.dialog.is_some() || !ctx.input(|i| i.focused) {
        return false;
    }
    let Some((required, quit_key)) = effective_shortcuts(app).iter().find(|(id, _)| id == "app.quit").and_then(|(_, sc)| parse_shortcut(sc)) else {
        return false;
    };
    // Alt/AltGr layout characters and unmodified letters retain text ownership.
    if !required.command && !required.ctrl {
        return false;
    }
    let matches = |event: &egui::Event| {
        matches!(event, egui::Event::Key { key, pressed, repeat: false, modifiers, .. }
            if *key == quit_key
                && (*pressed || (cfg!(target_os = "macos") && app.native_menu))
                && shortcut_modifiers_match(required, *modifiers, cfg!(target_os = "macos")))
    };
    if !ctx.input(|i| i.events.iter().any(matches)) {
        return false;
    }
    ctx.input_mut(|i| i.events.retain(|e| !matches(e)));
    activate_native(app, ctx, "app.quit", &Value::Null);
    true
}

/// Quick Apply (⌘Return): the document's styles and every command, searched by name.
pub fn palette(app: &mut DesignApp, ctx: &egui::Context) {
    let Some(mut q) = app.ui.palette.clone() else { return };
    let mut close = false;
    let mut run: Option<(String, Value)> = None;
    egui::Modal::new(egui::Id::new("palette")).show(ctx, |ui| {
        ui.set_width(480.0);
        let r = ui.add(
            egui::TextEdit::singleline(&mut q)
                .hint_text(crate::rtl::widget(ui, crate::i18n::tr(&app.ui.language, "Search styles and commands…")))
                .desired_width(f32::INFINITY),
        );
        r.request_focus();
        let items = quick_apply_items(&app.session, &q);
        let enter = ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: false, modifiers, .. } if !modifiers.command && !modifiers.ctrl && !modifiers.alt)
            })
        });
        egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
            for (i, it) in items.iter().enumerate() {
                let mut b = egui::Button::new(it.label.as_str()).frame(false);
                if let Some(sc) = &it.shortcut {
                    b = b.shortcut_text(shortcut_text(sc));
                } else if !it.kind.is_empty() {
                    b = b.shortcut_text(it.kind);
                }
                let size = egui::vec2(460.0, 22.0);
                let row = ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center).with_main_align(egui::Align::Min), |ui| {
                    ui.add(b.min_size(size))
                });
                if row.inner.clicked() || (i == 0 && enter) {
                    run = Some((it.id.clone(), it.params.clone()));
                }
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
    });
    app.ui.palette = if close || run.is_some() { None } else { Some(q) };
    if let Some((id, params)) = run {
        let _ = app.run(&id, params);
    }
}

/// One Quick Apply entry: a style to apply or a command to run.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickItem {
    pub label: String,
    pub id: String,
    pub params: Value,
    pub shortcut: Option<String>,
    /// "Paragraph Style", "Character Style", "Object Style", or "" for commands.
    pub kind: &'static str,
}

/// Quick Apply matches (styles first, as InDesign lists them), at most 14.
pub fn quick_apply_items(session: &pagenor_engine::Session, query: &str) -> Vec<QuickItem> {
    let ql = query.to_lowercase();
    let hit = |label: &str, id: &str| quick_match(&ql, &[label, id]);
    let mut out = Vec::new();
    if let Some(st) = session.active() {
        let styles = &st.doc.styles;
        let mut add = |name: &str, id: &str, kind: &'static str| {
            if name.starts_with('[') || !hit(name, "") {
                return;
            }
            out.push(QuickItem { label: name.to_string(), id: id.into(), params: json!({"name": name}), shortcut: None, kind });
        };
        for p in &styles.paragraph {
            add(&p.name, "style.paragraph.apply", "Paragraph Style");
        }
        for c in &styles.character {
            add(&c.name, "style.character.apply", "Character Style");
        }
        for o in &styles.object {
            add(&o.name, "style.object.apply", "Object Style");
        }
    }
    // Styles need a query, else they would crowd out the commands.
    if ql.is_empty() {
        out.clear();
    }
    let commands = quick_commands().filter(|(id, l, _)| hit(l, id)).map(|(id, l, sc)| QuickItem {
        label: l.to_string(),
        id: id.to_string(),
        params: json!({}),
        shortcut: sc.map(str::to_string),
        kind: "",
    });
    out.extend(commands);
    out.truncate(14);
    out
}

/// The commands Quick Apply and the application bar's search find: (id, label, default shortcut).
fn quick_commands() -> impl Iterator<Item = (&'static str, &'static str, Option<&'static str>)> {
    pagenor_engine::command_specs()
        .iter()
        .filter(|c| !c.menu.is_empty() || c.shortcut.is_some())
        .map(|c| (c.id, c.label, c.shortcut))
        .chain(UI_COMMANDS.iter().map(|c| (c.0, c.1, c.2)))
}

/// Whether any of `texts` contains the lowercased query (an empty query matches everything).
fn quick_match(query_lower: &str, texts: &[&str]) -> bool {
    query_lower.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(query_lower))
}

/// The application bar's search: the commands whose label in the interface language, English
/// label or id contains `query`, labelled in the interface language with the shortcut in effect.
/// Nothing for an empty query; at most 14.
pub fn command_search(app: &DesignApp, query: &str) -> Vec<QuickItem> {
    let ql = query.trim().to_lowercase();
    if ql.is_empty() {
        return Vec::new();
    }
    let lang = app.ui.language.as_str();
    let mut out: Vec<QuickItem> = Vec::new();
    for (id, label, _) in quick_commands() {
        let shown = crate::i18n::tr(lang, label);
        if out.len() >= 14 || out.iter().any(|it| it.id == id) || !quick_match(&ql, &[shown, label, id]) {
            continue;
        }
        out.push(QuickItem { label: shown.to_string(), id: id.to_string(), params: Value::Null, shortcut: shortcut_of(app, id), kind: "" });
    }
    out
}

#[cfg(test)]
mod tests {
    /// The entries (command ids) of a menu bar menu, submenus included.
    fn menu_ids(title: &str) -> Vec<&'static str> {
        let items = MENUS.iter().find(|(t, _)| *t == title).map(|(_, items)| *items).unwrap_or_default();
        items.iter().filter_map(|e| e.split_once(':').map(|(_, rest)| rest.split('|').next().unwrap_or(rest))).collect()
    }

    #[test]
    fn view_items_are_in_the_view_menu_as_in_indesign() {
        let (view, typ) = (menu_ids("View"), menu_ids("Type"));
        for id in [
            "view.rotateSpread",
            "view.proofSetup",
            "view.proofColors",
            "view.flattenerPreview",
            "view.separations",
            "view.taggedFrames",
            "view.tagMarkers",
        ] {
            assert!(view.contains(&id), "{id} is in View");
            assert!(!typ.contains(&id), "{id} isn't in Type");
        }
        // Screen Mode and Extras are View submenus; Show Hidden Characters stays in Type.
        assert!(view.contains(&"view.screenMode") && view.contains(&"view.frameEdges"));
        assert!(typ.contains(&"view.hiddenCharacters") && !view.contains(&"view.hiddenCharacters"));
        // W still toggles Normal / Preview without a menu entry.
        assert_eq!(ui_label("view.togglePreview").and_then(|c| c.1), Some("W"));
    }

    #[test]
    fn screen_mode_menu_checks_the_current_mode() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let mode = |app: &DesignApp, m: &str| checked(app, "view.screenMode", &json!({ "mode": m }));
        assert_eq!((mode(&app, "normal"), mode(&app, "preview")), (Some(true), Some(false)));
        app.ui.screen_mode = crate::ScreenMode::Preview;
        assert_eq!((mode(&app, "normal"), mode(&app, "preview")), (Some(false), Some(true)));
    }

    fn dialog_control(app: &mut crate::DesignApp, method: &str, params: Value) -> Value {
        let (request, _reply) = crate::control::ControlRequest::new(method, params);
        let crate::control::Outcome::Done(response) = crate::control::handle(app, &egui::Context::default(), &request) else {
            panic!("dialog command must finish without a screenshot");
        };
        assert_eq!(response["ok"], true, "{method}: {response}");
        response["result"].clone()
    }

    fn app_with_mixed_column_rules() -> (crate::DesignApp, [pagenor_doc::ItemId; 2]) {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let frames = [20, 260].map(|x| {
            let frame = app.run("frame.create", json!({"rect": [x, 20, x + 220, 220], "content": "text"})).unwrap();
            pagenor_doc::ItemId(frame["id"].as_u64().unwrap())
        });
        app.run(
            "object.textFrameOptions",
            json!({"ids": [frames[0]], "columns": 3, "gutter": 18, "inset": [2, 4, 6, 8], "verticalJustification": "center",
                "columnRule": false, "columnRuleWeight": 1, "columnRuleColor": "[Black]", "columnRuleTint": 0.5,
                "columnRuleTopInset": 2, "columnRuleBottomInset": 3, "columnRuleOffset": 4}),
        )
        .unwrap();
        app.run(
            "object.textFrameOptions",
            json!({"ids": [frames[1]], "columns": 2, "gutter": 12, "inset": [10, 20, 30, 40], "verticalJustification": "bottom",
                "columnRule": true, "columnRuleWeight": 4, "columnRuleColor": "[Paper]", "columnRuleTint": 0.25,
                "columnRuleTopInset": 5, "columnRuleBottomInset": 6, "columnRuleOffset": 7}),
        )
        .unwrap();
        app.run("selection.set", json!({"ids": frames})).unwrap();
        (app, frames)
    }

    fn text_frame_dialog_harness(mut app: crate::DesignApp) -> egui_kittest::Harness<'static, crate::DesignApp> {
        activate(&mut app, "object.textFrameOptions", &Value::Null);
        let mut fonts_installed = false;
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(800.0, 800.0)).build_ui_state(
            move |ui, app| {
                if fonts_installed {
                    crate::dialogs::show(app, ui.ctx());
                } else {
                    crate::theme::install_fonts(ui.ctx(), "en");
                    ui.ctx().request_repaint();
                    fonts_installed = true;
                }
            },
            app,
        );
        harness.run();
        harness
    }

    fn assert_text_frame_edit_roundtrips(
        app: &mut crate::DesignApp,
        before: &pagenor_doc::Document,
        expected: &pagenor_doc::Document,
        selection: &pagenor_doc::Selection,
        undo_len: usize,
    ) {
        let st = app.session.doc().unwrap();
        assert_eq!(*st.doc, *expected, "only the explicitly edited properties may change");
        assert_eq!(st.selection, *selection);
        assert_eq!(st.history.undo.len(), undo_len + 1, "one confirmation is one undo step for both frames");
        app.run("edit.undo", json!({})).unwrap();
        let st = app.session.doc().unwrap();
        assert_eq!(*st.doc, *before);
        assert_eq!(st.selection, *selection);
        assert_eq!(st.history.undo.len(), undo_len);
        app.run("edit.redo", json!({})).unwrap();
        let st = app.session.doc().unwrap();
        assert_eq!(*st.doc, *expected);
        assert_eq!(st.selection, *selection);
        assert_eq!(st.history.undo.len(), undo_len + 1);
    }

    #[test]
    fn mixed_column_rules_survive_no_edit_and_widget_edits_undo() {
        use egui_kittest::kittest::Queryable;

        for toggles in 0..=2 {
            let (app, frames) = app_with_mixed_column_rules();
            let st = app.session.doc().unwrap();
            let before = st.doc.clone();
            let selection = st.selection.clone();
            let revision = st.revision;
            let undo_len = st.history.undo.len();
            let mut harness = text_frame_dialog_harness(app);
            for _ in 0..toggles {
                harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Insert Column Rule").click();
                harness.run();
            }
            // Confirm through the actual dialog's keyboard path, including the no-edit case.
            harness.key_press(egui::Key::Enter);
            harness.run();
            assert!(harness.state().ui.dialog.is_none());
            if toggles == 0 {
                let st = harness.state().session.doc().unwrap();
                assert!(std::sync::Arc::ptr_eq(&st.doc, &before));
                assert_eq!(st.selection, selection);
                assert_eq!(st.revision, revision);
                assert_eq!(st.history.undo.len(), undo_len);
            } else {
                let mut expected = (*before).clone();
                for id in frames {
                    expected.item_mut(id).unwrap().text_frame_mut().unwrap().options.column_rule = toggles == 1;
                }
                assert_text_frame_edit_roundtrips(harness.state_mut(), &before, &expected, &selection, undo_len);
            }
        }
    }

    #[test]
    fn mixed_text_frame_widget_edits_preserve_other_fields_and_inset_edges() {
        use egui_kittest::kittest::Queryable;

        for (label, field, intermediate, final_value) in [
            ("Number of columns", "columns", "4", "3"),
            ("Gutter", "gutter", "19 pt", "18 pt"),
            ("Top", "insetTop", "7 pt", "2 pt"),
            ("Left", "insetLeft", "9 pt", "4 pt"),
            ("Bottom", "insetBottom", "11 pt", "6 pt"),
            ("Right", "insetRight", "13 pt", "8 pt"),
        ] {
            let (app, frames) = app_with_mixed_column_rules();
            let st = app.session.doc().unwrap();
            let before = st.doc.clone();
            let selection = st.selection.clone();
            let undo_len = st.history.undo.len();
            let mut harness = text_frame_dialog_harness(app);
            harness.get_by_role_and_label(egui::accesskit::Role::TextInput, label).click();
            harness.run();
            // A changed value followed by the original value must remain an explicit edit.
            for value in [intermediate, final_value] {
                harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
                harness.run();
                harness.get_by_role_and_label(egui::accesskit::Role::TextInput, label).type_text(value);
                harness.run();
            }
            assert_eq!(harness.state().ui.dialog.as_ref().unwrap().fields[field], json!(final_value));
            harness.key_press(egui::Key::Enter);
            harness.run();
            assert!(harness.state().ui.dialog.is_none());
            let mut expected = (*before).clone();
            for id in frames {
                let options = &mut expected.item_mut(id).unwrap().text_frame_mut().unwrap().options;
                match field {
                    "columns" => options.columns = 3,
                    "gutter" => options.gutter = 18.0,
                    "insetTop" => options.inset[0] = 2.0,
                    "insetLeft" => options.inset[1] = 4.0,
                    "insetBottom" => options.inset[2] = 6.0,
                    "insetRight" => options.inset[3] = 8.0,
                    _ => panic!("unexpected widget field: {field}"),
                }
            }
            assert_text_frame_edit_roundtrips(harness.state_mut(), &before, &expected, &selection, undo_len);
        }
    }

    #[test]
    fn mixed_text_frame_control_no_edit_preserves_layout_and_redo_history() {
        let (mut app, frames) = app_with_mixed_column_rules();
        app.run("object.textFrameOptions", json!({"ids": [frames[0]], "columns": 4})).unwrap();
        app.run("edit.undo", json!({})).unwrap();
        let st = app.session.doc().unwrap();
        let before = st.doc.clone();
        let selection = st.selection.clone();
        let revision = st.revision;
        let undo_len = st.history.undo.len();
        let redo_len = st.history.redo.len();
        assert!(redo_len > 0);
        for explicit_open in [false, true] {
            if explicit_open {
                dialog_control(&mut app, "ui.dialog.open", json!({"id": "textFrameOptions", "fields": {}}));
            } else {
                activate(&mut app, "object.textFrameOptions", &Value::Null);
            }
            assert_eq!(dialog_control(&mut app, "ui.dialog.confirm", json!({})), Value::Null);
            assert!(app.ui.dialog.is_none());
            let st = app.session.doc().unwrap();
            assert!(std::sync::Arc::ptr_eq(&st.doc, &before));
            assert_eq!(st.selection, selection);
            assert_eq!(st.revision, revision);
            assert_eq!(st.history.undo.len(), undo_len);
            assert_eq!(st.history.redo.len(), redo_len);
        }
        app.run("edit.redo", json!({})).unwrap();
        let mut expected = (*before).clone();
        expected.item_mut(frames[0]).unwrap().text_frame_mut().unwrap().options.columns = 4;
        assert_eq!(*app.session.doc().unwrap().doc, expected);
    }

    #[test]
    fn mixed_text_frame_control_set_and_open_apply_only_explicit_fields_and_undo() {
        for (field, value) in [
            ("columns", json!(3)),
            ("gutter", json!("18 pt")),
            ("verticalJustification", json!("center")),
            ("insetTop", json!("2 pt")),
            ("insetLeft", json!("4 pt")),
            ("insetBottom", json!("6 pt")),
            ("insetRight", json!("8 pt")),
            ("columnRule", json!(false)),
            ("columnRuleWeight", json!("1 pt")),
            ("columnRuleColor", json!("[Black]")),
            ("columnRuleTint", json!("50")),
            ("columnRuleTopInset", json!("2 pt")),
            ("columnRuleBottomInset", json!("3 pt")),
            ("columnRuleOffset", json!("4 pt")),
        ] {
            for explicit_open in [false, true] {
                let (mut app, frames) = app_with_mixed_column_rules();
                let st = app.session.doc().unwrap();
                let before = st.doc.clone();
                let selection = st.selection.clone();
                let undo_len = st.history.undo.len();
                // Each explicit value equals A's displayed value; B still needs that property set.
                let dialog = if explicit_open {
                    let mut fields = serde_json::Map::new();
                    fields.insert(field.into(), value.clone());
                    dialog_control(&mut app, "ui.dialog.open", json!({"id": "textFrameOptions", "fields": fields}))
                } else {
                    activate(&mut app, "object.textFrameOptions", &Value::Null);
                    dialog_control(&mut app, "ui.dialog.set", json!({"field": field, "value": value}))
                };
                assert_eq!(dialog["fields"][field], value, "control responses retain the field-map shape");
                dialog_control(&mut app, "ui.dialog.confirm", json!({}));
                let mut expected = (*before).clone();
                for id in frames {
                    let options = &mut expected.item_mut(id).unwrap().text_frame_mut().unwrap().options;
                    match field {
                        "columns" => options.columns = 3,
                        "gutter" => options.gutter = 18.0,
                        "verticalJustification" => options.vertical_justification = pagenor_doc::VerticalJustification::Center,
                        "insetTop" => options.inset[0] = 2.0,
                        "insetLeft" => options.inset[1] = 4.0,
                        "insetBottom" => options.inset[2] = 6.0,
                        "insetRight" => options.inset[3] = 8.0,
                        "columnRule" => options.column_rule = false,
                        "columnRuleWeight" => options.column_rule_weight = 1.0,
                        "columnRuleColor" => options.column_rule_color = "[Black]".into(),
                        "columnRuleTint" => options.column_rule_tint = 0.5,
                        "columnRuleTopInset" => options.column_rule_top_inset = 2.0,
                        "columnRuleBottomInset" => options.column_rule_bottom_inset = 3.0,
                        "columnRuleOffset" => options.column_rule_offset = 4.0,
                        _ => panic!("unexpected test field: {field}"),
                    }
                }
                assert_text_frame_edit_roundtrips(&mut app, &before, &expected, &selection, undo_len);
            }
        }
    }

    #[test]
    fn mixed_text_frame_open_numeric_seeds_preserve_omitted_edges_and_point_units() {
        let (mut app, frames) = app_with_mixed_column_rules();
        let st = app.session.doc().unwrap();
        let before = st.doc.clone();
        let selection = st.selection.clone();
        let undo_len = st.history.undo.len();
        dialog_control(
            &mut app,
            "ui.dialog.open",
            json!({"id": "textFrameOptions", "fields": {"columns": 4, "gutter": 24, "insetTop": 7, "insetRight": 11,
                "verticalJustification": "justify", "columnRule": true, "columnRuleWeight": 2, "columnRuleColor": "[Paper]",
                "columnRuleTint": 60, "columnRuleTopInset": 7, "columnRuleBottomInset": 8, "columnRuleOffset": -3}}),
        );
        dialog_control(&mut app, "ui.dialog.confirm", json!({}));
        let mut expected = (*before).clone();
        for id in frames {
            let options = &mut expected.item_mut(id).unwrap().text_frame_mut().unwrap().options;
            options.columns = 4;
            options.gutter = 24.0;
            options.inset[0] = 7.0;
            options.inset[3] = 11.0;
            options.vertical_justification = pagenor_doc::VerticalJustification::Justify;
            options.column_rule = true;
            options.column_rule_weight = 2.0;
            options.column_rule_color = "[Paper]".into();
            options.column_rule_tint = 0.6;
            options.column_rule_top_inset = 7.0;
            options.column_rule_bottom_inset = 8.0;
            options.column_rule_offset = -3.0;
        }
        assert_text_frame_edit_roundtrips(&mut app, &before, &expected, &selection, undo_len);
    }

    #[test]
    fn control_open_keeps_other_dialog_seed_behavior() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        dialog_control(
            &mut app,
            "ui.dialog.open",
            json!({"id": "frameSize", "fields": {"spread": 0, "x": 40, "y": 30, "width": "10p0", "height": "5p0", "shape": "rectangle", "content": "text"}}),
        );
        let created = dialog_control(&mut app, "ui.dialog.confirm", json!({}));
        let id = pagenor_doc::ItemId(created["id"].as_u64().unwrap());
        let after = app.session.doc().unwrap().doc.clone();
        assert_eq!(after.item(id).unwrap().bounds(), pagenor_geom::Rect::new(40.0, 30.0, 160.0, 90.0));
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(*app.session.doc().unwrap().doc, *before);
        app.run("edit.redo", json!({})).unwrap();
        assert_eq!(*app.session.doc().unwrap().doc, *after);
    }

    #[test]
    fn mixed_text_frame_legacy_scalar_inset_set_and_open_preserve_other_fields() {
        for open_with_scalar in [false, true] {
            let (mut app, frames) = app_with_mixed_column_rules();
            let st = app.session.doc().unwrap();
            let before = st.doc.clone();
            let selection = st.selection.clone();
            let undo_len = st.history.undo.len();
            if open_with_scalar {
                dialog_control(&mut app, "ui.dialog.open", json!({"id": "textFrameOptions", "fields": {"inset": "0p6"}}));
            } else {
                activate(&mut app, "object.textFrameOptions", &Value::Null);
                dialog_control(&mut app, "ui.dialog.set", json!({"field": "inset", "value": "0p6"}));
            }
            // The existing explicit scalar takes precedence even beside a per-edge edit.
            dialog_control(&mut app, "ui.dialog.set", json!({"field": "insetTop", "value": "99 pt"}));
            dialog_control(&mut app, "ui.dialog.confirm", json!({}));
            let mut expected = (*before).clone();
            for id in frames {
                expected.item_mut(id).unwrap().text_frame_mut().unwrap().options.inset = [6.0; 4];
            }
            assert_text_frame_edit_roundtrips(&mut app, &before, &expected, &selection, undo_len);
        }
    }

    #[test]
    fn text_frame_dialog_preserves_existing_settings_and_applies_column_rules() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        let frame = app.session.execute("frame.create", &json!({"rect": [20, 20, 220, 220], "content": "text"})).unwrap();
        let id = pagenor_doc::ItemId(frame["id"].as_u64().unwrap());
        app.session.doc_mut().unwrap().selection = pagenor_doc::Selection::items(vec![id]);
        app.run("object.textFrameOptions", json!({"columns": 3, "gutter": 18, "inset": [2, 4, 6, 8], "verticalJustification": "center"})).unwrap();
        let before = app.session.doc().unwrap().doc.clone();
        activate(&mut app, "object.textFrameOptions", &Value::Null);
        crate::dialogs::confirm(&mut app).unwrap();
        assert_eq!(*app.session.doc().unwrap().doc, *before, "opening and confirming must not reset a frame");
        activate(&mut app, "object.textFrameOptions", &Value::Null);
        dialog_control(&mut app, "ui.dialog.set", json!({"field": "columnRule", "value": true}));
        dialog_control(&mut app, "ui.dialog.set", json!({"field": "columnRuleWeight", "value": "2 pt"}));
        crate::dialogs::confirm(&mut app).unwrap();
        let options = &app.session.doc().unwrap().doc.item(id).unwrap().text_frame().unwrap().options;
        assert!(options.column_rule);
        assert_eq!(options.column_rule_weight, 2.0);
        assert_eq!(options.inset, [2.0, 4.0, 6.0, 8.0]);
        assert_eq!(options.columns, 3);
    }

    #[test]
    fn command_search_matches_labels_in_the_interface_language() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.ui.language = "de".into();
        let items = command_search(&app, "gruppieren");
        let group = items.iter().find(|i| i.id == "object.group").unwrap();
        assert_eq!(group.label, "Gruppieren");
        assert_eq!(group.shortcut.as_deref(), Some("Cmd+G"));
        assert!(command_search(&app, "group").iter().any(|i| i.id == "object.group"), "English labels match too");
        assert!(command_search(&app, "  ").is_empty());
        assert!(command_search(&app, "e").len() <= 14);
    }

    #[test]
    fn escape_and_shift_w_leave_presentation_for_the_previous_mode() {
        // Presentation hides every control, so the keyboard must get out of it (#493).
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        app.session.execute("frame.create", &json!({"rect": [36, 36, 300, 200], "content": "graphic"})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        let key = |k: egui::Key, modifiers: egui::Modifiers| {
            vec![
                egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers },
                egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers },
            ]
        };
        let selected = |app: &crate::DesignApp| app.session.active().map(|d| d.selection.items.len()).unwrap_or(0);
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        app.run("view.screenMode", json!({"mode": "preview"})).unwrap();
        app.select_tool("rectangleFrame");
        assert_eq!(selected(&app), 1, "the new frame is selected");

        frame(&mut app, key(egui::Key::W, egui::Modifiers::SHIFT));
        assert_eq!(app.ui.screen_mode, ScreenMode::Presentation, "Shift+W enters Presentation");
        assert_eq!(app.session.tool_id(), "rectangleFrame", "Shift+W is not a tool shortcut");
        frame(&mut app, key(egui::Key::Escape, egui::Modifiers::NONE));
        assert_eq!(app.ui.screen_mode, ScreenMode::Preview, "Esc returns to the mode Presentation was entered from");
        assert_eq!(app.session.tool_id(), "rectangleFrame", "Esc only left Presentation");
        assert_eq!(selected(&app), 1, "Esc only left Presentation");

        frame(&mut app, key(egui::Key::W, egui::Modifiers::SHIFT));
        frame(&mut app, key(egui::Key::W, egui::Modifiers::SHIFT));
        assert_eq!(app.ui.screen_mode, ScreenMode::Preview, "Shift+W leaves Presentation for the previous mode");

        app.run("view.screenMode", json!({"mode": "presentation"})).unwrap();
        frame(&mut app, key(egui::Key::W, egui::Modifiers::NONE));
        assert_eq!(app.ui.screen_mode, ScreenMode::Normal, "W from any mode but Normal goes to Normal");

        // Outside Presentation, Esc keeps its usual meaning.
        frame(&mut app, key(egui::Key::Escape, egui::Modifiers::NONE));
        assert_eq!(app.ui.screen_mode, ScreenMode::Normal);
        assert_eq!(app.session.tool_id(), "selection");
    }

    use super::*;

    #[test]
    fn project_help_works_without_a_document_and_unconfigured_links_do_not_open() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        assert!(menu_enabled(&app, "help.github"));
        assert!(menu_enabled(&app, "help.issues"));
        assert!(menu_enabled(&app, "help.about"));
        assert!(!menu_enabled(&app, "help.discord"));
        run_ui(&mut app, "help.github", &json!({})).unwrap().unwrap();
        assert_eq!(app.ui.pending_urls, [pagenor_engine::links::GITHUB]);
        app.ui.pending_urls.clear();
        assert!(run_ui(&mut app, "help.discord", &json!({})).unwrap().is_err());
        assert!(run_ui(&mut app, "help.app", &json!({"app": "other-app"})).unwrap().is_err());
        assert!(app.ui.pending_urls.is_empty());
    }

    #[test]
    fn mac_settings_follow_about_in_the_app_menu_and_leave_edit() {
        let pos = |command: &str| MAC_APP_MENU.iter().position(|m| matches!(m, AppMenuItem::Cmd { command: c, .. } if *c == command));
        let (Some(about), Some(settings)) = (pos("help.about"), pos("app.preferences")) else { panic!("About and Settings are in the app menu") };
        assert!(about < settings);
        assert_eq!(MAC_APP_MENU.get(settings - 1), Some(&AppMenuItem::Sep));
        assert_eq!(MAC_APP_MENU.get(settings + 1), Some(&AppMenuItem::Sep));
        let label = |command: &str| {
            MAC_APP_MENU.iter().find_map(|m| match m {
                AppMenuItem::Cmd { label, command: c, .. } if *c == command => Some(*label),
                _ => None,
            })
        };
        assert_eq!(label("app.preferences"), Some("Settings…"));
        assert_ne!(crate::i18n::tr("de", "Settings…"), "Settings…");
        let ids = MAC_APP_MENU.iter().filter_map(|m| if let AppMenuItem::Cmd { id, .. } = m { Some(*id) } else { None }).collect::<Vec<_>>();
        assert!(ids.iter().enumerate().all(|(i, id)| !ids[..i].contains(id)), "native ids are unique: {ids:?}");

        let edit = |tree: Vec<(&'static str, Vec<Item>)>| {
            let mut out = Vec::new();
            walk(&tree.into_iter().find(|(t, _)| *t == "Edit").map(|(_, e)| e).unwrap_or_default(), &mut out);
            out.into_iter().map(|(_, id, _)| id).collect::<Vec<_>>()
        };
        assert!(edit(menu_tree()).iter().any(|id| id == "app.preferences"), "the in-window Edit menu keeps Preferences");
        let native = native_menu_tree();
        let mut all = Vec::new();
        for (_, entries) in &native {
            walk(entries, &mut all);
        }
        assert!(!all.iter().any(|(_, id, _)| id == "app.preferences"), "the macOS menu bar has Settings only in the app menu");
        assert!(edit(native_menu_tree()).iter().any(|id| id == "app.keyboardShortcuts"));
        for (title, entries) in &native {
            assert!(!matches!(entries.first(), Some(Item::Sep)) && !matches!(entries.last(), Some(Item::Sep)), "{title}: separator at an end");
            assert!(entries.windows(2).all(|w| !matches!(w, [Item::Sep, Item::Sep])), "{title}: doubled separator");
        }
    }
    fn walk(items: &[Item], out: &mut Vec<(String, String, Value)>) {
        for it in items {
            match it {
                Item::Sub(_, c) => walk(c, out),
                Item::Cmd { label, id, params, .. } => out.push((label.clone(), id.clone(), params.clone())),
                Item::Sep => {}
            }
        }
    }

    #[test]
    fn formatting_affects_text_sends_swatches_to_the_text() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let r = app.run("frame.create", json!({"rect": [72, 72, 300, 200], "content": "text", "text": "words", "caret": false})).unwrap();
        let (fid, sid) = (r["id"].as_u64().unwrap(), r["story"].as_u64().unwrap());
        app.run("selection.set", json!({"ids": [fid]})).unwrap();
        let text_fill = |app: &crate::DesignApp| {
            let st = app.session.active().unwrap().doc.story(pagenor_doc::StoryId(sid)).unwrap().clone();
            st.char_format_at(2).over.fill.clone()
        };
        let frame_fill = |app: &crate::DesignApp| app.session.active().unwrap().doc.item(pagenor_doc::ItemId(fid)).unwrap().fill.swatch.clone();
        assert!(!crate::panels::colors_affect_text(&app));
        app.run("swatch.create", json!({"name": "Cyan", "color": {"c": 100, "m": 0, "y": 0, "k": 0}})).unwrap();
        crate::panels::apply_swatch(&mut app, false, "Cyan", None).unwrap();
        assert_eq!(frame_fill(&app), "Cyan");
        assert_eq!(text_fill(&app), None);
        let r = run_ui(&mut app, "app.formattingAffectsText", &json!({})).unwrap().unwrap();
        assert_eq!(r["on"], true, "toggles on");
        assert!(crate::panels::colors_affect_text(&app));
        app.run("swatch.create", json!({"name": "Magenta", "color": {"c": 0, "m": 100, "y": 0, "k": 0}})).unwrap();
        crate::panels::apply_swatch(&mut app, false, "Magenta", Some(0.5)).unwrap();
        assert_eq!(frame_fill(&app), "Cyan", "the frame is left alone");
        assert_eq!(text_fill(&app).as_deref(), Some("Magenta"));
        assert_eq!(crate::panels::color_target(&mut app).map(|t| (t.0, t.1)), Some(("Magenta".to_string(), 0.5)));
    }

    #[test]
    fn transform_menu_items_open_their_dialogs() {
        for id in ["transform.move", "transform.scale", "transform.rotate", "transform.shear"] {
            let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            activate(&mut app, id, &Value::Null);
            let dialog = app.ui.dialog.as_ref().map(|d| d.id.clone());
            assert_eq!(dialog.as_deref(), Some(format!("cmd:{id}").as_str()), "{id} opens its dialog");
        }
    }

    #[test]
    fn snap_preferences_are_a_command() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let r = run_ui(&mut app, "view.snapPreferences", &json!({"smartSpacing": false, "zone": 8})).unwrap().unwrap();
        assert_eq!(r["smartSpacing"], false);
        assert_eq!(r["alignEdges"], true, "unnamed switches keep their value");
        assert_eq!(r["zone"], 8.0);
        assert!(!app.ui.smart_spacing && (app.ui.snap_zone - 8.0).abs() < 1e-9);
        let r = run_ui(&mut app, "view.snapPreferences", &json!({"zone": -3})).unwrap().unwrap();
        assert_eq!(r["zone"], 0.0, "a negative zone turns snapping off");
    }

    #[test]
    fn normalized_punctuation_dispatches_and_consumes_the_original_key() {
        for typing in [false, true] {
            let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({})).unwrap();
            let frame = app.run("frame.create", json!({"rect":[72,72,300,400],"content":"text","text":"Keyboard text"})).unwrap();
            if typing {
                app.run("tool.select", json!({"tool":"type"})).unwrap();
                app.run("text.select", json!({"story":frame["story"],"anchor":0,"focus":0})).unwrap();
            }
            app.run("type.char", json!({"attrs":{"size":12.0}})).unwrap();
            app.native_shortcuts.insert("type.sizeUp".into());
            let ctx = egui::Context::default();
            let modifiers = if cfg!(target_os = "macos") {
                egui::Modifiers { command: true, mac_cmd: true, shift: true, ..Default::default() }
            } else {
                egui::Modifiers { command: true, ctrl: true, shift: true, ..Default::default() }
            };
            let raw = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Colon,
                    physical_key: Some(egui::Key::Period),
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let mut output = ctx.run_ui(raw, |ui| shortcuts(&mut app, ui.ctx()));
            output.textures_delta.clear();
            assert_eq!(app.run("type.selectionAttrs", json!({})).unwrap()["chars"]["size"], 14.0, "typing={typing}");
            assert!(
                !ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Colon, .. }))),
                "consume the original key, not its normalized match"
            );
            assert_eq!(app.session.doc().unwrap().doc.stories.values().next().unwrap().text, "Keyboard text");
        }
    }

    #[test]
    fn punctuation_accelerators_preserve_layout_letters_and_text() {
        use egui::Key::*;
        for mac in [true, false] {
            let m = egui::Modifiers { command: mac, ctrl: !mac, shift: true, ..Default::default() };
            for (logical, physical, expected) in
                [(Colon, Period, Period), (Semicolon, Comma, Comma), (Colon, Semicolon, Semicolon), (V, Period, V), (W, Comma, W)]
            {
                assert_eq!(accelerator_key(logical, Some(physical), m, mac), expected);
            }
            assert_eq!(accelerator_key(Colon, None, m, mac), Colon);
            let plain = egui::Modifiers { shift: false, ..m };
            assert_eq!(accelerator_key(Semicolon, Some(Comma), plain, mac), Comma);
            assert_eq!(accelerator_key(Semicolon, Some(Semicolon), plain, mac), Semicolon);
            assert_eq!(accelerator_key(Colon, Some(Period), egui::Modifiers { alt: true, ..m }, mac), Colon);
            assert_eq!(accelerator_key(Equals, Some(CloseBracket), egui::Modifiers::NONE, mac), Equals);
            let (required, key) = parse_shortcut_for("Cmd+Shift+.", mac).unwrap();
            assert_eq!(accelerator_key(Colon, Some(Period), m, mac), key);
            assert!(shortcut_modifiers_match(required, m, mac));
        }
    }

    #[test]
    fn platform_shortcuts_leave_mac_system_keys_free() {
        let app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let keys = effective_shortcuts(&app);
        if cfg!(target_os = "macos") {
            assert_eq!(shortcut_of(&app, "app.preferences").as_deref(), Some("Cmd+,"));
            assert_eq!(shortcut_of(&app, "view.frameEdges").as_deref(), Some("Ctrl+Cmd+H"));
            assert!(!keys.iter().any(|(_, sc)| sc == "Cmd+H" || sc == "Cmd+K" || sc == "Cmd+M" || sc == "Cmd+Alt+H"));
        } else {
            assert_eq!(shortcut_of(&app, "app.preferences").as_deref(), Some("Cmd+K"));
            assert_eq!(shortcut_of(&app, "view.frameEdges").as_deref(), Some("Cmd+H"));
        }
        assert!(parse_shortcut(SETTINGS_SHORTCUT).is_some());
        assert!(parse_shortcut(EDGES_SHORTCUT).is_some());
    }

    #[test]
    fn indent_to_here_shortcut_rebind_clear_and_native_focus_keep_text_ownership() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        assert!(!menu_enabled(&app, "app.insertIndentToHere"));
        app.run("file.new", json!({})).unwrap();
        let story = app.run("frame.create", json!({"rect":[36,36,300,200],"content":"text","text":"ab"})).unwrap()["story"].clone();
        app.run("text.select", json!({"story":story,"anchor":1,"focus":1})).unwrap();
        let text = |app: &mut DesignApp| app.run("story.get", json!({"story":story})).unwrap()["text"].as_str().unwrap().to_owned();
        let press = |app: &mut DesignApp, key, modifiers| {
            native_frame(app, &ctx, vec![Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }], None);
            native_frame(app, &ctx, vec![Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers }], None);
        };
        let command = Modifiers { command: true, mac_cmd: cfg!(target_os = "macos"), ctrl: !cfg!(target_os = "macos"), ..Modifiers::NONE };
        native_frame(&mut app, &ctx, vec![], None);
        native_frame(&mut app, &ctx, vec![], None);
        let owners: Vec<_> = effective_shortcuts(&app).into_iter().filter(|(_, s)| s == "Cmd+\\").map(|(id, _)| id).collect();
        assert_eq!(owners, vec!["app.insertIndentToHere"]);
        assert!(menu_enabled(&app, "app.insertIndentToHere"));
        let undo = app.session.active().unwrap().history.undo.len();
        press(&mut app, Key::Backslash, command);
        assert_eq!(text(&mut app), format!("a{}b", pagenor_doc::story::INDENT_HERE));
        assert_eq!(app.session.active().unwrap().history.undo.len(), undo + 1);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(text(&mut app), "ab");
        app.run("window.setShortcut", json!({"id":"app.insertIndentToHere","shortcut":"Cmd+Alt+Shift+9"})).unwrap();
        press(&mut app, Key::Backslash, command);
        assert_eq!(text(&mut app), "ab");
        press(&mut app, Key::Num9, Modifiers { alt: true, shift: true, ..command });
        assert_eq!(text(&mut app).matches(pagenor_doc::story::INDENT_HERE).count(), 1);
        app.run("window.setShortcut", json!({"id":"app.insertIndentToHere","shortcut":""})).unwrap();
        let before = text(&mut app);
        press(&mut app, Key::Num9, Modifiers { alt: true, shift: true, ..command });
        assert_eq!(text(&mut app), before);
        app.ui.dialog = Some(crate::dialogs::Dialog::new("justification", json!({})));
        assert!(!native_menu_enabled(&app, &ctx, "app.insertIndentToHere"));
        activate_native(&mut app, &ctx, "app.insertIndentToHere", &Value::Null);
        assert_eq!(text(&mut app), before);
        app.ui.dialog = None;
        app.ui.palette = Some("marker search".into());
        for _ in 0..3 {
            native_frame(&mut app, &ctx, vec![], None);
        }
        assert!(ctx.text_edit_focused());
        assert!(!native_menu_enabled(&app, &ctx, "app.insertIndentToHere"));
        activate_native(&mut app, &ctx, "app.insertIndentToHere", &Value::Null);
        assert_eq!(text(&mut app), before);
    }

    #[test]
    fn custom_shortcuts_override_defaults() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        assert_eq!(shortcut_of(&app, "app.preferences").as_deref(), Some(SETTINGS_SHORTCUT));
        let r = run_ui(&mut app, "window.setShortcut", &json!({"id": "app.preferences", "shortcut": "Cmd+Alt+Shift+9"})).unwrap().unwrap();
        assert_eq!(r["shortcut"], "Cmd+Alt+Shift+9");
        assert!(effective_shortcuts(&app).contains(&("app.preferences".into(), "Cmd+Alt+Shift+9".into())));
        // Taking another command's keys reports the conflict.
        let r = run_ui(&mut app, "window.setShortcut", &json!({"id": "app.palette", "shortcut": "Cmd+Alt+Shift+9"})).unwrap().unwrap();
        assert_eq!(r["conflicts"], json!(["app.preferences"]));
        run_ui(&mut app, "window.setShortcut", &json!({"id": "app.palette", "shortcut": ""})).unwrap().unwrap();
        assert_eq!(shortcut_of(&app, "app.palette"), None);
        assert!(run_ui(&mut app, "window.setShortcut", &json!({"id": "app.palette", "shortcut": "Cmd+Nope"})).unwrap().is_err());
        run_ui(&mut app, "window.resetShortcuts", &json!({})).unwrap().unwrap();
        // ⌘N is the New Document dialog, not a bare file.new.
        let first_cmd_n = effective_shortcuts(&app).into_iter().find(|(_, s)| s == "Cmd+N").map(|(i, _)| i);
        assert_eq!(first_cmd_n.as_deref(), Some("app.newDocumentDialog"));
        assert_eq!(shortcut_of(&app, "app.palette").as_deref(), Some("Cmd+Return"));
        assert_eq!(shortcut_string(egui::Modifiers { command: true, shift: true, ..Default::default() }, egui::Key::K), "Cmd+Shift+K");
        if cfg!(target_os = "macos") {
            assert_eq!(shortcut_text("Cmd+Alt+3"), "⌥⌘3");
            assert_eq!(shortcut_text("Cmd+Shift+."), "⇧⌘.");
        } else {
            // InDesign's order on Windows: Ctrl+Alt+Shift+.
            assert_eq!(shortcut_text("Cmd+Alt+3"), "Ctrl+Alt+3");
            assert_eq!(shortcut_text("Cmd+Alt+Shift+C"), "Ctrl+Alt+Shift+C");
            assert_eq!(shortcut_text("Cmd+Shift+E"), "Ctrl+Shift+E");
            assert_eq!(shortcut_text("Ctrl+Cmd+Q"), "Ctrl+Q");
            assert_eq!(shortcut_text("Cmd+-"), "Ctrl+-");
        }
    }

    #[test]
    fn split_window_panes_have_their_own_views() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp| {
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        frame(&mut app);
        assert_eq!(run_ui(&mut app, "window.split", &json!({})).unwrap().unwrap(), json!(true));
        frame(&mut app);
        frame(&mut app);
        // Both panes have a canvas, each half as wide.
        let r0 = app.canvas_rect.unwrap();
        let r1 = app.other_pane.as_ref().and_then(|o| o.1).unwrap();
        assert!(r0.width() < 800.0 && r1.width() < 800.0 && (r0.center().x - r1.center().x).abs() > 300.0, "{r0:?} {r1:?}");
        // Zooming the right pane leaves the left alone.
        app.switch_pane(1);
        let z0 = app.view().unwrap().zoom;
        crate::canvas::set_zoom(&mut app, z0 * 3.0);
        app.switch_pane(0);
        assert!((app.view().unwrap().zoom - z0).abs() < 1e-9);
        app.switch_pane(1);
        assert!((app.view().unwrap().zoom - z0 * 3.0).abs() < 1e-6);
        assert_eq!(run_ui(&mut app, "window.split", &json!({})).unwrap().unwrap(), json!(false));
        assert_eq!(app.pane, 0);
        frame(&mut app);
    }

    #[test]
    fn split_window_dispatches_text_once_to_the_shared_document() {
        for focus_pane in [0, 1] {
            let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
            app.run("file.new", json!({})).unwrap();
            let made = app.run("frame.create", json!({"rect": [36, 36, 300, 200], "content": "text"})).unwrap();
            let story = made["story"].as_u64().unwrap();
            app.session.set_tool("type");
            app.run("text.select", json!({"story": story, "anchor": 0, "focus": 0})).unwrap();
            assert!(app.session.wants_text());
            app.run("window.split", json!({"on": true})).unwrap();
            app.focus_pane = focus_pane;

            let ctx = egui::Context::default();
            let frame = |app: &mut crate::DesignApp, events| {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    app.logic(&ui.ctx().clone());
                    app.ui(ui);
                });
                out.textures_delta.clear();
            };
            frame(&mut app, vec![]);
            frame(&mut app, vec![]);
            frame(&mut app, vec![]);
            let undo_before = app.session.active().unwrap().history.undo.len();
            frame(&mut app, vec![egui::Event::Text("A".into())]);
            let text = app.run("story.get", json!({"story": story})).unwrap();
            assert_eq!(text["text"], "A", "one key press with pane {focus_pane} focused");
            assert_eq!(app.session.active().unwrap().history.undo.len(), undo_before + 1);
            app.run("edit.undo", json!({})).unwrap();
            assert_eq!(app.run("story.get", json!({"story": story})).unwrap()["text"], "");

            // A press and key arriving together must use the newly focused pane, whichever
            // canvas is drawn first. Middle-click changes pane focus without moving the caret.
            let other = app.other_pane.as_ref().and_then(|p| p.1).unwrap().center();
            frame(&mut app, vec![egui::Event::PointerMoved(other)]);
            frame(
                &mut app,
                vec![
                    egui::Event::PointerButton { pos: other, button: egui::PointerButton::Middle, pressed: true, modifiers: egui::Modifiers::NONE },
                    egui::Event::Text("B".into()),
                ],
            );
            assert_eq!(app.focus_pane, 1 - focus_pane);
            assert_eq!(app.run("story.get", json!({"story": story})).unwrap()["text"], "B", "a key in the pane-switch frame is dispatched once");
            assert_eq!(app.session.active().unwrap().history.undo.len(), undo_before + 1);
        }
    }

    #[test]
    fn split_window_click_focus_routes_menu_zoom_but_hover_scroll_stays_local() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("window.split", json!({"on": true})).unwrap();
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut frame = |app: &mut crate::DesignApp, events| {
            time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        let left = app.canvas_rect.unwrap().center();
        let right = app.other_pane.as_ref().and_then(|p| p.1).unwrap().center();
        let cameras = |app: &mut crate::DesignApp| {
            let current = app.pane;
            app.switch_pane(0);
            let left = *app.view().unwrap();
            app.switch_pane(1);
            let right = *app.view().unwrap();
            app.switch_pane(current);
            [left, right]
        };
        let button =
            |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(&mut app, vec![egui::Event::PointerMoved(right)]);
        frame(&mut app, vec![button(right, true)]);
        frame(&mut app, vec![button(right, false)]);
        assert_eq!((app.pane, app.focus_pane), (1, 1));
        let before = cameras(&mut app);
        app.run("view.zoom", json!({"zoom": 2.0})).unwrap();
        let zoomed = cameras(&mut app);
        assert_eq!(zoomed[0], before[0], "menu zoom leaves the other camera alone");
        assert!((zoomed[1].zoom - 2.0).abs() < 1e-9);

        frame(&mut app, vec![egui::Event::PointerMoved(left)]);
        frame(
            &mut app,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -40.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let scrolled = cameras(&mut app);
        assert_eq!(scrolled[1], zoomed[1], "hover scroll leaves the focused camera alone");
        assert_ne!(scrolled[0].origin, zoomed[0].origin);
        assert_eq!((app.pane, app.focus_pane), (1, 1), "hovering does not move menu focus");

        frame(&mut app, vec![button(left, true)]);
        frame(&mut app, vec![button(left, false)]);
        assert_eq!((app.pane, app.focus_pane), (0, 0));
        app.run("view.zoom", json!({"zoom": 1.0})).unwrap();
        let final_views = cameras(&mut app);
        assert!((final_views[0].zoom - 1.0).abs() < 1e-9);
        assert_eq!(final_views[1], scrolled[1]);
    }

    #[test]
    fn split_window_contextual_bars_have_independent_widget_ids() {
        fn id_warnings(shape: &egui::Shape, found: &mut Vec<String>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| id_warnings(shape, found)),
                egui::Shape::Text(text) if text.galley.text().contains("use of widget ID") => found.push(text.galley.text().to_string()),
                _ => {}
            }
        }

        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        for rect in [[36, 36, 280, 180], [300, 36, 550, 180]] {
            app.run("frame.create", json!({"rect": rect, "content": "unassigned"})).unwrap();
        }
        app.run("edit.selectAll", json!({})).unwrap();
        app.run("window.split", json!({"on": true})).unwrap();
        let ctx = egui::Context::default();
        ctx.options_mut(|options| options.warn_on_id_clash = true);
        let mut warnings = Vec::new();
        for _ in 0..4 {
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            warnings.clear();
            for shape in &output.shapes {
                id_warnings(&shape.shape, &mut warnings);
            }
            output.textures_delta.clear();
        }
        assert!(warnings.is_empty(), "both bars reused the same interactive widget IDs: {warnings:?}");
        let bars: Vec<_> =
            (0_u8..2).map(|pane| ctx.memory(|memory| memory.area_rect(egui::Id::new(("task_bar", egui::ViewportId::ROOT, pane)))).unwrap()).collect();
        assert!(!bars[0].intersects(bars[1]), "each pane keeps its own bar: {bars:?}");
    }

    #[test]
    fn show_document_grid_toggles_from_the_grids_and_guides_menu() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let tree = menu_tree();
        let mut items = vec![];
        for (_, entries) in &tree {
            walk(entries, &mut items);
        }
        assert!(items.iter().any(|(label, id, _)| id == "view.documentGrid" && label == "Show/Hide Document Grid"));
        assert_eq!(shortcut_of(&app, "view.documentGrid").as_deref(), Some("Cmd+'"));
        assert_eq!(checked(&app, "view.documentGrid", &json!({})), Some(false));
        assert_eq!(run_ui(&mut app, "view.documentGrid", &json!({})).unwrap().unwrap(), json!(true));
        assert!(app.ui.document_grid);
        assert_eq!(checked(&app, "view.documentGrid", &json!({})), Some(true));
        run_ui(&mut app, "view.documentGrid", &json!({})).unwrap().unwrap();
        assert!(!app.ui.document_grid);
    }

    #[test]
    fn interface_language_switches_and_validates() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        run_ui(&mut app, "app.language", &json!({"lang": "de"})).unwrap().unwrap();
        assert_eq!(app.ui.language, "de");
        assert_eq!(checked(&app, "app.language", &json!({"lang": "de"})), Some(true));
        assert_eq!(crate::i18n::tr(&app.ui.language, "Window"), "Fenster");
        assert!(run_ui(&mut app, "app.language", &json!({"lang": "xx"})).unwrap().is_err());

        run_ui(&mut app, "app.language", &json!({"lang": "zh"})).unwrap().unwrap();
        assert_eq!(app.ui.language, "zh");
        assert_eq!(crate::i18n::tr(&app.ui.language, "File"), "文件");

        app.run("file.new", json!({"pages": 4, "facingPages": true})).unwrap();
        let before = serde_json::to_value(&app.session.doc().unwrap().doc).unwrap();
        run_ui(&mut app, "app.language", &json!({"lang": "ar"})).unwrap().unwrap();
        assert_eq!(app.ui.language, "ar");
        assert_eq!(checked(&app, "app.language", &json!({"lang": "ar"})), Some(true));
        assert_eq!(before, serde_json::to_value(&app.session.doc().unwrap().doc).unwrap());
        for (title, _) in menu_tree() {
            assert_ne!(crate::i18n::tr("ar", title), title, "{title}");
        }
        // Every menu title has a translation (Japanese never matches the English).
        for (title, _) in menu_tree() {
            assert_ne!(crate::i18n::tr("ja", title), title, "{title}");
        }

        run_ui(&mut app, "app.language", &json!({"lang": "pt-br"})).unwrap().unwrap();
        assert_eq!(app.ui.language, "pt-br");
        assert_eq!(checked(&app, "app.language", &json!({"lang": "pt-br"})), Some(true));
        for (title, _) in menu_tree() {
            // "Layout" is the natural Brazilian Portuguese word, so it stays identical
            // to English; every other title must be translated.
            if title != "Layout" {
                assert_ne!(crate::i18n::tr("pt-br", title), title, "{title}");
            }
        }
    }

    #[test]
    fn russian_language_is_selectable_persisted_and_keeps_document_data() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 4, "facingPages": true})).unwrap();
        app.run("frame.create", json!({"rect": [36, 36, 200, 200], "content": "text", "text": "My words · Мои слова"})).unwrap();
        let before = serde_json::to_value(&app.session.doc().unwrap().doc).unwrap();
        run_ui(&mut app, "app.language", &json!({"lang": "ru"})).unwrap().unwrap();
        assert_eq!(checked(&app, "app.language", &json!({"lang": "ru"})), Some(true));
        assert_eq!(before, serde_json::to_value(&app.session.doc().unwrap().doc).unwrap());
        for (title, _) in menu_tree() {
            assert_ne!(crate::i18n::tr("ru", title), title, "{title}");
        }
        let bytes = serde_json::to_vec(&app.ui).unwrap();
        let restored: crate::UiState = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored.language, "ru");
        assert_eq!(crate::i18n::tr(&restored.language, "File"), "Файл");
        assert_eq!(crate::i18n::tr(&restored.language, "A custom name"), "A custom name");
        assert!(menu_tree().iter().flat_map(|(_, entries)| entries.iter()).any(|entry| {
            matches!(entry, Item::Sub(label, children) if label == "Interface Language" && children.iter().any(|child| {
                matches!(child, Item::Cmd { label, id, params, .. } if label == "Русский" && id == "app.language" && params["lang"] == "ru")
            }))
        }));
    }

    #[test]
    fn arabic_dialog_and_language_switch_keep_finite_widget_geometry() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp| {
            for _ in 0..4 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))),
                        max_texture_side: Some(8192),
                        ..Default::default()
                    },
                    |ui| {
                        app.logic(&ui.ctx().clone());
                        app.ui(ui);
                    },
                );
                output.textures_delta.clear();
            }
        };
        app.run("app.language", json!({"lang": "ar"})).unwrap();
        frame(&mut app);
        app.run("app.newDocumentDialog", json!({})).unwrap();
        frame(&mut app); // egui asserts that all allocated rectangles are finite.
        crate::dialogs::confirm(&mut app).unwrap();
        frame(&mut app);
        assert_eq!(app.session.documents().len(), 1);
        for lang in ["ru", "zh", "", "ar", "pt-br"] {
            app.run("app.language", json!({"lang": lang})).unwrap();
            frame(&mut app);
        }
    }

    #[test]
    fn story_direction_is_checked() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        app.session.execute("frame.create", &json!({"rect": [72, 72, 200, 400], "content": "text", "text": "縦", "vertical": true})).unwrap();
        assert_eq!(checked(&app, "type.storyDirection", &json!({"vertical": true})), Some(true));
        assert_eq!(checked(&app, "type.storyDirection", &json!({"vertical": false})), Some(false));
    }

    #[test]
    fn proof_setup_and_colors() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        assert_eq!(checked(&app, "view.proofColors", &Value::Null), Some(false));
        let r = run_ui(&mut app, "view.proofSetup", &json!({"target": "deuteranopia"})).unwrap().unwrap();
        assert_eq!(r["on"], true);
        assert_eq!(checked(&app, "view.proofSetup", &json!({"target": "deuteranopia"})), Some(true));
        run_ui(&mut app, "view.proofSetup", &json!({"simulatePaper": "toggle"})).unwrap().unwrap();
        assert!(app.ui.proof_setup.simulate_paper);
        run_ui(&mut app, "view.proofColors", &json!({})).unwrap().unwrap();
        assert!(!app.ui.proof_colors);
        assert!(run_ui(&mut app, "view.proofSetup", &json!({"target": "nope"})).unwrap().is_err());
    }

    #[test]
    fn tab_hides_panels_and_documents_cycle() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        assert_eq!(shortcut_of(&app, "window.hidePanels").as_deref(), Some("Tab"));
        run_ui(&mut app, "window.hidePanels", &json!({})).unwrap().unwrap();
        assert_eq!(app.ui.hidden_panels, 1);
        run_ui(&mut app, "window.hidePanelsExceptTools", &json!({})).unwrap().unwrap();
        assert_eq!(app.ui.hidden_panels, 2);
        run_ui(&mut app, "window.hidePanelsExceptTools", &json!({})).unwrap().unwrap();
        assert_eq!(app.ui.hidden_panels, 0);
        for _ in 0..3 {
            app.session.execute("file.new", &json!({})).unwrap();
        }
        assert_eq!(app.session.active_index(), Some(2));
        run_ui(&mut app, "window.nextDocument", &json!({})).unwrap().unwrap();
        assert_eq!(app.session.active_index(), Some(0));
        run_ui(&mut app, "window.previousDocument", &json!({})).unwrap().unwrap();
        assert_eq!(app.session.active_index(), Some(2));
    }

    #[test]
    fn rotate_spread_view() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({"pages": 3})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp| {
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        frame(&mut app);
        frame(&mut app);
        assert_eq!(run_ui(&mut app, "view.rotateSpread", &json!({"angle": 90})).unwrap().unwrap(), json!(90));
        frame(&mut app);
        // Only the spread in view turns: its canvas footprint swaps width and height.
        let d = app.session.active().unwrap().doc.clone();
        let turned: Vec<usize> = d.spreads.iter().enumerate().filter(|(_, sp)| sp.pages[0].view_rotation == 1).map(|(i, _)| i).collect();
        assert_eq!(turned.len(), 1);
        let layout = pagenor_tools::CanvasLayout::new(&d, false);
        let slot = layout.slots[turned[0]];
        let b = d.spreads[turned[0]].bounds();
        assert!((slot.bounds.width() - b.height()).abs() < 1e-6 && (slot.bounds.height() - b.width()).abs() < 1e-6);
        assert_eq!(checked(&app, "view.rotateSpread", &json!({"angle": 0})), Some(false));
        run_ui(&mut app, "view.rotateSpread", &json!({"angle": 0})).unwrap().unwrap();
        assert_eq!(checked(&app, "view.rotateSpread", &json!({"angle": 0})), Some(true));
        frame(&mut app);
    }

    #[test]
    fn hand_tool_hold_starts_power_zoom() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp, t: f64, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                time: Some(t),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        frame(&mut app, 0.0, vec![]);
        frame(&mut app, 0.05, vec![]);
        app.select_tool("hand");
        let r = app.canvas_rect.unwrap();
        let p = r.center();
        let z0 = app.view().unwrap().zoom;
        frame(&mut app, 0.1, vec![egui::Event::PointerMoved(p)]);
        frame(
            &mut app,
            0.2,
            vec![egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
        );
        frame(&mut app, 0.4, vec![]);
        assert!(app.power_zoom.is_none(), "not yet");
        frame(&mut app, 0.8, vec![]);
        assert!(app.power_zoom.is_some(), "holding still starts Power Zoom");
        frame(
            &mut app,
            0.9,
            vec![egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }],
        );
        assert!(app.power_zoom.is_none());
        assert!((app.view().unwrap().zoom - z0).abs() < 1e-9, "back at the zoom it started from");
    }

    #[test]
    fn middle_drag_pans_with_any_tool() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        // A drawing tool: a primary drag would make a frame, a middle drag must not.
        app.select_tool("rectangleFrame");
        let p = app.canvas_rect.unwrap().center();
        let v0 = *app.view().unwrap();
        let items = |app: &crate::DesignApp| app.session.active().unwrap().doc.spreads.iter().map(|s| s.items.len()).sum::<usize>();
        let items0 = items(&app);
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed, modifiers: Default::default() };
        frame(&mut app, vec![egui::Event::PointerMoved(p), button(p, true)]);
        for i in 1..=8 {
            frame(&mut app, vec![egui::Event::PointerMoved(p + egui::vec2(10.0 * i as f32, 5.0 * i as f32))]);
        }
        frame(&mut app, vec![button(p + egui::vec2(80.0, 40.0), false)]);
        let v = *app.view().unwrap();
        assert!((v.zoom - v0.zoom).abs() < 1e-9, "panning keeps the zoom");
        assert!(v.origin.x < v0.origin.x && v.origin.y < v0.origin.y, "dragging right/down moves the view: {v0:?} -> {v:?}");
        assert_eq!(items(&app), items0, "the tool saw nothing");
    }

    #[test]
    fn tool_shortcuts_work_after_drawing_on_the_canvas() {
        // Clicking the canvas gives it keyboard focus; single-key tool shortcuts must still switch
        // tools without pressing Esc first (#1).
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        let key = |k: egui::Key| {
            vec![
                egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() },
                egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: Default::default() },
            ]
        };
        let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        frame(&mut app, key(egui::Key::F));
        assert_eq!(app.session.tool_id(), "rectangleFrame");
        // Draw a frame.
        let a = app.canvas_rect.unwrap().center();
        let b = a + egui::vec2(120.0, 80.0);
        frame(&mut app, vec![egui::Event::PointerMoved(a), button(a, true)]);
        for i in 1..=4 {
            frame(&mut app, vec![egui::Event::PointerMoved(a + (b - a) * (i as f32 / 4.0))]);
        }
        frame(&mut app, vec![button(b, false)]);
        frame(&mut app, vec![]);
        assert!(app.session.active().is_some_and(|d| !d.selection.items.is_empty()), "drew a frame");
        frame(&mut app, key(egui::Key::V));
        assert_eq!(app.session.tool_id(), "selection", "V switches tools straight after drawing");
        frame(&mut app, key(egui::Key::F));
        assert_eq!(app.session.tool_id(), "rectangleFrame");
    }

    #[test]
    fn the_quick_apply_shortcut_opens_it_without_running_an_entry() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        let cmd_return =
            |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::COMMAND };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![cmd_return(true), cmd_return(false)]);
        frame(&mut app, vec![]);
        assert_eq!(app.ui.palette.as_deref(), Some(""), "Quick Apply stays open");
        assert_eq!(app.session.documents().len(), 1, "the first entry (New Document) didn't run");
        // Pressing the shortcut again, or holding it until it repeats, doesn't run it either.
        frame(&mut app, vec![cmd_return(true), cmd_return(false)]);
        let repeat = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: true, modifiers: egui::Modifiers::COMMAND };
        frame(&mut app, vec![repeat, cmd_return(false)]);
        assert_eq!(app.ui.palette.as_deref(), Some(""), "Quick Apply stays open");
        assert_eq!(app.session.documents().len(), 1, "a second ⌘Return or a repeat doesn't run the first entry");
        // A plain Return still does.
        let enter =
            |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        frame(&mut app, vec![enter(true), enter(false)]);
        assert_eq!(app.ui.palette, None, "Return runs the first entry and closes Quick Apply");
        assert_eq!(app.session.documents().len(), 2);
    }

    #[test]
    fn quick_apply_rows_are_left_aligned() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        app.ui.palette = Some(String::new());
        let ctx = egui::Context::default();
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let label_x = |label: &str| {
            // The palette is painted last, over anything else with the same text.
            shapes.iter().rev().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos.x),
                _ => None,
            })
        };
        // Rows that show a shortcut or a style kind, and rows that show neither, among the first visible ones.
        let items = quick_apply_items(&app.session, "");
        let first = items.iter().take(10);
        let plain = first.clone().find(|it| it.shortcut.is_none() && it.kind.is_empty()).expect("a row without a shortcut");
        let with_sc = first.clone().find(|it| it.shortcut.is_some()).expect("a row with a shortcut");
        let (a, b) = (label_x(&plain.label).expect("plain row drawn"), label_x(&with_sc.label).expect("shortcut row drawn"));
        assert!((a - b).abs() < 0.5, "{:?} at x {a}, {:?} at x {b}", plain.label, with_sc.label);
    }

    #[test]
    fn sample_scripts_run() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        for (name, text) in app.ui.scripts.clone() {
            let r = app.session.execute("script.run", &json!({"text": text}));
            assert!(r.is_ok(), "{name}: {r:?}");
        }
    }

    #[test]
    fn new_window_shows_a_second_view() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp| {
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        frame(&mut app);
        assert_eq!(run_ui(&mut app, "window.newWindow", &json!({})).unwrap().unwrap(), json!(true));
        assert!(!app.split);
        frame(&mut app);
        frame(&mut app);
        // Pane 1 was drawn (its rect is held for it) and has its own view.
        assert!(app.other_pane.as_ref().and_then(|o| o.1).is_some() || app.pane == 1);
        app.switch_pane(1);
        assert!(app.view().is_some(), "the second window has a view");
        app.switch_pane(0);
        assert_eq!(checked(&app, "window.newWindow", &Value::Null), Some(true));
        run_ui(&mut app, "window.newWindow", &json!({"on": false})).unwrap().unwrap();
        frame(&mut app);
    }

    #[test]
    fn panels_float_and_dock() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let r = run_ui(&mut app, "window.floatPanel", &json!({"panel": "swatches", "x": 50, "y": 60})).unwrap().unwrap();
        assert_eq!(r["floating"], json!(["swatches"]));
        assert_eq!(app.ui.floating[0].1, [50.0, 60.0]);
        // Showing a floating panel doesn't also open its flyout.
        run_ui(&mut app, "window.panel", &json!({"panel": "swatches"})).unwrap().unwrap();
        assert_eq!(app.ui.open_panel, None);
        run_ui(&mut app, "window.dockPanel", &json!({"panel": "swatches"})).unwrap().unwrap();
        assert!(app.ui.floating.is_empty());
        assert!(run_ui(&mut app, "window.floatPanel", &json!({"panel": "nope"})).unwrap().is_err());
    }

    /// One frame as the desktop app runs it: queued synthetic input, then the native menu item
    /// chosen during the frame (`menu`), then the app's logic and ui.
    fn native_frame(app: &mut crate::DesignApp, ctx: &egui::Context, events: Vec<egui::Event>, menu: Option<&str>) -> egui::FullOutput {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            events,
            ..Default::default()
        };
        app.raw_input_hook(&mut input);
        let mut menu = menu;
        let mut out = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            if let Some(id) = menu.take() {
                activate_native(app, &ctx, id, &Value::Null);
            }
            app.logic(&ctx);
            app.ui(ui);
        });
        out.textures_delta.clear();
        out
    }

    /// A document with two frames, nothing selected, and Quick Apply's search field focused
    /// holding `text`.
    fn app_with_focused_field(ctx: &egui::Context, text: &str) -> crate::DesignApp {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        app.session.execute("frame.create", &json!({"rect": [36, 36, 200, 200]})).unwrap();
        app.session.execute("frame.create", &json!({"rect": [236, 36, 400, 200]})).unwrap();
        app.session.execute("edit.deselectAll", &json!({})).unwrap();
        app.ui.palette = Some(text.into());
        for _ in 0..3 {
            native_frame(&mut app, ctx, vec![], None);
        }
        assert!(ctx.text_edit_focused());
        app
    }

    fn field_selection(ctx: &egui::Context) -> Option<(usize, usize)> {
        let id = ctx.memory(|m| m.focused())?;
        let r = egui::TextEdit::load_state(ctx, id)?.cursor.char_range()?;
        Some((r.primary.index.min(r.secondary.index).into(), r.primary.index.max(r.secondary.index).into()))
    }

    fn document_items(app: &crate::DesignApp) -> (usize, usize) {
        let d = app.session.active().unwrap();
        (d.doc.spreads.iter().flat_map(|sp| &sp.items).count(), d.selection.items.len())
    }

    #[test]
    fn native_select_all_selects_the_focused_fields_text() {
        // The Mac menu bar takes ⌘A before the window sees it (#30).
        let ctx = egui::Context::default();
        let mut app = app_with_focused_field(&ctx, "frame");
        native_frame(&mut app, &ctx, vec![], Some("edit.selectAll"));
        native_frame(&mut app, &ctx, vec![], None);
        assert_eq!(field_selection(&ctx), Some((0, 5)), "the field's whole text is selected");
        assert_eq!(document_items(&app), (2, 0), "the document selection is unchanged");
    }

    #[test]
    fn native_paste_and_copy_act_on_the_focused_field() {
        let ctx = egui::Context::default();
        let mut app = app_with_focused_field(&ctx, "frame");
        native_frame(&mut app, &ctx, vec![], Some("edit.selectAll"));
        native_frame(&mut app, &ctx, vec![], None);
        // Copy puts the field's selected text on the clipboard.
        native_frame(&mut app, &ctx, vec![], Some("edit.copy"));
        let out = native_frame(&mut app, &ctx, vec![], None);
        assert!(out.platform_output.commands.contains(&egui::OutputCommand::CopyText("frame".into())), "{:?}", out.platform_output.commands);
        // Paste asks the integration for the clipboard, which it hands to the field as a paste.
        let out = native_frame(&mut app, &ctx, vec![], Some("edit.paste"));
        let commands = &out.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(commands.contains(&egui::ViewportCommand::RequestPaste), "{commands:?}");
        native_frame(&mut app, &ctx, vec![egui::Event::Paste("text".into())], None);
        assert_eq!(app.ui.palette.as_deref(), Some("text"));
        assert_eq!(document_items(&app), (2, 0), "nothing was pasted into the document");
    }

    #[test]
    fn native_undo_and_redo_act_on_the_focused_field() {
        let ctx = egui::Context::default();
        let mut app = app_with_focused_field(&ctx, "");
        native_frame(&mut app, &ctx, vec![egui::Event::Text("abc".into())], None);
        assert_eq!(app.ui.palette.as_deref(), Some("abc"));
        native_frame(&mut app, &ctx, vec![], Some("edit.undo"));
        native_frame(&mut app, &ctx, vec![], None);
        assert_eq!(app.ui.palette.as_deref(), Some(""), "the field's typing is undone");
        assert_eq!(document_items(&app), (2, 0), "the document's last frame is still there");
        native_frame(&mut app, &ctx, vec![], Some("edit.redo"));
        native_frame(&mut app, &ctx, vec![], None);
        assert_eq!(app.ui.palette.as_deref(), Some("abc"));
        assert_eq!(document_items(&app), (2, 0));
    }

    #[test]
    fn native_editing_items_are_enabled_for_a_focused_field() {
        let ctx = egui::Context::default();
        let mut app = app_with_focused_field(&ctx, "frame");
        // Nothing is selected in the document, so its Copy and Cut are off; the field's are on.
        assert!(!menu_enabled(&app, "edit.copy") && !menu_enabled(&app, "edit.cut"));
        for id in ["edit.selectAll", "edit.copy", "edit.cut", "edit.paste", "edit.undo", "edit.redo"] {
            assert!(native_menu_enabled(&app, &ctx, id), "{id}");
        }
        assert!(!native_menu_enabled(&app, &ctx, "edit.duplicate"), "other items follow the document");
        app.ui.palette = None;
        native_frame(&mut app, &ctx, vec![], None);
        native_frame(&mut app, &ctx, vec![], None);
        assert!(!native_menu_enabled(&app, &ctx, "edit.copy"), "without a focused field, as the document says");
    }

    #[test]
    fn native_select_all_without_a_focused_field_selects_the_documents_items() {
        let ctx = egui::Context::default();
        let mut app = app_with_focused_field(&ctx, "frame");
        app.ui.palette = None;
        native_frame(&mut app, &ctx, vec![], None);
        native_frame(&mut app, &ctx, vec![], None);
        assert!(!ctx.text_edit_focused());
        native_frame(&mut app, &ctx, vec![], Some("edit.selectAll"));
        assert_eq!(document_items(&app), (2, 2));
    }

    #[test]
    fn quick_apply_lists_styles_then_commands() {
        let mut s = pagenor_engine::Session::new();
        s.execute("file.new", &json!({})).unwrap();
        s.execute("style.paragraph.create", &json!({"name": "Body Copy"})).unwrap();
        let items = quick_apply_items(&s, "body");
        assert_eq!(items[0].id, "style.paragraph.apply");
        assert_eq!(items[0].params, json!({"name": "Body Copy"}));
        assert_eq!(items[0].kind, "Paragraph Style");
        assert!(quick_apply_items(&s, "").iter().all(|i| i.kind.is_empty()));
        assert!(quick_apply_items(&s, "preferences").iter().any(|i| i.id == "app.preferences"));
    }

    #[test]
    fn distribute_rows_menu_dispatches_an_undoable_edit() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let frame = app.run("frame.create", json!({"rect": [72, 72, 500, 700], "content": "text", "text": ""})).unwrap();
        app.run("text.select", json!({"story": frame["story"], "anchor": 0, "focus": 0})).unwrap();
        app.run("table.insert", json!({"rows": 2, "cols": 2})).unwrap();
        app.run("table.setRowHeight", json!({"row": 0, "height": 40, "mode": "exactly"})).unwrap();
        app.run("table.setRowHeight", json!({"row": 1, "height": 80, "mode": "exactly"})).unwrap();
        app.run("table.selectTable", json!({})).unwrap();
        activate(&mut app, "table.distributeRows", &Value::Null);
        assert!(app.ui.dialog.is_none());
        let info = app.run("table.get", json!({})).unwrap();
        assert_eq!(info["rows"][0]["height"], 60.0);
        assert_eq!(info["rows"][1]["height"], 60.0);
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(app.run("table.get", json!({})).unwrap()["rows"][0]["height"], 40.0);
    }

    #[test]
    fn natural_spacing_plug_in_shows_its_strength_in_the_menu() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let menu = menu_tree().into_iter().find(|(m, _)| *m == "Plug-ins").unwrap().1;
        let mut items = vec![];
        walk(&menu, &mut items);
        let ticked = |app: &crate::DesignApp| -> Vec<String> {
            items.iter().filter(|(_, id, p)| checked(app, id, p) == Some(true)).map(|(label, ..)| label.clone()).collect()
        };
        assert_eq!(items.iter().map(|(label, ..)| label.as_str()).collect::<Vec<_>>(), ["Gentle", "Normal", "Strong", "Off"]);
        assert!(ticked(&app).is_empty(), "nothing is ticked without selected text");
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [36, 36, 200, 200], "content": "text", "text": "Some text"})).unwrap();
        app.run("edit.selectAll", json!({})).unwrap();
        app.run("type.para", json!({"align": "leftJustified"})).unwrap();
        assert_eq!(ticked(&app), ["Off"]);
        for (label, id, params) in &items {
            app.run(id, params.clone()).unwrap();
            assert_eq!(ticked(&app), [label.as_str()]);
        }
    }

    #[test]
    fn every_menu_entry_is_a_command() {
        let mut all = Vec::new();
        for (_, items) in menu_tree() {
            walk(&items, &mut all);
        }
        assert!(all.len() > 80, "{}", all.len());
        assert!(all.iter().any(|(label, id, _)| label == "Distribute Rows Evenly" && id == "table.distributeRows"));
        for (label, id, params) in &all {
            assert!(ui_label(id).is_some() || pagenor_engine::find_command(id).is_some(), "menu entry {label}: unknown command {id}");
            assert!(!label.is_empty() && label != id, "menu entry {id} has no label");
            if let Some(o) = params.as_object() {
                assert!(!o.is_empty(), "{id}: empty fixed params");
            }
        }
        // Nested submenus parse (Type › Insert Special Character › Symbols › …).
        let ty = menu_tree().into_iter().find(|(m, _)| *m == "Type").unwrap().1;
        let special = ty.iter().find_map(|i| match i {
            Item::Sub(n, c) if n == "Insert Special Character" => Some(c.clone()),
            _ => None,
        });
        assert!(special.is_some_and(|c| c.iter().any(|i| matches!(i, Item::Sub(n, _) if n == "Symbols"))));
        // Fixed-parameter variants keep their own labels.
        assert!(all.iter().any(|(l, id, p)| l == "Fill Frame Proportionally" && id == "object.fit" && p["mode"] == "fillProportionally"));
    }

    #[test]
    fn context_menus_hold_commands_and_menu_bar_submenus() {
        let tree = menu_tree();
        for entries in [CONTEXT_OBJECT, CONTEXT_FITTING, CONTEXT_OBJECT_TAIL, CONTEXT_TEXT_FRAME, CONTEXT_TEXT, CONTEXT_CANVAS] {
            for path in entries.iter().filter_map(|e| e.strip_prefix("menu:")) {
                assert!(menu_bar_submenu(&tree, path).is_some(), "no menu bar submenu {path}");
            }
            let mut all = Vec::new();
            for (_, items) in context_parse(entries) {
                walk(&items, &mut all);
            }
            for (label, id, _) in &all {
                assert!(ui_label(id).is_some() || pagenor_engine::find_command(id).is_some(), "context entry {label}: unknown command {id}");
            }
        }
    }

    #[test]
    fn custom_workspaces_save_apply_and_delete() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.ui.dock_tab = "swatches".into();
        app.ui.control_bar = true;
        run_ui(&mut app, "window.newWorkspace", &json!({"name": "Mine"})).unwrap().unwrap();
        run_ui(&mut app, "window.workspace", &json!({"name": "Essentials"})).unwrap().unwrap();
        app.ui.dock_tab = "properties".into();
        run_ui(&mut app, "window.workspace", &json!({"name": "Mine"})).unwrap().unwrap();
        assert_eq!((app.ui.dock_tab.as_str(), app.ui.control_bar, app.ui.workspace.as_str()), ("swatches", true, "Mine"));
        app.ui.dock_tab = "layers".into();
        run_ui(&mut app, "window.resetWorkspace", &json!({})).unwrap().unwrap();
        assert_eq!(app.ui.dock_tab, "swatches", "reset to the saved arrangement");
        run_ui(&mut app, "window.deleteWorkspace", &json!({"name": "Mine"})).unwrap().unwrap();
        assert!(app.ui.custom_workspaces.is_empty());
        assert_eq!(app.ui.workspace, "Essentials");
    }

    #[test]
    fn interactive_workspaces_show_their_panels() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.ui.dock_expanded = false;
        run_ui(&mut app, "window.workspace", &json!({"name": "Interactive for PDF"})).unwrap().unwrap();
        assert_eq!((app.ui.dock_tab.as_str(), app.ui.dock_expanded, app.ui.open_panel.as_deref()), ("pages", true, Some("buttons")));
        run_ui(&mut app, "window.workspace", &json!({"name": "Digital Publishing"})).unwrap().unwrap();
        assert_eq!((app.ui.dock_tab.as_str(), app.ui.open_panel.as_deref()), ("pages", Some("liquid")));
        run_ui(&mut app, "window.workspace", &json!({"name": "Essentials"})).unwrap().unwrap();
        assert_eq!(app.ui.open_panel, None);
    }

    #[test]
    fn hide_and_show_menu_items() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let items = all_menu_items();
        let (menu, label) = items.iter().find(|(m, _)| m == "Edit").cloned().expect("Edit items");
        let key = menu_key(&menu, &label);
        run_ui(&mut app, "window.hideMenuItem", &json!({"item": key})).unwrap().unwrap();
        assert!(app.ui.hidden_menu_items.contains(&key));
        run_ui(&mut app, "window.hideMenuItem", &json!({"item": key, "hidden": false})).unwrap().unwrap();
        assert!(app.ui.hidden_menu_items.is_empty());
        assert!(items.len() > 100, "every menu's items are listed: {}", items.len());
    }
}

#[cfg(test)]
mod interactive_workspace_tests {
    use super::*;
    #[test]
    fn interactive_pdf_workspace_opens_forms_and_custom_workspace_retains_it() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("window.workspace", json!({"name":"Interactive for PDF"})).unwrap();
        assert!(app.ui.control_bar);
        assert_eq!(app.ui.open_panel.as_deref(), Some("buttons"));
        app.run("window.newWorkspace", json!({"name":"PDF Editing"})).unwrap();
        app.run("window.workspace", json!({"name":"Essentials"})).unwrap();
        assert!(!app.ui.control_bar);
        app.run("window.workspace", json!({"name":"PDF Editing"})).unwrap();
        assert!(app.ui.control_bar);
        assert_eq!(app.ui.open_panel.as_deref(), Some("buttons"));
    }
}

#[cfg(test)]
mod platform_shortcut_tests {
    use super::*;
    #[test]
    fn primary_accelerator_aliases_and_mac_control_remain_distinct() {
        for mac in [true, false] {
            let cmd = parse_shortcut_for("Cmd+Shift+K", mac).unwrap().0;
            let ctrl = parse_shortcut_for("Ctrl+Shift+K", mac).unwrap().0;
            let event = egui::Modifiers { command: !mac, ctrl: true, shift: true, ..Default::default() };
            assert!(shortcut_modifiers_match(ctrl, event, mac));
            assert_eq!(shortcut_modifiers_match(cmd, event, mac), !mac);
            assert!(!shortcut_modifiers_match(ctrl, egui::Modifiers { shift: true, ..Default::default() }, mac));
            assert_eq!(cmd == ctrl, !mac);
        }
        let both = parse_shortcut_for("Cmd+Ctrl+K", true).unwrap().0;
        assert!(shortcut_modifiers_match(both, egui::Modifiers { command: true, ctrl: true, ..Default::default() }, true));
        assert!(!shortcut_modifiers_match(both, egui::Modifiers::COMMAND, true));
    }
    #[test]
    fn custom_control_binding_requires_control_in_real_dispatch() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("window.setShortcut", json!({"id":"view.guides","shortcut":"Ctrl+Shift+Q"})).unwrap();
        let ctx = egui::Context::default();
        let initial = app.ui.guides;
        for ctrl in [false, true] {
            let modifiers = egui::Modifiers { ctrl, command: ctrl && !cfg!(target_os = "macos"), shift: true, ..Default::default() };
            let raw = egui::RawInput {
                events: [true, false]
                    .map(|pressed| egui::Event::Key { key: egui::Key::Q, physical_key: None, pressed, repeat: false, modifiers })
                    .into(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| shortcuts(&mut app, ui.ctx()));
            out.textures_delta.clear();
            assert_eq!(app.ui.guides, if ctrl { !initial } else { initial });
        }
    }
}

#[cfg(test)]
mod shortcut_record_format_tests {
    use super::*;
    #[test]
    fn recording_keeps_mac_control_and_portable_windows_linux_primary() {
        let ctrl = egui::Modifiers { ctrl: true, shift: true, ..Default::default() };
        assert_eq!(shortcut_string_for(ctrl, egui::Key::K, true), "Ctrl+Shift+K");
        assert_eq!(shortcut_string_for(ctrl, egui::Key::K, false), "Cmd+Shift+K");
        let both = egui::Modifiers { command: true, ctrl: true, ..Default::default() };
        assert_eq!(shortcut_string_for(both, egui::Key::K, true), "Cmd+Ctrl+K");
        assert_eq!(shortcut_string_for(both, egui::Key::K, false), "Cmd+K");
    }
}

#[cfg(test)]
mod scrolling_menu_tests {
    use super::*;
    /// Exercise the real dropdown, including clipping and wheel input, on a short viewport.
    #[test]
    fn oversized_edit_menu_scrolls_to_preferences() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 260.0));
        let mut tick = 0;
        let mut frame = |app: &mut DesignApp, events: Vec<egui::Event>| {
            tick += 1;
            let mut output =
                ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(tick as f64 / 60.0), events, ..Default::default() }, |ui| {
                    egui::MenuBar::new().ui(ui, |ui| menu_bar(app, ui));
                });
            output.textures_delta.clear();
            let mut labels = Vec::new();
            fn collect(shape: &egui::Shape, clip: egui::Rect, labels: &mut Vec<(String, egui::Rect, egui::Rect)>) {
                match shape {
                    egui::Shape::Text(t) => labels.push((t.galley.job.text.clone(), t.visual_bounding_rect(), clip)),
                    egui::Shape::Vec(shapes) => {
                        for shape in shapes {
                            collect(shape, clip, labels);
                        }
                    }
                    _ => {}
                }
            }
            for shape in output.shapes {
                collect(&shape.shape, shape.clip_rect, &mut labels);
            }
            labels
        };
        frame(&mut app, vec![]);
        let labels = frame(&mut app, vec![]);
        let edit = labels.iter().find(|(text, _, _)| text == "Edit").unwrap().1.center();
        for pressed in [true, false] {
            frame(
                &mut app,
                vec![
                    egui::Event::PointerMoved(edit),
                    egui::Event::PointerButton { pos: edit, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
                ],
            );
        }
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        let layer = ctx.layer_id_at(egui::pos2(edit.x + 80.0, 100.0)).expect("menu layer");
        let bounds = ctx.memory(|m| m.area_rect(layer.id)).expect("menu bounds");
        let track = egui::pos2(bounds.right() - 9.0, bounds.bottom() - 25.0);
        for pressed in [true, false] {
            frame(
                &mut app,
                vec![
                    egui::Event::PointerMoved(track),
                    egui::Event::PointerButton { pos: track, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
                ],
            );
        }
        assert!(egui::Popup::is_any_open(&ctx), "clicking the scroll track must not dismiss the menu");
        frame(
            &mut app,
            vec![
                egui::Event::PointerMoved(egui::pos2(edit.x + 80.0, 100.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -3000.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let mut labels = Vec::new();
        for _ in 0..60 {
            labels = frame(&mut app, vec![]);
        }
        let (_, rect, clip) = labels.iter().find(|(text, _, _)| text == "Preferences…").expect("Preferences is rendered");
        assert!(screen.contains_rect(*rect) && clip.contains_rect(*rect), "Preferences must be visible after scrolling: {rect:?}, {clip:?}");
        let pos = rect.center();
        for pressed in [true, false] {
            frame(
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
                ],
            );
        }
        assert_eq!(app.ui.dialog.as_ref().map(|d| d.id.as_str()), Some("preferences"));
        assert!(!egui::Popup::is_any_open(&ctx), "choosing a command dismisses the menu");
    }

    #[test]
    fn menu_button_fits_its_anchor_and_resets_scroll_on_reopen() {
        // Workspace/panel menus may be in the middle; the status-bar zoom menu opens upwards.
        for anchor_y in [0.0, 130.0, 260.0] {
            let ctx = egui::Context::default();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
            let mut tick = 0;
            let mut frame = |events: Vec<egui::Event>| {
                tick += 1;
                let mut button = None;
                let mut first = None;
                let mut last = None;
                let mut output =
                    ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(tick as f64 / 60.0), events, ..Default::default() }, |ui| {
                        ui.add_space(anchor_y);
                        let response = menu_button(ui, "Long menu", |ui| {
                            for i in 0..60 {
                                let response = ui.button(format!("Item {i}"));
                                if i == 0 {
                                    first = Some((response.rect, ui.clip_rect()));
                                }
                                if i == 59 {
                                    last = Some((response.rect, ui.clip_rect()));
                                }
                            }
                        });
                        button = Some(response.response);
                    });
                output.textures_delta.clear();
                (button.expect("menu button"), first, last)
            };
            let click =
                |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            frame(vec![]);
            let (button, _, _) = frame(vec![]);
            let anchor = button.rect;
            for pressed in [true, false] {
                frame(vec![egui::Event::PointerMoved(anchor.center()), click(anchor.center(), pressed)]);
            }
            for _ in 0..3 {
                frame(vec![]);
            }
            let popup = ctx.memory(|memory| memory.area_rect(egui::Popup::default_response_id(&button))).expect("open menu");
            assert!(screen.contains_rect(popup), "menu at {anchor_y} fits in the viewport: {popup:?}");
            assert!(
                popup.top() >= anchor.bottom() - 1.0 || popup.bottom() <= anchor.top() + 1.0,
                "menu at {anchor_y} stays on one side of its button: {popup:?}, {anchor:?}"
            );
            let (_, first, last) = frame(vec![]);
            let (first, clip) = first.expect("first row");
            assert!(clip.contains_rect(first), "newly opened menu starts at the first row");
            assert!(!clip.intersects(last.expect("last row").0), "last row starts below the scroll area");

            frame(vec![
                egui::Event::PointerMoved(popup.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -5000.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            for _ in 0..60 {
                frame(vec![]);
            }
            let (_, first, last) = frame(vec![]);
            let (last, clip) = last.expect("scrolled last row");
            assert!(popup.contains_rect(last) && clip.contains_rect(last), "last row is reachable: {last:?}, {popup:?}, {clip:?}");
            assert!(!clip.intersects(first.expect("scrolled first row").0), "menu really scrolled away from its start");

            let outside = egui::pos2(screen.right() - 10.0, screen.center().y);
            for pressed in [true, false] {
                frame(vec![egui::Event::PointerMoved(outside), click(outside, pressed)]);
            }
            assert!(!egui::Popup::is_any_open(&ctx), "outside click closes the menu");
            assert!(frame(vec![]).1.is_none(), "closed menu is no longer drawn");
            for pressed in [true, false] {
                frame(vec![egui::Event::PointerMoved(anchor.center()), click(anchor.center(), pressed)]);
            }
            for _ in 0..3 {
                frame(vec![]);
            }
            let (_, first, last) = frame(vec![]);
            let (first, clip) = first.expect("reopened first row");
            assert!(popup.contains_rect(first) && clip.contains_rect(first), "reopening resets to the first row: {first:?}, {clip:?}");
            assert!(!clip.intersects(last.expect("reopened last row").0), "reopening discards the old scroll offset");
        }
    }

    #[test]
    fn tiny_menu_viewport_does_not_force_the_default_scroll_height() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 100.0));
        let mut tick = 0;
        let mut frame = |events: Vec<egui::Event>| {
            tick += 1;
            let mut button = None;
            let mut output =
                ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(tick as f64 / 60.0), events, ..Default::default() }, |ui| {
                    ui.add_space(35.0);
                    let response = menu_button(ui, "Long menu", |ui| {
                        for i in 0..20 {
                            let _ = ui.button(format!("Item {i}"));
                        }
                    });
                    button = Some(response.response);
                });
            output.textures_delta.clear();
            button.expect("menu button")
        };
        frame(vec![]);
        let button = frame(vec![]);
        let pos = button.rect.center();
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
            ]);
        }
        for _ in 0..3 {
            frame(vec![]);
        }
        let popup = ctx.memory(|memory| memory.area_rect(egui::Popup::default_response_id(&button))).expect("open menu");
        let space = (screen.bottom() - button.rect.bottom()).max(button.rect.top() - screen.top());
        assert!(space < 64.0, "fixture has less space than egui's default minimum scroll height");
        // A complete command row may not fit, but the scroll area's minimum must not make
        // the popup exceed its height budget or cover the button that dismisses it.
        assert!(popup.height() <= space, "tiny menu respects its available height: {popup:?}, {space}");
        assert!(screen.contains_rect(popup), "tiny menu remains inside the viewport: {popup:?}");
        assert!(
            popup.top() >= button.rect.bottom() - 1.0 || popup.bottom() <= button.rect.top() + 1.0,
            "tiny menu stays beside its anchor: {popup:?}, {:?}",
            button.rect
        );
    }

    #[test]
    fn clipped_submenu_does_not_open_when_hovering_outside_menu() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0));
        let entries = vec![Item::Sub("Hidden submenu".into(), vec![cmd_item("app.preferences", Value::Null)])];
        let mut tick = 0;
        let mut frame = |spacing: f32, events: Vec<egui::Event>| {
            tick += 1;
            let mut button_rect = egui::Rect::NOTHING;
            let mut hidden_submenu = None;
            let mut output =
                ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(tick as f64 / 60.0), events, ..Default::default() }, |ui| {
                    egui::MenuBar::new().ui(ui, |ui| {
                        let response = ui.menu_button("Menu", |ui| {
                            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                                ui.add_space(spacing);
                                let button_id = ui.next_auto_id();
                                menu_items(&mut app, ui, &entries, "Test");
                                let response = ui.ctx().read_response(button_id).expect("submenu button response");
                                let open = egui::containers::menu::MenuState::from_ui(ui, |state, _| state.open_item.is_some());
                                hidden_submenu = Some((response.rect, ui.clip_rect(), open));
                            });
                        });
                        button_rect = response.response.rect;
                    });
                });
            output.textures_delta.clear();
            (button_rect, hidden_submenu)
        };
        frame(500.0, vec![]);
        let button = frame(500.0, vec![]).0.center();
        for pressed in [true, false] {
            frame(
                500.0,
                vec![
                    egui::Event::PointerMoved(button),
                    egui::Event::PointerButton { pos: button, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
                ],
            );
        }
        for _ in 0..3 {
            frame(500.0, vec![]);
        }
        let (_, Some((hidden, clip, open))) = frame(500.0, vec![]) else { panic!("test menu is open") };
        assert!(!open, "submenu starts closed");
        assert!(screen.contains_rect(hidden), "hidden row remains inside the screen: {hidden:?}");
        assert!(!clip.intersects(hidden), "submenu must be fully clipped: {hidden:?}, {clip:?}");
        let (_, Some((_, _, open))) = frame(500.0, vec![egui::Event::PointerMoved(hidden.center())]) else { panic!("test menu remains open") };
        assert!(!open, "hovering the clipped row's position outside the menu must not open its submenu");

        let partial_spacing = 500.0 - (hidden.top() - clip.bottom()) - 6.0;
        let (_, Some((partial, clip, open))) = frame(partial_spacing, vec![]) else { panic!("test menu remains open") };
        assert!(!open);
        assert!(partial.top() < clip.bottom() && partial.bottom() > clip.bottom(), "row must be partially clipped: {partial:?}, {clip:?}");
        let outside = egui::pos2(partial.center().x, clip.bottom() + 1.0);
        let (_, Some((_, _, open))) = frame(partial_spacing, vec![egui::Event::PointerMoved(outside)]) else { panic!("test menu remains open") };
        assert!(!open, "hovering the clipped portion of a partially visible row must not open its submenu");
        let visible = partial.intersect(clip).center();
        let (_, Some((_, _, open))) = frame(partial_spacing, vec![egui::Event::PointerMoved(visible)]) else { panic!("test menu remains open") };
        assert!(open, "hovering the visible portion still opens the submenu");
        let (_, Some((_, _, open))) = frame(500.0, vec![]) else { panic!("test menu remains open") };
        assert!(!open, "an open submenu closes when its row becomes fully clipped");
    }
    #[test]
    fn layout_menu_goes_through_pages_and_spreads_with_their_shortcuts() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({"pages": 7, "facingPages": true})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            });
            out.textures_delta.clear();
        };
        let key = |k: egui::Key, modifiers: egui::Modifiers| {
            vec![
                egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers },
                egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers },
            ]
        };
        let page = |app: &crate::DesignApp| crate::canvas::current_page(app).unwrap();
        let spread = |app: &crate::DesignApp| {
            let st = app.session.active().unwrap();
            crate::canvas::current_slot(app, &pagenor_tools::layout::CanvasLayout::new(&st.doc, false)).unwrap()
        };
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        // The Layout menu lists them, as InDesign's does, before Go to Page.
        let layout = MENUS.iter().find(|m| m.0 == "Layout").unwrap().1;
        let at = |id: &str| layout.iter().position(|e| e.starts_with(&format!("ui:{id}"))).unwrap();
        assert!(at("view.firstPage") < at("view.previousPage"));
        assert!(at("view.previousPage") < at("view.nextPage"));
        assert!(at("view.nextPage") < at("view.lastPage"));
        assert!(at("view.lastPage") < at("view.nextSpread"));
        assert!(at("view.nextSpread") < at("view.previousSpread"));
        assert!(at("view.previousSpread") < at("view.goToPage"));
        let shift = egui::Modifiers::SHIFT;
        let cmd_shift = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        let alt = egui::Modifiers::ALT;
        // Pages 1 | 2-3 | 4-5 | 6-7.
        frame(&mut app, key(egui::Key::PageDown, shift));
        assert_eq!(page(&app), 1, "Next Page");
        frame(&mut app, key(egui::Key::PageDown, shift));
        assert_eq!(page(&app), 2, "Next Page goes to the right page of the spread");
        frame(&mut app, key(egui::Key::PageUp, shift));
        assert_eq!(page(&app), 1, "Previous Page");
        frame(&mut app, key(egui::Key::PageDown, cmd_shift));
        assert_eq!(page(&app), 6, "Last Page");
        frame(&mut app, key(egui::Key::PageDown, shift));
        assert_eq!(page(&app), 6, "Next Page stops at the last page");
        frame(&mut app, key(egui::Key::PageUp, cmd_shift));
        assert_eq!(page(&app), 0, "First Page");
        frame(&mut app, key(egui::Key::PageUp, shift));
        assert_eq!(page(&app), 0, "Previous Page stops at the first page");
        frame(&mut app, key(egui::Key::PageDown, alt));
        assert_eq!(spread(&app), 1, "Next Spread");
        frame(&mut app, key(egui::Key::PageDown, alt));
        frame(&mut app, key(egui::Key::PageDown, alt));
        frame(&mut app, key(egui::Key::PageDown, alt));
        assert_eq!(spread(&app), 3, "Next Spread stops at the last spread");
        frame(&mut app, key(egui::Key::PageUp, alt));
        assert_eq!(spread(&app), 2, "Previous Spread");
        // The spread is centred, the zoom kept.
        let zoom = app.view().unwrap().zoom;
        app.run("view.previousSpread", json!({})).unwrap();
        let st = app.session.active().unwrap();
        let slot = pagenor_tools::layout::CanvasLayout::new(&st.doc, false).slots[1];
        let (v, r) = (*app.view().unwrap(), app.canvas_rect.unwrap());
        let centre = (v.origin.x + r.width() as f64 / 2.0 / v.zoom, v.origin.y + r.height() as f64 / 2.0 / v.zoom);
        assert!((centre.0 - slot.bounds.center().x).abs() < 1e-6 && (centre.1 - slot.bounds.center().y).abs() < 1e-6);
        assert_eq!(v.zoom, zoom);
    }

    #[test]
    fn tab_and_presentation_hide_floating_panels_too() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.session.execute("file.new", &json!({})).unwrap();
        let ctx = egui::Context::default();
        let frame = |app: &mut crate::DesignApp| {
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    app.logic(&ui.ctx().clone());
                    app.ui(ui);
                });
                out.textures_delta.clear();
            }
        };
        // The icon column's flyout (the classic dock) and a floating panel group (the docking layout).
        let flyout = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("panel_flyout"));
        let group = egui::LayerId::new(egui::Order::Middle, egui::Id::new("pagenor-panel-docking").with(("floating", "preflight")));
        let shown = |layer: egui::LayerId| ctx.memory(|m| m.areas().is_visible(&layer));
        let toggles = [
            ("window.hidePanels", json!({}), json!({})),
            ("window.hidePanelsExceptTools", json!({}), json!({})),
            ("view.screenMode", json!({"mode": "presentation"}), json!({"mode": "normal"})),
        ];
        // Old saved workspaces can still open the classic icon-column flyout.
        app.ui.open_panel = Some("preflight".into());
        frame(&mut app);
        assert!(app.ui.docking.is_none() && shown(flyout));
        for (id, hide, show) in &toggles {
            app.run(id, hide.clone()).unwrap();
            frame(&mut app);
            assert!(!shown(flyout), "{id} hides the flyout");
            app.run(id, show.clone()).unwrap();
            frame(&mut app);
            assert!(shown(flyout), "{id} again brings it back");
        }
        app.run("window.floatPanel", json!({"panel": "preflight", "x": 400, "y": 200})).unwrap();
        frame(&mut app);
        assert!(app.ui.docking.is_some() && shown(group));
        for (id, hide, show) in &toggles {
            app.run(id, hide.clone()).unwrap();
            frame(&mut app);
            assert!(!shown(group), "{id} hides the floating panel");
            app.run(id, show.clone()).unwrap();
            frame(&mut app);
            assert!(shown(group), "{id} again brings it back");
        }
    }
}

#[cfg(test)]
#[path = "menus/tests_eof_readers.rs"]
mod eof_readers_tests;
#[cfg(test)]
#[path = "menus/tests_text_frame_options.rs"]
mod text_frame_options_tests;

#[cfg(test)]
mod typography_regressions {
    use super::*;
    #[test]
    fn typography_workspace_opens_its_panels_from_named_icon_groups_and_resets() {
        let mut app = crate::DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        run_ui(&mut app, "window.workspace", &json!({"name":"Typography"})).unwrap().unwrap();
        assert!(app.ui.control_bar);
        assert!(!app.ui.dock_expanded);
        assert!(app.ui.open_panel.is_none());
        let groups = app.ui.icon_groups.clone().unwrap();
        assert_eq!(groups[0], ["pages", "layers", "swatches"]);
        assert_eq!(groups[4], ["paragraph", "paragraphStyles"]);
        assert_eq!(groups[5], ["character", "characterStyles"]);
        for panel in ["pages", "paragraphStyles", "characterStyles"] {
            run_ui(&mut app, "window.panel", &json!({"panel":panel})).unwrap().unwrap();
            assert!(app.ui.docking.as_ref().is_some_and(|d| d.contains(&panel.to_owned())));
            assert!(app.ui.dock_expanded);
        }
        run_ui(&mut app, "window.resetWorkspace", &json!({})).unwrap().unwrap();
        assert_eq!(app.ui.icon_groups, Some(groups));
        assert!(app.ui.open_panel.is_none());
        assert!(!app.ui.dock_expanded);
        run_ui(&mut app, "window.workspace", &json!({"name":"Essentials"})).unwrap().unwrap();
        assert!(app.ui.icon_groups.is_none());
        assert!(app.ui.dock_expanded);
    }
}

#[cfg(test)]
mod upstream_review11_menu_tests {
    use super::*;
    #[test]
    fn graphic_cell_needs_a_table() {
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect":[72,72,400,400],"content":"text","caret":true})).unwrap();
        assert!(!menu_enabled(&app, "app.graphicCell"));
        app.run("table.insert", json!({"rows":2,"cols":2})).unwrap();
        assert!(menu_enabled(&app, "app.graphicCell"));
    }
}

#[cfg(test)]
mod direction_marks81_tests {
    use super::*;
    #[test]
    fn directional_mark_menu_entries_insert_the_exact_unicode_marks_and_undo() {
        let tree = menu_tree();
        let mut app = DesignApp::new(pagenor_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let f = app.run("frame.create", json!({"rect":[36,36,300,300],"content":"text","caret":true})).unwrap();
        for (label, mark) in [("Left-to-Right Mark", '\u{200e}'), ("Right-to-Left Mark", '\u{200f}')] {
            let mut pending: Vec<&Item> = tree.iter().flat_map(|(_, items)| items.iter()).collect();
            let mut found = None;
            while let Some(item) = pending.pop() {
                match item {
                    Item::Cmd { label: l, id, params, .. } if l == label => {
                        found = Some((id, params));
                        break;
                    }
                    Item::Sub(_, items) => pending.extend(items),
                    _ => {}
                }
            }
            let (id, params) = found.expect("direction marker menu entry");
            assert_eq!(params["text"], mark.to_string());
            assert_eq!(params["raw"], true);
            activate(&mut app, id, params);
        }
        let text = |app: &DesignApp| app.session.doc().unwrap().doc.story(pagenor_doc::StoryId(f["story"].as_u64().unwrap())).unwrap().text.clone();
        assert_eq!(text(&app), "\u{200e}\u{200f}");
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(text(&app), "\u{200e}");
    }
}
