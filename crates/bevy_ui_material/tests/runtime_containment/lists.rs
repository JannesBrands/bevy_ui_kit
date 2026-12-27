use super::common::{
    children_of, close_enough, find_text, observe_selection, spawn_ui, spawn_ui_frame, test_app,
    tick,
};

use super::{background_alpha, click_pointer, observe_activate, settle_frames, subtree};

use std::sync::atomic::Ordering;

use bevy::app::App;
use std::time::Duration;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;

use bevy::prelude::Node;

use bevy::text::TextColor;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{AlignSelf, BackgroundColor, InteractionDisabled, Val};

use bevy::ui_widgets::Button;

use bevy_ui_foundation::ScrollOverscrollGlowEdge;
use bevy_ui_material::components::containment::{
    Md3List, Md3ListItem, Md3ListItemIndex, Md3ListItemLines, Md3ListItemTextColorTransition,
    Md3ListState, Md3ListTitleAlignment,
};

use bevy_ui_material::core::states::Md3Selected;

use bevy_ui_material::{
    Md3InteractionState, Md3RippleState, Md3Theme, SemanticToken, ThemeBackgroundColor,
    ThemeTypography, TypeScaleToken,
};

/// Caller-defined action used to verify the generic list-item action bundle.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct SampleAction;

#[test]
fn virtualized_list_keeps_gap_in_its_scroll_extent() {
    // The windowed spacers must use the same item pitch as the flex layout
    // (`row_gap`), otherwise the logical extent and the visible items drift by
    // one gap per skipped item.
    let mut app = test_app();
    let gap_dp = 10.0;
    let total = 100;
    let item_height = bevy_ui_material::components::containment::ONE_LINE_HEIGHT_DP;
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3List::new()
            .virtualized(total, item_height, 0)
            .gap(gap_dp)
            .viewport_height(100.0)
            .scroll_offset(500.0)
            .spawn(parent, theme)
    });
    let expected_extent = total as f32 * item_height + (total - 1) as f32 * gap_dp;
    let viewport = *app
        .world()
        .get::<bevy_ui_material::Md3ScrollViewport>(list)
        .expect("list viewport");
    assert_eq!(viewport.content_size.y, expected_extent);

    // Spacer heights + item heights + the container gaps reproduce the full
    // logical extent for a mid-list window. (WP-24-9 overscroll glow
    // overlays are not rows and carry no extent.)
    let children: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|child| {
            app.world()
                .get::<ScrollOverscrollGlowEdge>(*child)
                .is_none()
        })
        .collect();
    assert!(children.len() > 2, "start spacer, items, end spacer");
    let laid_out: f32 = children
        .iter()
        .map(|entity| {
            // Items are height-Auto with the tier as `min_height`
            // (`list_tile.dart:1620`); spacers carry an explicit height.
            app.world()
                .get::<Node>(*entity)
                .map_or(0.0, |node| match node.height {
                    Val::Px(height) => height,
                    _ => match node.min_height {
                        Val::Px(height) => height,
                        _ => 0.0,
                    },
                })
        })
        .sum::<f32>()
        + (children.len() - 1) as f32 * gap_dp;
    assert!(
        close_enough(laid_out, expected_extent, 1e-3),
        "laid-out extent {laid_out} equals logical extent {expected_extent}"
    );
}

