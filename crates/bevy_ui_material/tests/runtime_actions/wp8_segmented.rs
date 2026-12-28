//! md-buttons WP-8 (re-audit A04): segmented `expandedInsets` with
//! expanded clamping, flat group-style overrides, stable segment values
//! and the additive `Md3SegmentSelectionChanged` event, and the dynamic
//! segment set (component mutation respawns the group in place).
//!
//! Flutter references: `expandedInsets` non-null expands to the parent
//! size with the insets as padding (`segmented_button.dart:211-216,693,701`,
//! `_calculateHorizontalChildSize` `:950-970`, expanded test
//! `segmented_button_test.dart:982`), `ButtonSegment.value`
//! (`segmented_button.dart:30-56`) feeding `onSelectionChanged(Set<T>)`
//! (`:184-191`), and the `styleFrom` colour parameters (`:282-356`).

use super::common::{activate, current_theme, root, test_app, test_app_with_ui};

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::{AlignSelf, Color, FlexDirection, Node, Text, Val};
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderColor, ComputedNode};

use bevy_ui_material::components::actions::{
    Md3ExpandedInsets, Md3Segment, Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState,
    Md3SegmentedDirection, Md3SegmentedStyle, SegmentedButton,
};
use bevy_ui_material::core::events::{
    Md3MultiSelectionChanged, Md3SegmentSelectionChanged, Md3SelectionChanged,
};
use bevy_ui_material::core::states::Md3Selected;
use bevy_ui_material::foundations::theme::{
    ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor,
};

/// Clones the `SegmentedButton` spec off the group root.
fn spec_of(app: &App, root: Entity) -> SegmentedButton {
    app.world()
        .entity(root)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .clone()
}

/// Clones the `Node` of an entity.
fn node_of(app: &App, entity: Entity) -> Node {
    app.world().get::<Node>(entity).expect("node").clone()
}

/// Returns the decorative surface child of a segment item.
fn surface_of(app: &App, item: Entity) -> Entity {
    app.world()
        .entity(item)
        .get::<Md3SegmentItem>()
        .expect("segment item")
        .surface
}

/// Returns the 40 dp outline pill child of a segmented group (the root
/// child that is not a segment item).
fn pill_of(app: &App, segmented: Entity) -> Entity {
    let items = spec_of(app, segmented).items;
    app.world()
        .get::<bevy::ecs::hierarchy::Children>(segmented)
        .expect("group children")
        .iter()
        .copied()
        .find(|child| !items.contains(child))
        .expect("outline pill child")
}

/// Observes `Md3SegmentSelectionChanged` and records `(indices, values)`.
fn observe_segment_selection(
    app: &mut App,
    entity: Entity,
) -> Arc<Mutex<Vec<(Vec<usize>, Vec<u64>)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SegmentSelectionChanged>| {
            sink.lock()
                .expect("segment selection log")
                .push((event.indices.clone(), event.values.clone()));
        });
    events
}

/// Spawns the canonical WP-8 fixture: three valued segments, first selected.
fn spawn_valued(app: &mut App, parent: Entity, mode: Md3SegmentedButtonState) -> Entity {
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3SegmentedButton::new(mode)
        .segment("Day")
        .segment_value(10)
        .segment("Week")
        .segment_value(20)
        .segment("Month")
        .segment_value(30)
        .selected([0])
        .spawn(&mut commands, parent, &theme)
}

