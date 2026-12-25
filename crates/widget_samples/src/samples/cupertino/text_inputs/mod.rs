//! Cupertino Text Inputs category samples (CUP-T01..CUP-T05).

use crate::runtime::SampleContext;

mod autofill;
mod common;
mod form_field_row;
mod magnifier;
mod search_field;
mod selection_toolbar;
mod text_field;

/// Dispatches a text input route to its sample, returning whether it matched.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "cupertino-cupertinotextfield" => {
            text_field::spawn(cx);
            true
        }
        "cupertino-cupertinosearchtextfield" => {
            search_field::spawn(cx);
            true
        }
        "cupertino-cupertinotextformfieldrow" => {
            form_field_row::spawn(cx);
            true
        }
        "cupertino-cupertinotextselectiontoolbar" => {
            selection_toolbar::spawn(cx);
            true
        }
        "cupertino-cupertinotextmagnifier" => {
            magnifier::spawn(cx);
            true
        }
        _ => false,
    }
}
