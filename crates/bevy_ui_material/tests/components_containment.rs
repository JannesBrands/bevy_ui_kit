//! Headless integration tests for the seven Material Design 3 containment
//! components: card, divider, dialog, list/list item, bottom sheet, side
//! sheet, and carousel.
//!
//! Everything runs on `MinimalPlugins` without a renderer, window, or asset
//! server. The tests assert the design-token wiring, layout dimensions, modal
//! occlusion, selection state, RTL mirroring, and the swipe/snap state
//! machines directly on the ECS data.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::expect_used,
    clippy::float_cmp_const,
    clippy::items_after_statements,
    clippy::too_many_lines
)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{children_of, spawn_tree, test_app};

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::picking::Pickable;
use bevy::ui::{BackgroundColor, BorderColor, BorderRadius, Node, UiRect, Val, widget::Text};
use bevy::ui_widgets::Button;

use bevy_ui_material::components::containment::{
    BOTTOM_SHEET_TOP_RADIUS_DP, DIVIDER_INSET_DP, DIVIDER_THICKNESS_DP, Md3BottomSheet, Md3Card,
    Md3CardVariant, Md3Carousel, Md3CarouselLayout, Md3CarouselState, Md3Dialog, Md3DialogKind,
    Md3DialogState, Md3Divider, Md3DividerInset, Md3DividerOrientation, Md3List, Md3ListItem,
    Md3ListItemIndex, Md3ListItemKind, Md3ListItemLines, Md3ModalScrim, Md3SheetDetent,
    Md3SheetDragHandle, Md3SheetKind, Md3SheetMode, Md3SheetState, Md3SideSheet, Md3SwipeToDismiss,
    SEGMENTED_ITEM_RADIUS_DP, SIDE_SHEET_MODAL_RADIUS_DP, md_card, md_dialog, md_section_header,
};
use bevy_ui_material::core::events::{Activate, DismissReason, Md3Dismissed};
use bevy_ui_material::core::states::Md3Selected;
use bevy_ui_material::{
    Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeContext, ThemeElevation, ThemeShape,
};

/// Caller-defined action used to verify the generic builder wiring.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct SampleAction;

/// Returns the first entity that carries `C`.
fn find_component<C: Component>(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<C>>();
    let world = &*world;
    query
        .iter(world)
        .next()
        .expect("component entity should exist")
}

/// Collects the logical indices of all materialized list items.
fn item_indices(app: &mut App, list: Entity) -> Vec<usize> {
    let children = children_of(app, list);
    let world = app.world_mut();
    let mut query = world.query::<&Md3ListItemIndex>();
    let world = &*world;
    children
        .iter()
        .filter_map(|child| query.get(world, *child).ok().map(|index| index.0))
        .collect()
}

#[test]
fn helper_templates_spawn_card_and_dialog() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut card = Entity::PLACEHOLDER;
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        card = md_card(parent, &theme);
        dialog = md_dialog(parent, &theme);
    });

    assert_eq!(
        app.world().get::<ThemeContext>(card),
        Some(&ThemeContext::Card)
    );
    assert_eq!(
        app.world().get::<ThemeContext>(dialog),
        Some(&ThemeContext::Dialog)
    );
    assert!(app.world().get::<Md3DialogState>(dialog).is_some());
}

#[test]
fn card_and_list_item_accept_action_components() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut card = Entity::PLACEHOLDER;
    let mut item = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        card = Md3Card::new()
            .interactive(true)
            .action(SampleAction)
            .spawn(parent, &theme);
        item = Md3ListItem::new()
            .headline("Action item")
            .action(SampleAction)
            .spawn(parent, &theme);
    });

    assert_eq!(app.world().get::<SampleAction>(card), Some(&SampleAction));
    assert_eq!(app.world().get::<SampleAction>(item), Some(&SampleAction));
    assert!(app.world().get::<Button>(card).is_some());
    assert!(app.world().get::<Button>(item).is_some());
}