#[test]
fn list_generated_items_are_clickable_and_move_the_list_selection() {
    // `Md3ListItem::new()` defaults to `interactive: true`
    // (`lists.rs:236-251`), so `Md3List`'s generated items get `Button` +
    // ripple. The list owns an `Md3ListState`; an item activation now moves the
    // selection across siblings and emits `Md3SelectionChanged`.
    let mut app = test_app();
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3List::new()
            .items(3)
            .selected_index(1)
            .spawn(parent, theme)
    });
    let items: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|child| app.world().get::<Md3ListItemIndex>(*child).is_some())
        .collect();
    assert_eq!(items.len(), 3);
    assert_eq!(
        items
            .iter()
            .map(|item| app.world().get::<Md3ListItemIndex>(*item).expect("index").0)
            .collect::<Vec<_>>(),
        vec![0, 1, 2]
    );

    assert_eq!(
        app.world()
            .get::<Md3ListState>(list)
            .expect("list state")
            .selected_index,
        Some(1)
    );
    for item in &items {
        assert!(app.world().get::<Button>(*item).is_some());
        assert!(app.world().get::<Md3RippleState>(*item).is_some());
        assert!(
            app.world().get::<TabIndex>(*item).is_some(),
            "generated items are keyboard focusable"
        );
    }
    assert!(app.world().get::<Md3Selected>(items[1]).is_some());
    assert!(app.world().get::<Md3Selected>(items[0]).is_none());

    // The pointer click runs the stock button pipeline and emits `Activate`;
    // the list observer moves the selection.
    let activations = observe_activate(&mut app, items[0]);
    let selections = observe_selection(&mut app, list);
    click_pointer(&mut app, items[0]);
    assert_eq!(activations.load(Ordering::SeqCst), 1);
    assert_eq!(
        app.world()
            .get::<Md3ListState>(list)
            .expect("list state")
            .selected_index,
        Some(0)
    );
    assert!(app.world().get::<Md3Selected>(items[0]).is_some());
    assert!(app.world().get::<Md3Selected>(items[1]).is_none());
    assert_eq!(*selections.lock().expect("selection log"), vec![0]);
    assert!(
        app.world()
            .get::<Md3InteractionState>(items[0])
            .expect("item interaction state")
            .selected
    );
    assert!(
        !app.world()
            .get::<Md3InteractionState>(items[1])
            .expect("item interaction state")
            .selected
    );

    // The builder still seeds the initial selection; the runtime state now
    // continues from there.
    let respawned = spawn_ui_frame(&mut app, |parent, theme| {
        Md3List::new()
            .items(3)
            .selected_index(0)
            .spawn(parent, theme)
    });
    let respawned_items: Vec<Entity> = children_of(&app, respawned)
        .into_iter()
        .filter(|child| app.world().get::<Md3ListItemIndex>(*child).is_some())
        .collect();
    assert!(app.world().get::<Md3Selected>(respawned_items[0]).is_some());
    assert!(app.world().get::<Md3Selected>(respawned_items[1]).is_none());
}

#[test]
fn list_item_action_bundle_activates_but_does_not_toggle_selection() {
    // An action bundle makes the item interactive and stores the caller's
    // component (`lists.rs:376`, `lists.rs:438-449`). Activating it emits
    // `Activate` and nothing else: a standalone item has no list to own the
    // selection, which mirrors Flutter, where `ListTile.onTap` is a callback
    // and selection is host-owned.
    let mut app = test_app();
    let item = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::new()
            .headline("Task")
            .supporting_text("Action-Bundle")
            .action(SampleAction)
            .spawn(parent, theme)
    });
    let disabled = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::new()
            .headline("Disabled")
            .action(SampleAction)
            .disabled(true)
            .spawn(parent, theme)
    });

    assert_eq!(app.world().get::<SampleAction>(item), Some(&SampleAction));
    assert!(app.world().get::<Button>(item).is_some());
    assert!(app.world().get::<Md3RippleState>(item).is_some());
    assert!(
        app.world().get::<TabIndex>(item).is_some(),
        "actionable list items are keyboard focusable"
    );
    assert!(app.world().get::<Md3Selected>(item).is_none());

    let activations = observe_activate(&mut app, item);
    click_pointer(&mut app, item);
    assert_eq!(activations.load(Ordering::SeqCst), 1);
    assert!(
        app.world().get::<Md3Selected>(item).is_none(),
        "a standalone activation does not invent a selection"
    );

    assert_eq!(
        app.world().get::<SampleAction>(disabled),
        Some(&SampleAction)
    );
    assert!(app.world().get::<InteractionDisabled>(disabled).is_some());
    assert!(
        app.world().get::<TabIndex>(disabled).is_none(),
        "disabled list items stay out of the tab ring"
    );
    let disabled_activations = observe_activate(&mut app, disabled);
    click_pointer(&mut app, disabled);
    assert_eq!(disabled_activations.load(Ordering::SeqCst), 0);
}

