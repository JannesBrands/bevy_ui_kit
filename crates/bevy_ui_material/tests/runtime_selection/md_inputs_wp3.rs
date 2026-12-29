//! md-inputs WP-3 acceptance tests (`plans/md-inputs.md` WP-3).

use super::common::{
    a11y_meta, activate, background_token, border_token, children_of, current_theme, root,
    test_app, test_app_with_ui, tick,
};

use std::time::Duration;

use super::descendants;
use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy::app::App;
use bevy::color::Alpha as _;
use bevy::prelude::Node;
use bevy::prelude::Text;
use bevy::ui::{BackgroundColor, FlexDirection, InlineDirection, Val};

use bevy::ecs::hierarchy::ChildOf;
use bevy_ui_material::components::selection::toggles::{
    RADIO_DOT_DP, RADIO_INNER_DP, RADIO_OUTER_DP,
};
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3CheckboxListTile, Md3CheckboxState, Md3RadioButton, Md3RadioGroupState,
    Md3Switch, Md3TapTargetSize,
};
use bevy_ui_material::core::a11y::{Md3A11yRole, Md3A11yToggled};
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::srgb_matched_color;
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::foundations::theme::LayoutDirection;
use bevy_ui_material::foundations::visual_density::Md3VisualDensity;

fn node_size(app: &App, entity: bevy::ecs::entity::Entity) -> (f32, f32) {
    let node = app.world().get::<Node>(entity).expect("node");
    let Val::Px(w) = node.width else {
        panic!("expected fixed width, got {:?}", node.width);
    };
    let Val::Px(h) = node.height else {
        panic!("expected fixed height, got {:?}", node.height);
    };
    (w, h)
}

/// WP-3/X2+S1: tap-target sizes drive toggle roots; the switch wrapper
/// is 60 wide with the 52 dp track centred inside.
#[test]
fn tap_target_sizes_drive_toggle_roots() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .tap_target_size(Md3TapTargetSize::ShrinkWrap)
            .spawn(&mut commands, parent, &theme)
    };
    let switch_padded = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let switch_shrink = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .tap_target_size(Md3TapTargetSize::ShrinkWrap)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        node_size(&app, checkbox),
        (40.0, 40.0),
        "shrink-wrap checkbox root"
    );
    assert_eq!(
        node_size(&app, switch_padded),
        (60.0, 48.0),
        "padded switch wrapper"
    );
    assert_eq!(
        node_size(&app, switch_shrink),
        (60.0, 40.0),
        "shrink-wrap switch wrapper"
    );
    let track = children_of(&app, switch_padded)[0];
    let track_node = app.world().get::<Node>(track).expect("track node");
    assert_eq!(
        track_node.left,
        Val::Px(4.0),
        "track centred in the 60 dp wrapper"
    );
    assert_eq!(track_node.width, Val::Px(52.0), "track stays 52 dp wide");
}

/// WP-3/R1: effective radio geometry is Ø18 outer with a Ø9 dot.
#[test]
fn radio_geometry_constants_match_flutter_paint() {
    assert!((RADIO_OUTER_DP - 18.0).abs() < f32::EPSILON);
    assert!((RADIO_DOT_DP - 9.0).abs() < f32::EPSILON);
    assert!((RADIO_INNER_DP - 14.0).abs() < f32::EPSILON);
}

/// WP-3/R2: a per-button toggleable deselects in a non-toggleable group.
#[test]
fn per_button_toggleable_deselects_in_mixed_group() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let option = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1)
            .toggleable(true)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    app.update();
    activate(&mut app, option);
    assert_eq!(
        app.world()
            .get::<Md3RadioGroupState>(group)
            .expect("group state")
            .selected_index,
        Some(1)
    );
    activate(&mut app, option);
    assert_eq!(
        app.world()
            .get::<Md3RadioGroupState>(group)
            .expect("group state")
            .selected_index,
        None,
        "toggleable button clears its own selection"
    );
}