#[test]
fn card_variants_establish_the_card_context() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut cards = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for variant in Md3CardVariant::ALL {
            cards.push(
                Md3Card::<()>::new()
                    .variant(variant)
                    .title("Card title")
                    .supporting_text("Supporting text")
                    .spawn(parent, &theme),
            );
        }
    });

    assert_eq!(cards.len(), Md3CardVariant::ALL.len());
    for (card, variant) in cards.iter().copied().zip(Md3CardVariant::ALL) {
        assert_eq!(
            app.world().get::<ThemeContext>(card),
            Some(&ThemeContext::Card)
        );
        assert_eq!(
            app.world().get::<ThemeBackgroundColor>(card),
            Some(&ThemeBackgroundColor::new(variant.background_token()))
        );
        assert_eq!(
            app.world().get::<ThemeElevation>(card),
            Some(&ThemeElevation::new(variant.elevation()))
        );

        let node = app.world().get::<Node>(card).expect("card has a node");
        // The default card is content-sized (`Fit`, Flutter's child-sized
        // `Card`, `card.dart:253-270`); only an explicit `Percent(100)`
        // width stretches across the cross axis so flexbox subtracts the
        // 4 dp margin instead of overflowing the parent.
        assert_eq!(node.width, Val::Auto);
        assert_eq!(node.align_self, bevy::ui::AlignSelf::Auto);
        assert_eq!(node.overflow, bevy::ui::Overflow::visible());

        if variant.is_outlined() {
            assert!(app.world().get::<BorderColor>(card).is_some());
            // WP-27-1/F04: `borderOnForeground` defaults to `true`, so
            // the outline lives on the overlay child (spawned last),
            // not on the card node.
            assert_eq!(node.border, UiRect::ZERO);
            assert!(children_of(&app, card).iter().any(|entity| {
                app.world()
                    .entity(*entity)
                    .contains::<bevy_ui_material::Md3CardBorderOverlay>()
            }));
            assert_eq!(children_of(&app, card).len(), 3);
        } else {
            assert_eq!(node.border, UiRect::ZERO);
            assert!(
                app.world()
                    .get::<bevy_ui_material::ThemeBorderColor>(card)
                    .is_none()
            );
            assert_eq!(children_of(&app, card).len(), 2);
        }
    }
}

#[test]
fn divider_orientation_and_inset_variants_map_to_layout() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dividers = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for orientation in Md3DividerOrientation::ALL {
            for inset in Md3DividerInset::ALL {
                dividers.push(
                    Md3Divider::new()
                        .orientation(orientation)
                        .inset(inset)
                        .spawn(parent, &theme),
                );
            }
        }
    });

    assert_eq!(
        dividers.len(),
        Md3DividerOrientation::ALL.len() * Md3DividerInset::ALL.len()
    );

    for (entity, (orientation, inset)) in
        dividers
            .iter()
            .copied()
            .zip(
                Md3DividerOrientation::ALL
                    .into_iter()
                    .flat_map(|orientation| {
                        Md3DividerInset::ALL
                            .into_iter()
                            .map(move |inset| (orientation, inset))
                    }),
            )
    {
        let node = app.world().get::<Node>(entity).expect("divider node");
        // The long axis is `Auto` + stretch on the cross axis, so the inset
        // margins are subtracted from the offered space instead of
        // overflowing a tight 100 % box (`divider.dart:191-205`).
        let expected = match (orientation, inset) {
            (Md3DividerOrientation::Horizontal, Md3DividerInset::FullWidth) => {
                (Val::Auto, Val::Px(16.0), UiRect::ZERO)
            }
            (Md3DividerOrientation::Horizontal, Md3DividerInset::Inset) => (
                Val::Auto,
                Val::Px(16.0),
                UiRect::new(Val::Px(DIVIDER_INSET_DP), Val::ZERO, Val::ZERO, Val::ZERO),
            ),
            (Md3DividerOrientation::Horizontal, Md3DividerInset::Middle) => (
                Val::Auto,
                Val::Px(16.0),
                UiRect::new(
                    Val::Px(DIVIDER_INSET_DP),
                    Val::Px(DIVIDER_INSET_DP),
                    Val::ZERO,
                    Val::ZERO,
                ),
            ),
            (Md3DividerOrientation::Vertical, Md3DividerInset::FullWidth) => {
                (Val::Px(16.0), Val::Auto, UiRect::ZERO)
            }
            (Md3DividerOrientation::Vertical, Md3DividerInset::Inset) => (
                Val::Px(16.0),
                Val::Auto,
                UiRect::new(Val::ZERO, Val::ZERO, Val::Px(DIVIDER_INSET_DP), Val::ZERO),
            ),
            (Md3DividerOrientation::Vertical, Md3DividerInset::Middle) => (
                Val::Px(16.0),
                Val::Auto,
                UiRect::new(
                    Val::ZERO,
                    Val::ZERO,
                    Val::Px(DIVIDER_INSET_DP),
                    Val::Px(DIVIDER_INSET_DP),
                ),
            ),
            // Unreachable: the loop covers every orientation/inset pair.
            _ => (Val::Auto, Val::Px(16.0), UiRect::ZERO),
        };

        assert_eq!(node.width, expected.0);
        assert_eq!(node.height, expected.1);
        assert_eq!(node.align_self, bevy::ui::AlignSelf::Stretch);
        assert_eq!(node.margin, expected.2);

        let hairline = children_of(&app, entity)
            .into_iter()
            .next()
            .expect("divider hairline");
        let line = app.world().get::<Node>(hairline).expect("hairline node");
        if orientation == Md3DividerOrientation::Horizontal {
            assert_eq!(line.width, Val::Percent(100.0));
            assert_eq!(line.height, Val::Px(DIVIDER_THICKNESS_DP));
        } else {
            assert_eq!(line.width, Val::Px(DIVIDER_THICKNESS_DP));
            assert_eq!(line.height, Val::Percent(100.0));
        }
        assert_eq!(
            app.world().get::<BackgroundColor>(hairline),
            Some(&BackgroundColor(
                theme.color_scheme().color(SemanticToken::OutlineVariant)
            ))
        );
        assert_eq!(app.world().get::<Pickable>(entity), Some(&Pickable::IGNORE));
        assert_eq!(
            app.world().get::<Pickable>(hairline),
            Some(&Pickable::IGNORE)
        );
    }
}

