//! md-inputs WP-2 acceptance tests (`plans/md-inputs.md` WP-2).

use super::common::{background_token, checkbox_state, children_of, current_theme, root, test_app};

use bevy_ui_material::components::selection::{Md3Checkbox, Md3RadioButton, Md3Switch};
use bevy_ui_material::core::events::Md3CheckboxValue;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_property::Md3StateProperty;

/// WP-2: builder state-properties resolve at spawn (widget > default),
/// and the no-property default is unchanged.
#[test]
fn builder_state_properties_resolve_at_spawn() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked()
            .fill_color(Md3StateProperty::constant(SemanticToken::Tertiary))
            .border_color(
                Md3StateProperty::new()
                    .with_default(SemanticToken::Secondary)
                    .with_selected(SemanticToken::Error),
            )
            .spawn(&mut commands, parent, &theme)
    };
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .track_color(
                Md3StateProperty::new()
                    .with_default(SemanticToken::Outline)
                    .with_selected(SemanticToken::Error),
            )
            .spawn(&mut commands, parent, &theme)
    };
    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .selected(true)
            .fill_color(Md3StateProperty::constant(SemanticToken::Tertiary))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let indicator = children_of(&app, checkbox)[0];
    assert_eq!(
        background_token(&app, indicator),
        Some(SemanticToken::Tertiary),
        "checkbox fill resolves through the builder property"
    );
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Checked
    );
    let track = children_of(&app, switch)[0];
    assert_eq!(
        background_token(&app, track),
        Some(SemanticToken::Error),
        "selected switch track resolves the selected entry"
    );
    let ring = children_of(&app, radio)[0];
    let dot = children_of(&app, ring)[0];
    assert_eq!(
        background_token(&app, dot),
        Some(SemanticToken::Tertiary),
        "radio dot resolves through fill_color"
    );
}