/// WP-3/SE1: the group owner carries the `RadioGroup` role; a semantic
/// label overrides the visible label in a11y meta.
#[test]
fn radio_group_container_meta_and_semantic_label() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(1)))
        .id();
    let _option = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .label("Visible")
            .semantic_label("Agree to terms")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        a11y_meta(&app, group).role,
        Md3A11yRole::RadioGroup,
        "group owner is the RadioGroup container"
    );
    assert_eq!(
        a11y_meta(&app, checkbox).label.as_deref(),
        Some("Agree to terms"),
        "semantic label wins over the visible label"
    );
}

/// WP-3/SE1: toggling a list-tile control refreshes the row meta.
#[test]
fn list_tile_row_meta_follows_control_toggle() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let row = {
        let mut commands = app.world_mut().commands();
        Md3CheckboxListTile::new("Notifications").spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(a11y_meta(&app, row).toggled, Some(Md3A11yToggled::False));
    let control = descendants(&app, row)
        .into_iter()
        .find(|entity| app.world().get::<Md3CheckboxState>(*entity).is_some())
        .expect("checkbox control");
    activate(&mut app, control);
    assert_eq!(
        a11y_meta(&app, row).toggled,
        Some(Md3A11yToggled::True),
        "row meta follows the control toggle"
    );
}
#[test]
fn switch_pressed_thumb_grows_to_pressed_circle_after_the_deadline_and_restores_on_release() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    // Root children: painted track, outline sibling, then the thumb.
    let thumb = children_of(&app, switch)[2];
    let thumb_width = |app: &App| match app.world().get::<Node>(thumb).expect("thumb").width {
        Val::Px(width) => width,
        other => panic!("unexpected width {other:?}"),
    };
    let thumb_height = |app: &App| match app.world().get::<Node>(thumb).expect("thumb").height {
        Val::Px(height) => height,
        other => panic!("unexpected height {other:?}"),
    };
    assert_eq!(thumb_width(&app), 16.0);

    app.world_mut()
        .get_mut::<Md3InteractionState>(switch)
        .expect("interaction state")
        .pressed = true;
    app.update();
    // Flutter's tap recognizer fires onTapDown only at its 100 ms
    // press deadline (`kPressTimeout`, `gestures/constants.dart:14`),
    // so the thumb stays at its resting diameter through the first
    // 100 ms of the press.
    assert_eq!(thumb_width(&app), 16.0, "no morph before the deadline");
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        thumb_width(&app),
        16.0,
        "at the deadline frame the reaction has just started"
    );
    // The reaction then grows the thumb as a *circle* toward the
    // pressed radius (`pressedThumbRadius` = 14 dp,
    // `switch_defaults_m3.g.dart:192`; `switch.dart:1608-1609`): at
    // 50 ms into the 100 ms `fastOutSlowIn` run the eased reaction is
    // 0.7756 and the radius lerps 8 -> 14 dp, giving a ~25.3 dp
    // circle. The 34x22 transitional rectangle appears only
    // mid-travel of the position TweenSequence during a toggle
    // (`switch.dart:1550-1591`), never as a press morph.
    tick(&mut app, Duration::from_millis(50));
    let mid = thumb_width(&app);
    assert!(
        (mid - 2.0 * (8.0 + 6.0 * 0.7756)).abs() < 0.15,
        "half-way through the reaction the thumb is a ~25.3 dp circle, got {mid} dp"
    );
    assert_eq!(thumb_height(&app), mid, "the pressed growth stays circular");
    tick(&mut app, Duration::from_millis(50));
    assert_eq!(
        thumb_width(&app),
        28.0,
        "the pressed thumb is the 28 dp circle"
    );
    assert_eq!(thumb_height(&app), 28.0);

    app.world_mut()
        .get_mut::<Md3InteractionState>(switch)
        .expect("interaction state")
        .pressed = false;
    app.update();
    assert_eq!(
        thumb_width(&app),
        28.0,
        "the release morph starts from the pressed diameter"
    );
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        thumb_width(&app),
        16.0,
        "releasing restores the resting diameter"
    );
}

