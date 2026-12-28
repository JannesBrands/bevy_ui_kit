use super::common::{current_theme, root, test_app};

use bevy::ecs::entity::Entity;
use bevy::prelude::{Node, Val};

use bevy_ui_material::components::actions::{
    Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState, SegmentedButton,
};

/// WP-4: segment padding follows the scaled `TextButton` stages and compact
/// density lowers the segment floor and bar height.
#[test]
fn segmented_padding_scales_with_text_scale() {
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.set_text_scale(2.0);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    let surface = app
        .world()
        .entity(items[0])
        .get::<Md3SegmentItem>()
        .expect("item")
        .surface;
    // 2x stage: horizontal padding 8 dp (`text_button.dart:441-448`).
    assert_eq!(
        app.world().get::<Node>(surface).expect("node").padding.left,
        Val::Px(8.0)
    );
}

/// WP-4: compact density gives segmented buttons a 32 dp bar in a 40 dp
/// tap target with a 56 dp segment floor.
#[test]
fn segmented_compact_density_lowers_bar_and_floor() {
    use bevy_ui_material::Md3VisualDensity;

    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.visual_density = Md3VisualDensity::COMPACT;
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        app.world().get::<Node>(group).expect("node").height,
        Val::Px(40.0)
    );
    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    for item in items {
        // 56 dp compact floor (`childWidth`) minus the 2/2 dp outline
        // share: the painted group measures 2 × 56 dp.
        assert_eq!(
            app.world().get::<Node>(item).expect("node").width,
            Val::Px(55.0)
        );
    }
}

/// WP-5: RTL segmented groups reverse the row, mirror the end radii, and
/// centre each divider half on the boundary's right (leading) side.
#[test]
fn rtl_segmented_group_mirrors_radii_and_divider() {
    use bevy_ui_material::LayoutDirection;

    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.direction = LayoutDirection::Rtl;
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        app.world().get::<Node>(group).expect("node").flex_direction,
        bevy::prelude::FlexDirection::RowReverse
    );
    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    let surface_of = |item: Entity| {
        app.world()
            .entity(item)
            .get::<Md3SegmentItem>()
            .expect("item")
            .surface
    };
    let first = surface_of(items[0]);
    let radii = app.world().get::<Node>(first).expect("node").border_radius;
    assert_eq!(radii.top_right.x, Val::Px(19.0));
    assert_eq!(radii.top_left.x, Val::Px(0.0));
    let second_border = app
        .world()
        .get::<Node>(surface_of(items[1]))
        .expect("node")
        .border;
    // The centred divider splits across the boundary: the second segment
    // paints its half on both boundary sides (right towards the first,
    // left towards the third).
    assert_eq!(second_border.right, Val::Px(0.5));
    assert_eq!(second_border.left, Val::Px(0.5));
}

/// WP-2: per-segment tooltips attach to the segment root.
#[test]
fn segmented_segment_tooltip_attaches_to_item() {
    use bevy_ui_material::components::communication::Md3TooltipState;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment_tooltip("One day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    assert!(app.world().get::<Md3TooltipState>(items[0]).is_some());
    assert!(app.world().get::<Md3TooltipState>(items[1]).is_none());
}

/// WP-8: single-select segments are mutually exclusive, multi-select
/// segments are not, and neighbouring segments get deterministic
/// directional edges (mirrored in RTL).
#[test]
fn segmented_mutually_exclusive_and_directional_edges() {
    use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};
    use bevy_ui_material::LayoutDirection;
    use bevy_ui_material::core::a11y::Md3A11yMeta;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let single = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    let multi = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items_of = |group: Entity| {
        app.world()
            .entity(group)
            .get::<SegmentedButton>()
            .expect("group")
            .items
            .clone()
    };
    let single_items = items_of(single);
    let multi_items = items_of(multi);
    for item in &single_items {
        assert!(
            app.world()
                .get::<Md3A11yMeta>(*item)
                .expect("meta")
                .mutually_exclusive
        );
    }
    for item in &multi_items {
        assert!(
            !app.world()
                .get::<Md3A11yMeta>(*item)
                .expect("meta")
                .mutually_exclusive
        );
    }

    let map = app
        .world()
        .get_resource::<DirectionalNavigationMap>()
        .expect("directional map");
    let forward = map
        .neighbors
        .get(&single_items[0])
        .expect("neighbours")
        .get(bevy::math::CompassOctant::East);
    assert_eq!(forward, NavNeighbor::Set(single_items[1]));

    // RTL mirrors the edge direction.
    let mut rtl_app = test_app();
    let rtl_parent = root(&mut rtl_app);
    let mut rtl_theme = current_theme(&rtl_app);
    rtl_theme.direction = LayoutDirection::Rtl;
    let rtl_group = {
        let mut commands = rtl_app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, rtl_parent, &rtl_theme)
    };
    rtl_app.update();
    let rtl_items = rtl_app
        .world()
        .entity(rtl_group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    let rtl_neighbors = rtl_app
        .world()
        .get_resource::<DirectionalNavigationMap>()
        .expect("map")
        .neighbors
        .get(&rtl_items[0])
        .expect("rtl neighbours")
        .clone();
    assert_eq!(
        rtl_neighbors.get(bevy::math::CompassOctant::West),
        NavNeighbor::Set(rtl_items[1]),
        "rtl forward edge points west at the next segment"
    );
}