#[test]
fn disabled_list_item_keeps_a_transparent_tile_background() {
    // Flutter's disabled `ListTile` keeps `tileColor = Colors.transparent` and
    // dims only the content to `onSurface` 38 % (S1,
    // `list_tile.dart:829-896`).
    let mut app = test_app();
    let item = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .headline("Disabled")
            .supporting_text("No background")
            .disabled(true)
            .spawn(parent, theme)
    });

    assert_eq!(background_alpha(&app, item), 0.0);
    assert!(app.world().get::<ThemeBackgroundColor>(item).is_none());
    assert!(app.world().get::<InteractionDisabled>(item).is_some());
}

#[test]
fn list_item_slots_follow_flutter_leading_trailing_style() {
    // Flutter's M3 defaults paint leading/trailing text with
    // `leadingAndTrailingTextStyle` = `labelSmall` (11 sp) in
    // `onSurfaceVariant` (`list_tile.dart:1840`), in both selection
    // states, so only the headline and supporting text turn `primary`
    // on selection.
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut item = Entity::PLACEHOLDER;
    let _root = spawn_ui(&mut app, |parent, theme| {
        item = Md3ListItem::<()>::new()
            .headline("Title")
            .leading("L")
            .trailing("T")
            .spawn(parent, theme);
        item
    });

    let slots: Vec<Entity> = subtree(&app, item)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<ThemeTypography>(*entity)
                .is_some_and(|typography| typography.0 == TypeScaleToken::LabelSmall)
        })
        .collect();
    assert_eq!(slots.len(), 2, "leading and trailing use the slot style");
    for slot in &slots {
        assert_eq!(
            app.world().get::<TextColor>(*slot).expect("slot colour").0,
            scheme.color(SemanticToken::OnSurfaceVariant)
        );
    }

    // A selected item keeps the same slot colour (and tile background):
    // selection repaints only the headline/supporting text.
    let mut selected_item = Entity::PLACEHOLDER;
    let _selected_root = spawn_ui(&mut app, |parent, theme| {
        selected_item = Md3ListItem::<()>::new()
            .selected(true)
            .headline("Title")
            .supporting_text("Subtitle")
            .leading("L")
            .trailing("T")
            .spawn(parent, theme);
        selected_item
    });
    let selected_slots: Vec<Entity> = subtree(&app, selected_item)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<ThemeTypography>(*entity)
                .is_some_and(|typography| typography.0 == TypeScaleToken::LabelSmall)
        })
        .collect();
    assert_eq!(selected_slots.len(), 2, "leading and trailing slots");
    for slot in &selected_slots {
        assert_eq!(
            app.world().get::<TextColor>(*slot).expect("slot colour").0,
            scheme.color(SemanticToken::OnSurfaceVariant),
            "slots stay onSurfaceVariant when selected"
        );
    }
    let supporting = subtree(&app, selected_item)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<bevy::ui::widget::Text>(*entity)
                .is_some_and(|text| text.0 == "Subtitle")
        })
        .expect("supporting text");
    assert_eq!(
        app.world()
            .get::<TextColor>(supporting)
            .expect("supporting colour")
            .0,
        scheme.color(SemanticToken::Primary),
        "only the supporting text turns primary when selected"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(selected_item),
        Some(&BackgroundColor(scheme.color(SemanticToken::Surface))),
        "the tile background does not change on selection"
    );

    let mut list = Entity::PLACEHOLDER;
    let _second = spawn_ui(&mut app, |parent, theme| {
        list = Md3List::new().items(2).spawn(parent, theme);
        list
    });
    let items: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|child| app.world().get::<Md3ListItemIndex>(*child).is_some())
        .collect();
    assert_eq!(items.len(), 2);
    click_pointer(&mut app, items[1]);
    // Selection colours tween over 200 ms (`AnimatedDefaultTextStyle`,
    // `list_tile.dart:916-954`): run the clock past the transition before
    // asserting the settled tint.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        25,
    )));
    settle_frames(&mut app, 12);
    for (index, entry) in items.iter().enumerate() {
        let expected = if index == 1 {
            scheme.color(SemanticToken::Primary)
        } else {
            scheme.color(SemanticToken::OnSurface)
        };
        // Generated list items have no slot texts, so assert the headline
        // instead, which follows the selected role.
        let headline = subtree(&app, *entry)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<ThemeTypography>(*entity)
                    .is_some_and(|typography| typography.0 == TypeScaleToken::BodyLarge)
            })
            .expect("headline text");
        assert_eq!(
            app.world()
                .get::<TextColor>(headline)
                .expect("headline colour")
                .0,
            expected,
            "selection tints the headline of item {index}"
        );
    }
}