/// md-inputs WP-3/T11: the theme visual density sizes the toggle tap
/// targets exactly like Flutter (`checkbox.dart:514-526`,
/// `radio.dart:736-748`: base 48/40 dp plus
/// `VisualDensity.baseSizeAdjustment` = density * 4 dp; Compact is
/// -2/-2, so padded 48 -> 40 and shrink-wrap 40 -> 32).
#[test]
fn compact_density_shrinks_toggle_tap_targets() {
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.visual_density = Md3VisualDensity::COMPACT;

    let checkbox_padded = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let checkbox_shrink = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .tap_target_size(Md3TapTargetSize::ShrinkWrap)
            .spawn(&mut commands, parent, &theme)
    };
    let radio_padded = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0).spawn(&mut commands, parent, &theme)
    };
    let switch_padded = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let switch_shrink = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .tap_target_size(Md3TapTargetSize::ShrinkWrap)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(node_size(&app, checkbox_padded), (40.0, 40.0));
    assert_eq!(node_size(&app, checkbox_shrink), (32.0, 32.0));
    assert_eq!(node_size(&app, radio_padded), (40.0, 40.0));
    assert_eq!(node_size(&app, switch_padded), (60.0, 40.0));
    assert_eq!(node_size(&app, switch_shrink), (60.0, 32.0));
}

fn assert_disc_color_close(actual: bevy::color::Color, expected: bevy::color::Color) {
    let actual = actual.to_srgba();
    let expected = expected.to_srgba();
    assert!(
        (actual.red - expected.red).abs() < 1e-4
            && (actual.green - expected.green).abs() < 1e-4
            && (actual.blue - expected.blue).abs() < 1e-4
            && (actual.alpha - expected.alpha).abs() < 1e-4,
        "disc colour {actual:?} vs expected {expected:?}"
    );
}

fn disc_color(app: &App, disc: bevy::ecs::entity::Entity) -> bevy::color::Color {
    app.world()
        .get::<BackgroundColor>(disc)
        .expect("disc background")
        .0
}

fn set_interaction(app: &mut App, entity: bevy::ecs::entity::Entity, hovered: bool, pressed: bool) {
    let mut state = app
        .world_mut()
        .get_mut::<Md3InteractionState>(entity)
        .expect("interaction state");
    state.hovered = hovered;
    state.pressed = pressed;
}

/// md-inputs WP-3/T12: a hovered interaction feeds the checkbox
/// border resolver (custom hovered `borderColor` wins) and releasing
/// hover repaints the resting token — the repaint reads the live root
/// interaction instead of a blank state.
#[test]
fn checkbox_hover_repaints_custom_border_token() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .border_color(Md3StateProperty::new().with_hovered(SemanticToken::Tertiary))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let indicator = children_of(&app, checkbox)[0];
    assert_eq!(
        border_token(&app, indicator),
        Some(SemanticToken::OnSurfaceVariant),
        "resting box keeps the default outline"
    );

    set_interaction(&mut app, checkbox, true, false);
    app.update();
    app.update();
    assert_eq!(
        border_token(&app, indicator),
        Some(SemanticToken::Tertiary),
        "hovered custom borderColor resolves from the live interaction"
    );

    set_interaction(&mut app, checkbox, false, false);
    app.update();
    app.update();
    assert_eq!(
        border_token(&app, indicator),
        Some(SemanticToken::OnSurfaceVariant),
        "leaving hover repaints the resting outline"
    );
}