#[test]
fn expanded_insets_pad_root_expand_and_zero_insets_still_expand() {
    // Flutter: `expandedInsets: EdgeInsets.zero` already fills the parent
    // (`segmented_button_test.dart:982-1011`); non-zero insets add padding
    // around the pill (`segmented_button.dart:693`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (inset_group, zero_group) = {
        let mut commands = app.world_mut().commands();
        (
            Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .expanded_insets(Md3ExpandedInsets::new(10.0, 5.0))
                .segment("Day")
                .segment("Week")
                .selected([0])
                .spawn(&mut commands, parent, &theme),
            Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .expanded_insets(Md3ExpandedInsets::ZERO)
                .segment("Day")
                .segment("Week")
                .spawn(&mut commands, parent, &theme),
        )
    };
    app.update();

    // Non-null insets expand even though the legacy flag stays false.
    let spec = spec_of(&app, inset_group);
    assert_eq!(
        spec.expanded_insets,
        Some(Md3ExpandedInsets::new(10.0, 5.0))
    );
    assert!(!spec.expanded);
    assert!(spec.is_effectively_expanded());

    // Root: fills the parent width, stretches cross-axis, 1 dp outline
    // inset + expandedInsets as padding (10 dp sides, 5 dp top/bottom),
    // and the 48 dp tap box grows by the vertical insets (48 + 2*5).
    let root_node = node_of(&app, inset_group);
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.align_self, AlignSelf::Stretch);
    assert_eq!(root_node.padding.left, Val::Px(11.0));
    assert_eq!(root_node.padding.right, Val::Px(11.0));
    assert_eq!(root_node.padding.top, Val::Px(5.0));
    assert_eq!(root_node.padding.bottom, Val::Px(5.0));
    assert_eq!(root_node.height, Val::Px(58.0));

    // The pill is deflated by the insets: 10 dp from each side, below the
    // 4 dp tap-target centring plus the 5 dp top inset.
    let pill_node = node_of(&app, pill_of(&app, inset_group));
    assert_eq!(pill_node.left, Val::Px(10.0));
    assert_eq!(pill_node.right, Val::Px(10.0));
    assert_eq!(pill_node.top, Val::Px(9.0));
    assert_eq!(pill_node.width, Val::Auto);
    assert_eq!(pill_node.height, Val::Px(40.0));

    // Expanded segments drop the 48 dp minimum width so Taffy clamps
    // them equally under a narrower parent (Flutter
    // `min(childWidth, maxWidth / childCount)`).
    for item in spec.items {
        let node = node_of(&app, item);
        assert_eq!(node.min_width, Val::Px(0.0));
        assert_eq!(node.flex_grow, 1.0);
        assert_eq!(node.flex_basis, Val::Px(0.0));
        assert_eq!(node.flex_shrink, 1.0);
    }

    // Zero insets: expanded (Percent(100)) with only the 1 dp outline
    // inset and the plain 48 dp tap box.
    let zero_node = node_of(&app, zero_group);
    assert_eq!(zero_node.width, Val::Percent(100.0));
    assert_eq!(zero_node.padding.left, Val::Px(1.0));
    assert_eq!(zero_node.padding.top, Val::Px(0.0));
    assert_eq!(zero_node.height, Val::Px(48.0));
}

#[test]
fn expanded_group_fills_fixed_parent_and_clamps_below_tap_target() {
    // Real Taffy layout: a 200 dp column parent gives three equal
    // segments; a 120 dp parent clamps each below the 48 dp tap target
    // ((120 - 2 outline) / 3 = 39.33) instead of overflowing.
    let layout_group = |parent_width: f32| {
        let mut app = test_app_with_ui();
        let parent = app
            .world_mut()
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                width: Val::Px(parent_width),
                height: Val::Px(80.0),
                ..Node::default()
            })
            .id();
        let theme = current_theme(&app);
        let group = {
            let mut commands = app.world_mut().commands();
            Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .expanded_insets(Md3ExpandedInsets::ZERO)
                .segment("Day")
                .segment("Week")
                .segment("Month")
                .spawn(&mut commands, parent, &theme)
        };
        app.update();
        app.update();
        let root_size = app
            .world()
            .get::<ComputedNode>(group)
            .expect("group computed")
            .size();
        let items = spec_of(&app, group).items;
        let widths: Vec<f32> = items
            .iter()
            .map(|item| {
                app.world()
                    .get::<ComputedNode>(*item)
                    .expect("item computed")
                    .size()
                    .x
            })
            .collect();
        (root_size.x, widths)
    };

    let (root_width, widths) = layout_group(200.0);
    assert!(
        (root_width - 200.0).abs() < 1.5,
        "root fills parent: {root_width}"
    );
    assert_eq!(widths.len(), 3);
    for width in &widths {
        assert!(
            (width - widths[0]).abs() < 0.6,
            "equal segments: {widths:?}"
        );
        assert!((width - 66.0).abs() < 1.5, "segment thirds: {widths:?}");
    }

    let (root_width, widths) = layout_group(120.0);
    assert!(
        (root_width - 120.0).abs() < 1.5,
        "root fills narrow parent: {root_width}"
    );
    for width in &widths {
        assert!(*width < 48.0, "clamped below the tap target: {widths:?}");
        // Taffy rounds the thirds (118/3) to whole pixels: 39/40/39.
        assert!(
            (width - widths[0]).abs() < 1.5,
            "equal clamped segments: {widths:?}"
        );
    }
    let total: f32 = widths.iter().sum();
    assert!(
        (total - 118.0).abs() < 1.5,
        "segments fill the inner width: {widths:?}"
    );
}