#[test]
fn dialog_is_modal_and_scrim_dismisses() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new().title("Confirm").spawn(parent, &theme);
    });

    assert_eq!(
        app.world().get::<ThemeContext>(dialog),
        Some(&ThemeContext::Dialog)
    );
    let state = *app
        .world()
        .get::<Md3DialogState>(dialog)
        .expect("dialog state");
    assert!(state.open);
    assert!(state.dismissible());
    assert_eq!(state.kind, Md3DialogKind::Basic);

    let basic_node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(basic_node.height, Val::Auto);

    let scrim = find_component::<Md3ModalScrim>(&mut app);
    let pickable = app
        .world()
        .get::<Pickable>(scrim)
        .expect("scrim is pickable");
    assert!(pickable.should_block_lower);
    assert!(pickable.is_hoverable);

    let mut full_screen = Entity::PLACEHOLDER;
    let _second_root = spawn_tree(&mut app, |parent| {
        full_screen = Md3Dialog::new()
            .full_screen()
            .title("Full screen")
            .spawn(parent, &theme);
    });
    let full_node = app
        .world()
        .get::<Node>(full_screen)
        .expect("full-screen node");
    assert_eq!(full_node.width, Val::Percent(100.0));
    assert_eq!(full_node.height, Val::Percent(100.0));

    #[derive(Resource, Default)]
    struct DismissCount(u32);

    app.init_resource::<DismissCount>();
    app.world_mut().entity_mut(dialog).observe(
        |_: On<Md3Dismissed>, mut count: ResMut<DismissCount>| {
            count.0 += 1;
        },
    );

    app.world_mut().trigger(Activate { entity: scrim });
    app.update();

    let dismissed = *app
        .world()
        .get::<Md3DialogState>(dialog)
        .expect("dialog state");
    assert!(!dismissed.open);
    assert_eq!(app.world().resource::<DismissCount>().0, 1);
}

#[test]
fn list_items_enforce_height_tiers_and_slot_layout() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut items = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for lines in Md3ListItemLines::ALL {
            items.push(
                Md3ListItem::<()>::new()
                    .lines(lines)
                    .headline("Headline")
                    .supporting_text("Supporting")
                    .leading("L")
                    .trailing("T")
                    .spawn(parent, &theme),
            );
        }
    });

    for (item, lines) in items.iter().copied().zip(Md3ListItemLines::ALL) {
        let node = app.world().get::<Node>(item).expect("item node");
        // The tier is a minimum height, not a tight height: content taller
        // than the tier grows the tile (`list_tile.dart:1620`).
        assert_eq!(node.height, Val::Auto);
        assert_eq!(node.min_height, Val::Px(lines.height_dp()));
        assert_eq!(children_of(&app, item).len(), 3);
        assert_eq!(
            app.world().get::<Md3ListItemIndex>(item),
            None,
            "standalone items only carry an index when configured"
        );
    }

    let mut segmented = Entity::PLACEHOLDER;
    let _second_root = spawn_tree(&mut app, |parent| {
        segmented = Md3ListItem::<()>::new()
            .kind(Md3ListItemKind::Segmented)
            .headline("Segmented")
            .spawn(parent, &theme);
    });
    let node = app.world().get::<Node>(segmented).expect("segmented node");
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(SEGMENTED_ITEM_RADIUS_DP))
    );
}

