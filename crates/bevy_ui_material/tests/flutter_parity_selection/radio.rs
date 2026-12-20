use super::common::{children_of, current_theme, node, px, root, settle, test_app};

use super::background;

use bevy::ecs::entity::Entity;

use bevy_ui_material::components::selection::{Md3RadioButton, Md3RadioGroupState};

use bevy_ui_material::core::states::Md3Selected;

use bevy_ui_material::foundations::color::SemanticToken;

use bevy_ui_material::foundations::theme::ThemeBorderColor;

/// Ports `radio_test.dart` -> 'Radio control test'.
#[test]
fn radio_group_selects_exactly_one() {
    let mut group = Md3RadioGroupState::new(3);
    assert!(group.select(0));
    assert!(!group.select(0));
    assert_eq!(group.selected_index, Some(0));
    assert!(group.select(2));
    assert_eq!(group.selected_index, Some(2));
    assert!(!group.is_selected(0));
    assert!(group.is_selected(2));

    let event = group
        .selected_event(Entity::PLACEHOLDER)
        .expect("selection event");
    assert_eq!(event.index, 2);

    group.clear();
    assert_eq!(group.selected_index, None);
    assert!(group.selected_event(Entity::PLACEHOLDER).is_none());
}

/// Ports `radio_test.dart` -> 'Radio disabled'.
#[test]
fn radio_group_ignores_disabled_and_out_of_range() {
    let mut disabled = Md3RadioGroupState::new(3).with_disabled();
    assert!(!disabled.select(0));
    assert_eq!(disabled.selected_index, None);

    let mut group = Md3RadioGroupState::new(3);
    assert!(!group.select(3));
    assert!(!group.select(usize::MAX));
    assert_eq!(group.selected_index, None);
}

/// Ports `radio_test.dart` -> '`Material3` - Radio button default colors'.
#[test]
fn radio_selected_option_renders_primary_dot() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    assert!(app.world().entity(entity).get::<Md3Selected>().is_some());
    let ring = children_of(&app, entity)
        .first()
        .copied()
        .expect("radio ring");
    assert_eq!(
        app.world()
            .entity(ring)
            .get::<ThemeBorderColor>()
            .expect("ring token")
            .0,
        SemanticToken::Primary
    );
    let dot = children_of(&app, ring).first().copied().expect("radio dot");
    assert_eq!(background(&app, dot), scheme.primary);
}

/// Ports `radio_test.dart` -> '`Material3` - Radio button default colors'
/// (indicator geometry).
#[test]
fn radio_indicator_matches_eighteen_dp_outer() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let ring = children_of(&app, entity)
        .first()
        .copied()
        .expect("radio ring");
    // WP-3/R1 target geometry: an 18 dp border box with a 2 dp stroke
    // (Flutter's 16 dp paint rect with centred stroke) leaves a 14 dp
    // face and room for the 9 dp selection dot with a 2.5 dp gap.
    assert!((px(node(&app, ring).width) - 18.0).abs() < 1e-3);
    let dot = children_of(&app, ring).first().copied().expect("radio dot");
    // An unselected radio has no inner dot; it scales from 0 to 9 dp over the
    // 200 ms toggle transition when selected.
    assert!((px(node(&app, dot).width) - 0.0).abs() < 1e-3);
}