#[test]
fn dense_list_items_use_flutter_compact_heights() {
    // Flutter's `ListTile` dense defaults are 48 / 64 / 76 dp for one, two,
    // and three lines (`list_tile.dart:746-749, 1493-1503`).
    assert_eq!(Md3ListItemLines::OneLine.dense_height_dp(), 48.0);
    assert_eq!(Md3ListItemLines::TwoLine.dense_height_dp(), 64.0);
    assert_eq!(Md3ListItemLines::ThreeLine.dense_height_dp(), 76.0);

    let mut app = test_app();
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3List::new().items(2).dense(true).spawn(parent, theme)
    });
    // Item rows only: overscroll glow overlays (WP-24-9) are not items.
    let rows: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|child| {
            app.world()
                .get::<ScrollOverscrollGlowEdge>(*child)
                .is_none()
        })
        .collect();
    for child in rows {
        let node = app.world().get::<Node>(child).expect("dense item");
        assert_eq!(node.height, Val::Auto, "the tier is a minimum height");
        assert_eq!(node.min_height, Val::Px(48.0));
    }

    let standalone = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .lines(Md3ListItemLines::ThreeLine)
            .dense(true)
            .headline("Three lines")
            .spawn(parent, theme)
    });
    let standalone_node = app.world().get::<Node>(standalone).expect("dense item");
    assert_eq!(standalone_node.height, Val::Auto);
    assert_eq!(standalone_node.min_height, Val::Px(76.0));
}

/// Mutating the scroll viewport offset at runtime re-windows the virtual
/// list: the previous item entities are recycled (despawned) and only the
/// new visible range (plus overscan) stays materialized.
#[test]
fn virtual_list_runtime_scroll_recycles_window() {
    let mut app = test_app();
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3List::new()
            .virtualized(
                10_000,
                bevy_ui_material::components::containment::ONE_LINE_HEIGHT_DP,
                4,
            )
            .viewport_height(560.0)
            .scroll_offset(0.0)
            .spawn(parent, theme)
    });
    let indices_of = |app: &App| -> Vec<usize> {
        children_of(app, list)
            .iter()
            .filter_map(|child| app.world().get::<Md3ListItemIndex>(*child).map(|i| i.0))
            .collect()
    };
    let first_window = indices_of(&app);
    assert_eq!(first_window.first().copied(), Some(0));
    assert!(first_window.len() < 64, "window stays bounded at rest");
    let first_entities = children_of(&app, list);

    // The backend scrolls by writing the viewport offset; the containment
    // virtual-list sync observes it and re-windows on the next frame.
    app.world_mut()
        .get_mut::<bevy_ui_material::core::layout::Md3ScrollViewport>(list)
        .expect("list viewport")
        .offset
        .y = 50_000.0;
    app.update();

    let state = app
        .world()
        .get::<bevy_ui_material::core::layout::Md3VirtualListState>(list)
        .expect("virtual list state");
    assert_eq!(state.visible_range, 888..906);
    let second_window = indices_of(&app);
    assert_eq!(second_window.len(), 18);
    assert_eq!(second_window.first().copied(), Some(888));
    assert_eq!(second_window.last().copied(), Some(905));

    // Recycling: the entities materialized for the first window are gone,
    // and the live child count stays O(visible window) — never O(total).
    for entity in &first_entities {
        assert!(
            app.world().get_entity(*entity).is_err(),
            "the first window's entities are recycled after scrolling"
        );
    }
    assert!(children_of(&app, list).len() < 64);
}