/// WP-9: accented Latin labels measure by their base-letter advances and
/// combining marks are free, so "Café", "Cafe\u{301}", and "Cafe" segments
/// share one width.
#[test]
fn segmented_accented_labels_measure_like_ascii() {
    let segment_width = |label: &str| {
        let mut app = test_app();
        let parent = root(&mut app);
        let theme = current_theme(&app);
        let group = {
            let mut commands = app.world_mut().commands();
            Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .segment(label)
                .spawn(&mut commands, parent, &theme)
        };
        app.update();
        let items = app
            .world()
            .entity(group)
            .get::<SegmentedButton>()
            .expect("group")
            .items
            .clone();
        app.world().get::<Node>(items[0]).expect("node").width
    };

    assert_eq!(segment_width("Café"), segment_width("Cafe"));
    assert_eq!(segment_width("Cafe\u{301}"), segment_width("Cafe"));
    assert_eq!(segment_width("München"), segment_width("Munchen"));
}

/// WP-9: action labels shrink to available width (`flex_shrink` 1,
/// `min_width` 0) at the common, segmented, and chip spawn sites.
#[test]
fn action_labels_shrink_to_available_width() {
    use bevy_ui_material::components::actions::Md3CommonButton;
    use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("A very long label that must not overflow").spawn(
            &mut commands,
            parent,
            &theme,
        )
    };
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A very long segment label")
            .spawn(&mut commands, parent, &theme)
    };
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("A very long chip label", Md3ChipKind::Filter).spawn(
            &mut commands,
            parent,
            &theme,
        )
    };
    app.update();

    let shrinkable = |entity: Entity| {
        let node = app.world().get::<Node>(entity).expect("node");
        assert_eq!(node.flex_shrink, 1.0);
        assert_eq!(node.min_width, Val::Px(0.0));
    };
    // Labels are found by their text content (slot glyphs carry other text).
    let label_text = |root: Entity, text: &str| {
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if app
                .world()
                .get::<bevy::prelude::Text>(entity)
                .is_some_and(|found| found.0 == text)
            {
                return entity;
            }
            if let Some(children) = app.world().get::<bevy::prelude::Children>(entity) {
                stack.extend(children.iter().copied());
            }
        }
        panic!("label {text:?} not found under {root:?}");
    };
    let common_label = label_text(button, "A very long label that must not overflow");
    let common_node = app
        .world()
        .get::<Node>(common_label)
        .expect("common button label node");
    assert_eq!(
        common_node.flex_shrink, 0.0,
        "common button labels keep their intrinsic width; the wrapping row wraps whole buttons"
    );
    shrinkable(label_text(group, "A very long segment label"));
    shrinkable(label_text(chip, "A very long chip label"));
}

/// WP-2: a divider keeps the enabled outline while either neighbour is
/// enabled and drops to the disabled tint only between two disabled
/// segments.
#[test]
fn segmented_divider_follows_neighbour_states() {
    use bevy::app::App;
    use bevy_ui_material::SemanticToken;
    use bevy_ui_material::foundations::theme::ThemeBorderColor;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .segment_disabled(true)
            .segment("C")
            .segment_disabled(true)
            .segment("D")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    let surface_of = |app: &App, item: Entity| {
        app.world()
            .entity(item)
            .get::<Md3SegmentItem>()
            .expect("item")
            .surface
    };
    // Dividers centre on the boundaries, so "B" (disabled) carries the
    // enabled outline on its left half (boundary with enabled "A") and
    // the disabled tint on its right half (boundary with disabled "C"):
    // mixed halves keep explicit per-side colours and no theme binding,
    // which would repaint every side with the outline role.
    let outline = theme.color_scheme().color(SemanticToken::Outline);
    let border_of = |app: &App, item: Entity| {
        *app.world()
            .entity(surface_of(app, item))
            .get::<bevy::prelude::BorderColor>()
            .expect("surface border colour")
    };
    let b_border = border_of(&app, items[1]);
    assert_eq!(b_border.left, outline);
    assert_ne!(b_border.right, outline);
    assert!(
        app.world()
            .get::<ThemeBorderColor>(surface_of(&app, items[1]))
            .is_none()
    );
    // "C" mirrors that: disabled tint towards "B", enabled outline towards
    // enabled "D".
    let c_border = border_of(&app, items[2]);
    assert_ne!(c_border.left, outline);
    assert_eq!(c_border.right, outline);
    assert!(
        app.world()
            .get::<ThemeBorderColor>(surface_of(&app, items[2]))
            .is_none()
    );
    // The end segments paint a single enabled half each (trailing for
    // "A", leading for "D") and keep the enabled outline binding.
    assert_eq!(border_of(&app, items[0]).right, outline);
    assert_eq!(
        app.world()
            .get::<ThemeBorderColor>(surface_of(&app, items[0]))
            .map(|binding| binding.0),
        Some(SemanticToken::Outline)
    );
    assert_eq!(border_of(&app, items[3]).left, outline);
    assert_eq!(
        app.world()
            .get::<ThemeBorderColor>(surface_of(&app, items[3]))
            .map(|binding| binding.0),
        Some(SemanticToken::Outline)
    );
    // Disabled selected fill is transparent in Flutter: no container token
    // anywhere on the disabled segments' surfaces.
    for item in [items[1], items[2]] {
        assert!(
            app.world()
                .get::<bevy_ui_material::foundations::theme::ThemeBackgroundColor>(surface_of(
                    &app, item
                ))
                .is_none()
        );
    }
}
