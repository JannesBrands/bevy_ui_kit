//! Cupertino Navigation category samples (CUP-N01..N11).

use crate::runtime::SampleContext;

mod common;
mod dialog_route;
mod modal_popup_route;
mod navigation_bar;
mod navigator;
mod page_route;
mod page_scaffold;
mod page_transition;
mod sliver_navigation_bar;
mod tab_bar;
mod tab_scaffold;
mod tab_view;

/// Dispatches `route` to the matching navigation sample, if any.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "cupertino-cupertinonavigationbar" => {
            navigation_bar::spawn(cx);
            true
        }
        "cupertino-cupertinoslivernavigationbar" => {
            sliver_navigation_bar::spawn(cx);
            true
        }
        "cupertino-cupertinopagescaffold" => {
            page_scaffold::spawn(cx);
            true
        }
        "cupertino-cupertinopagetransition" => {
            page_transition::spawn(cx);
            true
        }
        "cupertino-cupertinopageroute" => {
            page_route::spawn(cx);
            true
        }
        "cupertino-cupertinodialogroute" => {
            dialog_route::spawn(cx);
            true
        }
        "cupertino-cupertinomodalpopuproute" => {
            modal_popup_route::spawn(cx);
            true
        }
        "cupertino-cupertinonavigator" => {
            navigator::spawn(cx);
            true
        }
        "cupertino-cupertinotabbar" => {
            tab_bar::spawn(cx);
            true
        }
        "cupertino-cupertinotabscaffold" => {
            tab_scaffold::spawn(cx);
            true
        }
        "cupertino-cupertinotabview" => {
            tab_view::spawn(cx);
            true
        }
        _ => false,
    }
}