#[test]
fn legacy_expanded_flag_fills_parent_without_insets() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .expanded(true)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let root_node = node_of(&app, group);
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.align_self, AlignSelf::Stretch);
    assert_eq!(root_node.padding.left, Val::Px(1.0));
    assert_eq!(root_node.padding.top, Val::Px(0.0));
    for item in spec_of(&app, group).items {
        assert_eq!(node_of(&app, item).min_width, Val::Px(0.0));
    }
}

#[test]
fn vertical_expanded_insets_apply_to_main_and_cross_axes() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .direction(Md3SegmentedDirection::Vertical)
            .expanded_insets(Md3ExpandedInsets::new(10.0, 5.0))
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let root_node = node_of(&app, group);
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.height, Val::Percent(100.0));
    assert_eq!(root_node.padding.top, Val::Px(6.0));
    assert_eq!(root_node.padding.bottom, Val::Px(6.0));
    assert_eq!(root_node.padding.left, Val::Px(10.0));
    for item in spec_of(&app, group).items {
        let node = node_of(&app, item);
        assert_eq!(node.min_height, Val::Px(0.0), "vertical main-axis clamp");
        assert_eq!(node.min_width, Val::Px(48.0), "cross-axis tap target kept");
        assert_eq!(node.align_self, AlignSelf::Stretch);
    }
}

#[test]
fn group_style_overrides_reach_fill_content_and_border() {
    let selected_fill = Color::srgb(0.85, 0.1, 0.1);
    let selected_text = Color::srgb(0.1, 0.2, 0.9);
    let unselected_text = Color::srgb(0.1, 0.7, 0.2);
    let border = Color::srgb(0.9, 0.8, 0.1);

    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.reduced_motion = true;
    // The activation observer and `Changed` sync read the theme resource,
    // so the snap-to-target scenario needs it there, not only at spawn.
    app.world_mut().insert_resource(theme.clone());
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .style(Md3SegmentedStyle {
                selected_container_color: Some(selected_fill),
                selected_content_color: Some(selected_text),
                unselected_content_color: Some(unselected_text),
                border_color: Some(border),
                ..Md3SegmentedStyle::new()
            })
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .selected([0])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = spec_of(&app, group);
    let surface = |app: &App, item: Entity| surface_of(app, item);
    let label_color = |app: &App, item: Entity| {
        let label = app
            .world()
            .entity(item)
            .get::<Md3SegmentItem>()
            .expect("item")
            .label_entity
            .expect("label entity");
        app.world().get::<TextColor>(label).expect("label color").0
    };

    // Selected segment: explicit fill/content, no theme mirrors that
    // would rewrite the host colours on the next theme sync.
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(surface(&app, spec.items[0]))
            .expect("bg")
            .0,
        selected_fill
    );
    assert!(
        app.world()
            .get::<ThemeBackgroundColor>(surface(&app, spec.items[0]))
            .is_none()
    );
    assert_eq!(label_color(&app, spec.items[0]), selected_text);
    // Unselected segment: transparent fill, unselected content override.
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(surface(&app, spec.items[1]))
            .expect("bg")
            .0,
        Color::NONE
    );
    assert_eq!(label_color(&app, spec.items[1]), unselected_text);

    // Border override paints the pill outline and the dividers, again
    // without the `outline` theme mirror.
    let pill = pill_of(&app, group);
    assert_eq!(
        app.world()
            .get::<BorderColor>(pill)
            .expect("pill border")
            .top,
        border
    );
    assert!(app.world().get::<ThemeBorderColor>(pill).is_none());
    assert_eq!(
        app.world()
            .get::<BorderColor>(surface(&app, spec.items[1]))
            .expect("divider border")
            .left,
        border
    );
    assert!(
        app.world()
            .get::<ThemeBorderColor>(surface(&app, spec.items[1]))
            .is_none()
    );
    assert!(
        app.world()
            .get::<ThemeTextColor>(surface(&app, spec.items[0]))
            .is_none()
    );

    // Selection repaint follows the overrides (snapped: reduced motion).
    activate(&mut app, spec.items[1]);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(surface(&app, spec.items[1]))
            .expect("bg")
            .0,
        selected_fill
    );
    assert_eq!(label_color(&app, spec.items[1]), selected_text);
    // Palette blends may land on either transparent colour representation.
    let cleared = app
        .world()
        .get::<BackgroundColor>(surface(&app, spec.items[0]))
        .expect("bg")
        .0;
    assert!(
        cleared.alpha() < 1e-3,
        "deselected fill cleared: {cleared:?}"
    );
    assert_eq!(label_color(&app, spec.items[0]), unselected_text);
}