/// Re-selecting another item mid-transition retargets the headline colour
/// lerp from the currently rendered colour: the new transition starts at
/// the interrupted mid colour (no snap back to the original colour, no
/// jump to the target) and settles on the deselected role after 200 ms.
#[test]
fn list_text_color_retarget_starts_from_the_interrupted_colour() {
    let mut app = test_app();
    let scheme = Md3Theme::default().color_scheme();
    let primary = scheme.color(SemanticToken::Primary);
    let on_surface = scheme.color(SemanticToken::OnSurface);
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3List::new().items(2).spawn(parent, theme)
    });
    let items: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|child| app.world().get::<Md3ListItemIndex>(*child).is_some())
        .collect();
    assert_eq!(items.len(), 2);
    let headline_of = |app: &App, item: Entity| {
        subtree(app, item)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<ThemeTypography>(*entity)
                    .is_some_and(|typography| typography.0 == TypeScaleToken::BodyLarge)
            })
            .expect("headline text")
    };
    let text_color_of = |app: &App, item: Entity| {
        app.world()
            .get::<TextColor>(headline_of(app, item))
            .expect("headline colour")
            .0
    };
    let distance = |a: bevy::color::Color, b: bevy::color::Color| {
        let (a, b) = (a.to_srgba(), b.to_srgba());
        (a.red - b.red).abs() + (a.green - b.green).abs() + (a.blue - b.blue).abs()
    };

    // Select item 1 and catch its headline lerp at the 100 ms midpoint.
    click_pointer(&mut app, items[1]);
    tick(&mut app, Duration::from_millis(100));
    let headline = headline_of(&app, items[1]);
    let mid = text_color_of(&app, items[1]);
    assert_ne!(mid, primary, "mid-transition is not yet primary");
    assert_ne!(mid, on_surface, "mid-transition has left onSurface");
    let first = *app
        .world()
        .get::<Md3ListItemTextColorTransition>(headline)
        .expect("first colour transition");
    assert_eq!(first.to_color(), primary);

    // Re-select item 0: item 1's headline retargets from the interrupted
    // mid colour towards onSurface without snapping anywhere.
    click_pointer(&mut app, items[0]);
    let retargeted = *app
        .world()
        .get::<Md3ListItemTextColorTransition>(headline)
        .expect("retargeted colour transition");
    assert_eq!(
        retargeted.from_color(),
        mid,
        "the retarget starts from the interrupted rendered colour"
    );
    assert_eq!(retargeted.to_color(), on_surface);
    assert_eq!(
        text_color_of(&app, items[1]),
        mid,
        "the retarget does not snap the rendered colour"
    );

    // Half-way through the retarget the colour has travelled from the mid
    // colour towards onSurface; after the full 200 ms it settles exactly
    // and the transition component is removed.
    tick(&mut app, Duration::from_millis(100));
    let returning = text_color_of(&app, items[1]);
    assert_ne!(returning, mid);
    assert_ne!(returning, on_surface);
    assert!(
        distance(returning, on_surface) < distance(mid, on_surface),
        "the retargeted lerp approaches onSurface"
    );
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        text_color_of(&app, items[1]),
        on_surface,
        "the deselected headline settles on onSurface"
    );
    assert!(
        app.world()
            .get::<Md3ListItemTextColorTransition>(headline)
            .is_none(),
        "the settled transition is removed"
    );
}