/// md-inputs WP-3/T12: pressed overlay hues swap by selection for
/// checkbox and radio (`checkbox.dart`/`radio.dart` › `overlayColor`),
/// and a hovered unselected radio ring fills with `onSurface`
/// (`_RadioDefaultsM3.fillColor`).
#[test]
fn pressed_overlay_swaps_and_radio_hover_fill_reacts() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let unchecked = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let checked = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked().spawn(&mut commands, parent, &theme)
    };
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let radio_unselected = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    let radio_selected = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1)
            .selected(true)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    app.update();
    app.update();

    set_interaction(&mut app, unchecked, false, true);
    set_interaction(&mut app, checked, false, true);
    set_interaction(&mut app, radio_unselected, true, false);
    set_interaction(&mut app, radio_selected, false, true);
    app.update();
    app.update();

    // Past the 100 ms tap deadline plus the 100 ms reaction, the
    // pressed disc colours swap by selection (pressed unselected
    // reacts primary, pressed selected onSurface, at 10 %).
    for _ in 0..20 {
        tick(&mut app, Duration::from_millis(10));
    }
    let scheme = current_theme(&app).color_scheme();
    let pressed_color = |token: SemanticToken| {
        srgb_matched_color(scheme.color(token).with_alpha(0.10), scheme.surface, 0.10)
    };
    assert_disc_color_close(
        disc_color(&app, children_of(&app, unchecked)[2]),
        pressed_color(SemanticToken::Primary),
    );
    assert_disc_color_close(
        disc_color(&app, children_of(&app, checked)[2]),
        pressed_color(SemanticToken::OnSurface),
    );
    let ring = children_of(&app, radio_unselected)[0];
    assert_eq!(
        border_token(&app, ring),
        Some(SemanticToken::OnSurface),
        "hovered unselected radio ring reacts onSurface"
    );
    assert_disc_color_close(
        disc_color(&app, children_of(&app, radio_selected)[1]),
        pressed_color(SemanticToken::OnSurface),
    );
}

/// md-inputs WP-3/T12: a hovered switch resolves its custom
/// `trackColor` from the live interaction on repaint.
#[test]
fn switch_hover_repaints_custom_track_token() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false)
            .track_color(Md3StateProperty::new().with_hovered(SemanticToken::Tertiary))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let track = children_of(&app, switch)[0];
    assert_eq!(
        background_token(&app, track),
        Some(SemanticToken::SurfaceContainerHighest),
        "resting track keeps the M3 default"
    );

    set_interaction(&mut app, switch, true, false);
    app.update();
    app.update();
    assert_eq!(
        background_token(&app, track),
        Some(SemanticToken::Tertiary),
        "hovered custom trackColor resolves from the live interaction"
    );
}

/// md-inputs WP-3/T13: checkboxes/switches publish only `toggled`
/// (never `selected`, `checkbox.dart:615-618`,
/// `switch.dart:1075-1076`), while radio members are mutually
/// exclusive and always publish an explicit selected value
/// (`raw_radio.dart:225-227`).
#[test]
fn a11y_selected_only_on_genuine_selected_roles() {
    use bevy_a11y::AccessibilityNode;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked().spawn(&mut commands, parent, &theme)
    };
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let radio_selected = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .selected(true)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    let radio_unselected = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    app.update();
    app.update();
    app.update();

    let node = |entity| {
        app.world()
            .get::<AccessibilityNode>(entity)
            .map(|node| node.0.clone())
            .expect("published a11y node")
    };
    let checkbox_prefix = node(checkbox);
    assert_eq!(
        checkbox_prefix.toggled(),
        Some(accesskit::Toggled::True),
        "checked checkbox reports toggled"
    );
    assert_eq!(
        checkbox_prefix.is_selected(),
        None,
        "checkbox never leaks a selected flag"
    );
    let switch_prefix = node(switch);
    assert_eq!(switch_prefix.toggled(), Some(accesskit::Toggled::True));
    assert_eq!(
        switch_prefix.is_selected(),
        None,
        "switch never leaks a selected flag"
    );
    assert_eq!(
        node(radio_selected).is_selected(),
        Some(true),
        "selected radio publishes an explicit true"
    );
    assert_eq!(
        node(radio_unselected).is_selected(),
        Some(false),
        "unselected radio publishes an explicit false"
    );
    assert!(
        a11y_meta(&app, radio_selected).mutually_exclusive,
        "radio spawn marks group membership mutually exclusive"
    );
    assert!(
        a11y_meta(&app, radio_unselected).mutually_exclusive,
        "every radio member is mutually exclusive"
    );
}