#[test]
fn segment_values_resolve_and_selection_events_carry_them() {
    // Single mode: values [10, 20, 30], activate the third segment.
    let mut app = test_app();
    let parent = root(&mut app);
    let group = spawn_valued(&mut app, parent, Md3SegmentedButtonState::Single);
    app.update();
    let spec = spec_of(&app, group);
    let item_values: Vec<u64> = spec
        .items
        .iter()
        .map(|item| {
            app.world()
                .entity(*item)
                .get::<Md3SegmentItem>()
                .expect("item")
                .value
        })
        .collect();
    assert_eq!(item_values, vec![10, 20, 30]);

    let events = observe_segment_selection(&mut app, group);
    let legacy = Arc::new(AtomicUsize::new(0));
    let legacy_sink = Arc::clone(&legacy);
    app.world_mut()
        .entity_mut(group)
        .observe(move |_: On<Md3SelectionChanged>| {
            legacy_sink.fetch_add(1, Ordering::SeqCst);
        });
    activate(&mut app, spec.items[2]);
    assert_eq!(
        events.lock().expect("log").clone(),
        vec![(vec![2usize], vec![30u64])]
    );
    assert_eq!(
        legacy.load(Ordering::SeqCst),
        1,
        "legacy single event unchanged"
    );

    // Multi mode: toggling adds index 2 while index 0 stays selected.
    let mut app = test_app();
    let parent = root(&mut app);
    let group = spawn_valued(&mut app, parent, Md3SegmentedButtonState::Multi);
    app.update();
    let spec = spec_of(&app, group);
    let events = observe_segment_selection(&mut app, group);
    let legacy = Arc::new(AtomicUsize::new(0));
    let legacy_sink = Arc::clone(&legacy);
    app.world_mut()
        .entity_mut(group)
        .observe(move |_: On<Md3MultiSelectionChanged>| {
            legacy_sink.fetch_add(1, Ordering::SeqCst);
        });
    activate(&mut app, spec.items[2]);
    activate(&mut app, spec.items[0]);
    assert_eq!(
        events.lock().expect("log").clone(),
        vec![
            (vec![0usize, 2], vec![10u64, 30]),
            (vec![2usize], vec![30u64]),
        ]
    );
    assert_eq!(
        legacy.load(Ordering::SeqCst),
        2,
        "legacy multi event unchanged"
    );

    // Unset values resolve to the segment index.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let spec = spec_of(&app, group);
    let values: Vec<u64> = spec
        .items
        .iter()
        .map(|item| {
            app.world()
                .entity(*item)
                .get::<Md3SegmentItem>()
                .expect("item")
                .value
        })
        .collect();
    assert_eq!(values, vec![0, 1]);
}

#[test]
#[should_panic(expected = "segment values must be unique")]
fn duplicate_segment_values_panic_at_spawn() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut commands = app.world_mut().commands();
    let _group = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("A")
        .segment_value(7)
        .segment("B")
        .segment_value(7)
        .spawn(&mut commands, parent, &theme);
}

