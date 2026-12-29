//! Plug-ins that ship with Pagenor.
//!
//! A plug-in adds optional commands under the Plug-ins menu. It works through the document's
//! ordinary attributes, so a layout made with one opens the same without it. To add one, write a
//! module here, list its commands in [`specs`] and its menu entries in the UI crate's `MENUS`.
//! See `docs/plugins.md`.

pub mod natural_spacing;

use crate::cmd::CommandSpec;

pub(crate) fn specs() -> Vec<CommandSpec> {
    natural_spacing::specs()
}