/// md-inputs WP-3/T31: a visible side label is a real flex child of a
/// measured row (no estimated advance margin, no absolute wrapper);
/// under RTL the row direction mirrors so the label sits *before* the
/// control (`checkbox_list_tile.dart:593-621` affinity).
#[test]
fn side_label_is_a_measured_flex_child_and_mirrors_in_rtl() {
    let mut app = test_app_with_ui();
    let parent = root(&mut app);

    let ltr_theme = current_theme(&app);
    let ltr_checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .label("Four wheel drive")
            .spawn(&mut commands, parent, &ltr_theme)
    };
    let mut rtl_theme = current_theme(&app);
    rtl_theme.direction = LayoutDirection::Rtl;
    let rtl_checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .label("Four wheel drive")
            .spawn(&mut commands, parent, &rtl_theme)
    };
    app.update();
    app.update();

    let row_of = |entity| {
        app.world()
            .get::<ChildOf>(entity)
            .expect("control has a parent")
            .parent()
    };
    let ltr_row = row_of(ltr_checkbox);
    let rtl_row = row_of(rtl_checkbox);
    for (row, direction) in [
        (ltr_row, InlineDirection::Ltr),
        (rtl_row, InlineDirection::Rtl),
    ] {
        let row_node = app.world().get::<Node>(row).expect("row node");
        assert_eq!(row_node.flex_direction, FlexDirection::Row);
        assert_eq!(
            row_node.direction, direction,
            "row follows the theme direction"
        );
        assert_eq!(
            row_node.column_gap,
            Val::Px(8.0),
            "label gap is the flex gap"
        );
        assert_eq!(row_node.width, Val::Auto, "row measures its content");
        let row_children = children_of(&app, row);
        assert_eq!(row_children.len(), 2, "row holds control + label");
        let label_text = app
            .world()
            .get::<Text>(row_children[1])
            .expect("second flex child is the label text");
        assert_eq!(label_text.0, "Four wheel drive");
    }

    // The control keeps its tap-target geometry and carries no
    // estimated label margin any more.
    let control_node = app.world().get::<Node>(ltr_checkbox).expect("control node");
    assert_eq!(control_node.width, Val::Px(48.0));
    assert_eq!(control_node.margin.right, Val::Px(0.0));

    // Real layout: Taffy measures the row as control + gap + the label's
    // own measured text width (headless font fallback may measure the
    // glyphs at zero, so the invariant is the sum, not a font metric).
    let computed_size = |entity| {
        app.world()
            .get::<bevy::ui::ComputedNode>(entity)
            .map_or_else(|| bevy::math::Vec2::ZERO, bevy::ui::ComputedNode::size)
    };
    let row_size = computed_size(ltr_row);
    let label_entity = children_of(&app, ltr_row)[1];
    let expected = computed_size(ltr_checkbox).x + 8.0 + computed_size(label_entity).x;
    assert!(
        (row_size.x - expected).abs() < 0.5,
        "measured row width {} equals control + gap + measured label ({expected})",
        row_size.x
    );
    assert!(
        row_size.x >= 48.0 + 8.0,
        "row reserves at least control + gap: {}",
        row_size.x
    );

    // RTL: the label's laid-out position is left of the control.
    let x_of = |entity| {
        app.world()
            .get::<bevy::ui::UiGlobalTransform>(entity)
            .map_or(0.0, |transform| transform.translation.x)
    };
    let rtl_children = children_of(&app, rtl_row);
    assert!(
        x_of(rtl_children[1]) < x_of(rtl_checkbox),
        "RTL label sits before (left of) the control"
    );
}
