//! Cupertino Selection category samples (CUP-S01..S07).

use crate::runtime::SampleContext;

mod checkbox;
mod common;
mod menu;
mod radio;
mod segmented;
mod slider;
mod sliding_segmented;
mod switch;

/// Spawns the sample for `route`, returning `false` if the route is unknown.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "cupertino-cupertinocheckbox" => {
            checkbox::spawn(cx);
            true
        }
        "cupertino-cupertinoradio-group" => {
            radio::spawn(cx);
            true
        }
        "cupertino-cupertinoswitch" => {
            switch::spawn(cx);
            true
        }
        "cupertino-cupertinoslider" => {
            slider::spawn(cx);
            true
        }
        "cupertino-cupertinosegmentedcontrol" => {
            segmented::spawn(cx);
            true
        }
        "cupertino-cupertinoslidingsegmentedcontrol" => {
            sliding_segmented::spawn(cx);
            true
        }
        "cupertino-cupertinomenuanchor" => {
            menu::spawn(cx);
            true
        }
        _ => false,
    }
}
