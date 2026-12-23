//! Cupertino Containment category samples (CUP-X01..X10).

use crate::runtime::SampleContext;

mod action_sheet;
mod common;
mod dialog;
mod expansion_tile;
mod form_row;
mod form_section;
mod hairline;
mod list_section;
mod list_tile;
mod popup_surface;
mod sheet;

/// Routes a Cupertino containment sample id to its page, returning `true`
/// if handled.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "cupertino-cupertinoalertdialog-dialogaction" => {
            dialog::spawn(cx);
            true
        }
        "cupertino-cupertinoactionsheet" => {
            action_sheet::spawn(cx);
            true
        }
        "cupertino-cupertinosheet" => {
            sheet::spawn(cx);
            true
        }
        "cupertino-cupertinopopupsurface" => {
            popup_surface::spawn(cx);
            true
        }
        "cupertino-cupertinolisttile" => {
            list_tile::spawn(cx);
            true
        }
        "cupertino-cupertinolistsection" => {
            list_section::spawn(cx);
            true
        }
        "cupertino-cupertinoformsection" => {
            form_section::spawn(cx);
            true
        }
        "cupertino-cupertinoformrow" => {
            form_row::spawn(cx);
            true
        }
        "cupertino-cupertinoexpansiontile" => {
            expansion_tile::spawn(cx);
            true
        }
        "cupertino-cupertinohairline" => {
            hairline::spawn(cx);
            true
        }
        _ => false,
    }
}
