//! Cupertino Actions category samples (CUP-A01..A02).

use crate::runtime::SampleContext;

mod button;
mod common;
mod context_menu;

/// Routes a Cupertino actions sample id to its page, returning `true` if
/// handled.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "cupertino-cupertinobutton" => {
            button::spawn(cx);
            true
        }
        "cupertino-cupertinocontextmenu" => {
            context_menu::spawn(cx);
            true
        }
        _ => false,
    }
}