/// Ports `ListTileTitleAlignment` (`list_tile.dart:96-164`): the M3
/// default (`threeLine`) centres the slots on a one-line tile, `top`
/// anchors them at the 8 dp minimum vertical padding, and `bottom`
/// anchors them 8 dp above the tile bottom.
#[test]
fn list_item_title_alignment_places_the_slots() {
    let mut app = test_app();
    let centered = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .headline("Title")
            .leading("L")
            .spawn(parent, theme)
    });
    let top = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .title_alignment(Md3ListTitleAlignment::Top)
            .headline("Title")
            .leading("L")
            .trailing("T")
            .spawn(parent, theme)
    });
    let bottom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .title_alignment(Md3ListTitleAlignment::Bottom)
            .headline("Title")
            .leading("L")
            .spawn(parent, theme)
    });

    let leading_slot_of = |app: &App, item: Entity| children_of(app, item)[0];
    let node_of =
        |app: &App, entity: Entity| app.world().get::<Node>(entity).expect("slot node").clone();

    let centered_slot = node_of(&app, leading_slot_of(&app, centered));
    assert_eq!(centered_slot.align_self, AlignSelf::Center);
    assert_eq!(centered_slot.margin.top, Val::ZERO);

    let top_slot = node_of(&app, leading_slot_of(&app, top));
    assert_eq!(top_slot.align_self, AlignSelf::FlexStart);
    assert_eq!(
        top_slot.margin.top,
        Val::Px(8.0),
        "minVerticalPadding offset"
    );

    let bottom_slot = node_of(&app, leading_slot_of(&app, bottom));
    assert_eq!(bottom_slot.align_self, AlignSelf::FlexEnd);
    assert_eq!(bottom_slot.margin.bottom, Val::Px(8.0));
}

#[test]
fn list_item_with_supporting_text_resolves_two_line_tier_and_passes_pointer_through_text() {
    // Flutter derives the tile tier from `subtitle != null`: two-line
    // tiles target 72 dp (dense 64 dp) with baselines at 32/52 dp
    // (`list_tile.dart:1499-1507,1635-1645`), even when the builder did
    // not pick a line count. The headline/supporting labels and their
    // column must also stay out of picking (`Pickable::IGNORE`), or a
    // pointer over the text takes hover from the tile row.
    let mut app = test_app();
    let item = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .headline("Ada Lovelace")
            .supporting_text("ada@example.com")
            .spawn(parent, theme)
    });

    let tile_node = app.world().get::<Node>(item).expect("tile node");
    assert_eq!(
        tile_node.min_height,
        Val::Px(72.0),
        "supporting text raises the one-line default to the two-line tier"
    );

    // Direct children: [content column] (no slots spawned here).
    let content = children_of(&app, item)
        .into_iter()
        .next()
        .expect("content column");
    assert_eq!(
        app.world().get::<Pickable>(content),
        Some(&Pickable::IGNORE),
        "content column must not block tile picking"
    );
    assert_eq!(
        app.world()
            .get::<Node>(content)
            .expect("content node")
            .margin
            .top,
        Val::Px(13.5),
        "non-compact two-line baseline offsets (targets 32/52 dp)"
    );

    for label in ["Ada Lovelace", "ada@example.com"] {
        let text = find_text(&app, item, label).expect("label text entity");
        assert_eq!(
            app.world().get::<Pickable>(text),
            Some(&Pickable::IGNORE),
            "{label} must not take hover from the tile row"
        );
    }

    let dense = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .headline("Dense item")
            .supporting_text("Compact height tier")
            .dense(true)
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<Node>(dense)
            .expect("dense tile node")
            .min_height,
        Val::Px(64.0),
        "dense supporting text resolves the dense two-line tier"
    );
}