#[test]
fn dynamic_set_add_segment_respawns_in_place_preserving_selection() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment_value(10)
            .segment("Week")
            .segment_value(20)
            .selected([1])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let old_items = spec_of(&app, group).items;
    assert_eq!(old_items.len(), 2);

    // Host mutation: add a segment seed. The sync respawns the subtree
    // under the same root entity, selection preserved.
    app.world_mut()
        .entity_mut(group)
        .get_mut::<SegmentedButton>()
        .expect("spec")
        .segments
        .push(Md3Segment {
            label: Some("Month".into()),
            value: Some(30),
            ..Md3Segment::default()
        });
    app.update();
    app.update();

    let spec = spec_of(&app, group);
    assert_eq!(spec.items.len(), 3);
    assert_eq!(spec.selected, vec![1], "selection preserved across respawn");
    assert!(
        app.world().get::<Md3SegmentItem>(old_items[0]).is_none(),
        "stale item despawned"
    );
    let added = spec.items[2];
    let added_item = app
        .world()
        .entity(added)
        .get::<Md3SegmentItem>()
        .expect("added item");
    assert_eq!(added_item.label.as_deref(), Some("Month"));
    assert_eq!(added_item.value, 30);
    assert!(app.world().get::<Md3Selected>(added).is_none());

    // A label mutation is structural too: the repainted label text and
    // the stored item label follow the mutated seed.
    app.world_mut()
        .entity_mut(group)
        .get_mut::<SegmentedButton>()
        .expect("spec")
        .segments[0]
        .label = Some("Day!".into());
    app.update();
    app.update();
    let spec = spec_of(&app, group);
    let first_label = app
        .world()
        .entity(spec.items[0])
        .get::<Md3SegmentItem>()
        .expect("first item")
        .label_entity
        .expect("label entity");
    assert_eq!(
        app.world().get::<Text>(first_label).expect("text").0,
        "Day!"
    );
}

#[test]
fn dynamic_set_removal_clamps_selection() {
    let mut app = test_app();
    let parent = root(&mut app);
    let group = spawn_valued(&mut app, parent, Md3SegmentedButtonState::Multi);
    app.update();
    app.world_mut()
        .entity_mut(group)
        .get_mut::<SegmentedButton>()
        .expect("spec")
        .selected = vec![0, 2];
    app.update();

    // Remove the selected tail segment: index 2 clamps away, index 0 stays.
    app.world_mut()
        .entity_mut(group)
        .get_mut::<SegmentedButton>()
        .expect("spec")
        .segments
        .remove(2);
    app.update();
    app.update();

    let spec = spec_of(&app, group);
    assert_eq!(spec.items.len(), 2);
    assert_eq!(spec.selected, vec![0]);
    assert!(app.world().get::<Md3Selected>(spec.items[0]).is_some());
}

#[test]
fn selection_only_mutation_keeps_item_entities() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .selected([0])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let old_items = spec_of(&app, group).items;

    app.world_mut()
        .entity_mut(group)
        .get_mut::<SegmentedButton>()
        .expect("spec")
        .selected = vec![1];
    app.update();

    let spec = spec_of(&app, group);
    assert_eq!(spec.items, old_items, "fast path must not respawn items");
    assert_eq!(spec.selected, vec![1]);
    assert!(app.world().get::<Md3Selected>(spec.items[1]).is_some());
    assert!(app.world().get::<Md3Selected>(spec.items[0]).is_none());
}

#[test]
fn expanded_insets_mutation_respawns_with_new_padding() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // Intrinsic painted width (64 dp floor x 2 segments; the interior
    // segment width carries the outline share), not Percent(100), before
    // the mutation.
    assert_eq!(node_of(&app, group).width, Val::Px(128.0));

    app.world_mut()
        .entity_mut(group)
        .get_mut::<SegmentedButton>()
        .expect("spec")
        .expanded_insets = Some(Md3ExpandedInsets::new(8.0, 4.0));
    app.update();
    app.update();

    let root_node = node_of(&app, group);
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.padding.left, Val::Px(9.0));
    assert_eq!(root_node.padding.top, Val::Px(4.0));
    assert_eq!(root_node.height, Val::Px(56.0));
}