#[test]
fn list_materializes_items_selection_and_section_header() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut list = Entity::PLACEHOLDER;
    let mut header = Entity::PLACEHOLDER;
    let root = spawn_tree(&mut app, |parent| {
        list = Md3List::new()
            .items(3)
            .selected_index(1)
            .spawn(parent, &theme);
        header = md_section_header(parent, &theme, "Section");
    });

    assert_eq!(children_of(&app, root).len(), 2);
    assert!(app.world().get::<Text>(header).is_some());

    let indices = item_indices(&mut app, list);
    assert_eq!(indices, vec![0, 1, 2]);

    let selected = children_of(&app, list)
        .into_iter()
        .find(|child| app.world().get::<Md3Selected>(*child).is_some())
        .expect("selected item exists");
    assert_eq!(
        app.world().get::<Md3ListItemIndex>(selected),
        Some(&Md3ListItemIndex(1))
    );
    assert_eq!(
        app.world().get::<ThemeBackgroundColor>(selected),
        Some(&ThemeBackgroundColor::new(SemanticToken::Surface))
    );
}

#[test]
fn bottom_sheet_detents_drag_and_swipe() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        // WP-6 (N-30): drag handle is opt-in now.
        sheet = Md3BottomSheet::new()
            .drag_handle(true)
            .spawn(parent, &theme);
    });

    let state = *app
        .world()
        .get::<Md3SheetState>(sheet)
        .expect("sheet state");
    assert_eq!(state.kind, Md3SheetKind::Bottom);
    assert_eq!(state.mode, Md3SheetMode::Standard);
    assert_eq!(state.detent, Md3SheetDetent::Collapsed);

    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(node.height, Val::Percent(50.0));
    assert_eq!(node.bottom, Val::ZERO);

    let shape = app.world().get::<ThemeShape>(sheet).expect("sheet shape");
    assert_eq!(shape.0.top_left, BOTTOM_SHEET_TOP_RADIUS_DP);
    assert_eq!(shape.0.top_right, BOTTOM_SHEET_TOP_RADIUS_DP);
    assert_eq!(shape.0.bottom_right, 0.0);
    assert_eq!(shape.0.bottom_left, 0.0);

    // WP-6: the pill lives inside the 48 dp wrapper button.
    let wrapper = children_of(&app, sheet)[0];
    assert!(
        children_of(&app, wrapper)
            .into_iter()
            .any(|child| app.world().get::<Md3SheetDragHandle>(child).is_some()),
        "bottom sheet has a drag handle"
    );

    let gesture = Md3SwipeToDismiss::new();
    let mut drag_state = *app
        .world()
        .get::<Md3SheetState>(sheet)
        .expect("sheet state");
    drag_state.apply_drag(20.0);
    assert_eq!(drag_state.settle(&gesture, 0.0), None);
    assert_eq!(drag_state.drag_offset, 0.0);

    drag_state.apply_drag(150.0);
    assert_eq!(drag_state.settle(&gesture, 0.0), Some(DismissReason::Swipe));
    assert_eq!(drag_state.detent, Md3SheetDetent::Hidden);

    let mut fast_state = *app
        .world()
        .get::<Md3SheetState>(sheet)
        .expect("sheet state");
    assert_eq!(
        fast_state.settle(&gesture, 2_000.0),
        Some(DismissReason::Swipe)
    );

    let mut modal = Entity::PLACEHOLDER;
    let _second_root = spawn_tree(&mut app, |parent| {
        modal = Md3BottomSheet::new().modal().spawn(parent, &theme);
    });
    assert_eq!(
        app.world()
            .get::<Md3SheetState>(modal)
            .map(|state| state.mode),
        Some(Md3SheetMode::Modal)
    );
    let scrim = find_component::<Md3ModalScrim>(&mut app);
    let pickable = app
        .world()
        .get::<Pickable>(scrim)
        .expect("sheet scrim is pickable");
    assert!(pickable.should_block_lower);
}

