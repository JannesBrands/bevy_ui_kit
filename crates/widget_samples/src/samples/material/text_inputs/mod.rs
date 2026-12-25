//! Material Design 3 Text Inputs sample routes (MD3-T01 through MD3-T05).

mod autocomplete_samples;
mod autofill;
mod fields;
mod form_fields;
mod helpers;
mod search;
mod selection_toolbar;

use crate::runtime::SampleContext;

/// Spawns the Text Inputs sample for `route`, returning `false` when the
/// route is unknown.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "material-md3textfield" => fields::spawn_text_field(cx),
        "material-md3textformfield" => form_fields::spawn_text_form_field(cx),
        "material-md3search" => search::spawn_search(cx),
        "material-md3autocomplete" => autocomplete_samples::spawn_autocomplete(cx),
        "material-text-selection-toolbar" => selection_toolbar::spawn_selection_toolbar(cx),
        _ => return false,
    }
    true
}