#[test]
fn side_sheet_rtl_mirrors_and_modal_radius_is_16dp() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut leading_rtl = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        leading_rtl = Md3SideSheet::new()
            .modal()
            .rtl(true)
            .title("Leading")
            .spawn(parent, &theme);
    });

    let node = app
        .world()
        .get::<Node>(leading_rtl)
        .expect("side sheet node");
    assert_eq!(node.left, Val::Auto);
    assert_eq!(node.right, Val::Px(0.0));

    let shape = app
        .world()
        .get::<ThemeShape>(leading_rtl)
        .expect("side sheet shape");
    assert_eq!(shape.0.top_left, SIDE_SHEET_MODAL_RADIUS_DP);
    assert_eq!(shape.0.top_right, 0.0);
    assert_eq!(shape.0.bottom_right, 0.0);
    assert_eq!(shape.0.bottom_left, SIDE_SHEET_MODAL_RADIUS_DP);

    let state = *app
        .world()
        .get::<Md3SheetState>(leading_rtl)
        .expect("side sheet state");
    assert_eq!(state.kind, Md3SheetKind::Side);
    assert_eq!(state.mode, Md3SheetMode::Modal);
    assert_eq!(state.detent, Md3SheetDetent::Expanded);

    let mut trailing_ltr = Entity::PLACEHOLDER;
    let _second_root = spawn_tree(&mut app, |parent| {
        trailing_ltr = Md3SideSheet::new()
            .trailing()
            .title("Trailing")
            .spawn(parent, &theme);
    });
    let node = app
        .world()
        .get::<Node>(trailing_ltr)
        .expect("trailing node");
    assert_eq!(node.left, Val::Auto);
    assert_eq!(node.right, Val::Px(0.0));
    assert_eq!(
        app.world()
            .get::<Md3SheetState>(trailing_ltr)
            .map(|state| state.mode),
        Some(Md3SheetMode::Standard)
    );
}

#[test]
fn carousel_layouts_track_active_index_snap_and_parallax() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    assert_eq!(Md3CarouselLayout::ALL.len(), 6);

    let mut carousels = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for layout in Md3CarouselLayout::ALL {
            carousels.push(
                Md3Carousel::new(layout)
                    .items(5)
                    .active_index(3)
                    .spawn(parent, &theme),
            );
        }
    });

    for (entity, layout) in carousels.iter().copied().zip(Md3CarouselLayout::ALL) {
        let state = *app
            .world()
            .get::<Md3CarouselState>(entity)
            .expect("carousel state");
        assert_eq!(state.layout, layout);
        assert_eq!(state.active_index, 3);
        // Flutter `itemSnapping` defaults to false (`carousel.dart:142`).
        assert!(!state.snap);
        assert_eq!(state.item_count, 5);
        assert_eq!(state.parallax, layout.parallax_amount());

        let items = children_of(&app, entity);
        assert_eq!(items.len(), 5);
        let item_node = app
            .world()
            .get::<Node>(items[0])
            .expect("carousel item node");
        assert_eq!(item_node.width, Val::Percent(layout.item_width_percent()));
        assert_eq!(item_node.aspect_ratio, layout.aspect_ratio());

        let shift = state.parallax_shift(1, 1_000.0);
        if layout.supports_parallax() {
            assert!(shift.abs() > f32::EPSILON);
        } else {
            assert_eq!(shift, 0.0);
        }

        if layout == Md3CarouselLayout::FullScreen {
            assert_eq!(layout.item_width_percent(), 100.0);
        }
        if layout == Md3CarouselLayout::CenterAlignedHero {
            assert!(layout.aligns_center());
        }
        if layout == Md3CarouselLayout::UncontainedMultiAspectRatio {
            assert_eq!(layout.aspect_ratio(), Some(16.0 / 9.0));
        }
    }

    let mut state = *app
        .world()
        .get::<Md3CarouselState>(carousels[0])
        .expect("carousel state");
    state.set_active(4, 1_000.0);
    assert_eq!(state.active_index, 4);
    assert!(state.scroll_offset > 0.0);

    state.scroll_offset = 1.0;
    // Exercise the snap path explicitly (Flutter default is off).
    state.snap = true;
    state.snap_to_nearest(1_000.0);
    assert_eq!(state.scroll_offset, 0.0);
}
