use super::common::{assert_close, children_of, node, spawn_tree_with_theme, test_app};

use super::TOLERANCE;
use bevy::app::App;
use bevy::ecs::entity::Entity;

use bevy::math::Vec2;

use bevy::ui::{BorderColor, BorderRadius, BoxShadow, Node, Overflow, UiRect, Val};

use bevy_ui_material::components::containment::{
    CARD_CORNER_RADIUS_DP, DIALOG_BASIC_MIN_WIDTH_DP, DIALOG_CORNER_RADIUS_DP,
    LIST_ITEM_END_PADDING_DP, LIST_ITEM_START_PADDING_DP, Md3Card, Md3CardVariant, Md3Dialog,
    Md3List, Md3ListItem, Md3ListItemIndex, Md3ListItemKind, Md3ListItemLines, Md3SideSheet,
    ONE_LINE_HEIGHT_DP, SEGMENTED_ITEM_RADIUS_DP, SIDE_SHEET_MODAL_RADIUS_DP, THREE_LINE_HEIGHT_DP,
    TWO_LINE_HEIGHT_DP,
};

use bevy_ui_material::components::navigation::{Md3AppBar, Md3AppBarVariant};

use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3ScrollViewport, Md3VirtualListState};

use bevy_ui_material::{ElevationLevel, ThemeContext, ThemeElevation};

/// Returns the number of materialized, index-bearing list items below `list`.
fn materialized_items(app: &App, list: Entity) -> usize {
    children_of(app, list)
        .into_iter()
        .filter(|child| app.world().get::<Md3ListItemIndex>(*child).is_some())
        .count()
}

#[test]
fn card_dialog_and_sheet_geometry_matches_the_specification() {
    let mut app = test_app();
    let mut elevated = Entity::PLACEHOLDER;
    let mut outlined = Entity::PLACEHOLDER;
    let mut basic_dialog = Entity::PLACEHOLDER;
    let mut full_dialog = Entity::PLACEHOLDER;
    let mut standard_sheet = Entity::PLACEHOLDER;
    let mut modal_sheet = Entity::PLACEHOLDER;

    spawn_tree_with_theme(&mut app, |parent, theme| {
        elevated = Md3Card::<()>::new().title("Elevated").spawn(parent, theme);
        outlined = Md3Card::<()>::new()
            .variant(Md3CardVariant::Outlined)
            .title("Outlined")
            .spawn(parent, theme);
        basic_dialog = Md3Dialog::new().title("Basic").spawn(parent, theme);
        full_dialog = Md3Dialog::new().full_screen().spawn(parent, theme);
        standard_sheet = Md3SideSheet::new().spawn(parent, theme);
        modal_sheet = Md3SideSheet::new().modal().spawn(parent, theme);
    });

    let elevated_node = node(&app, elevated);
    // The default card is content-sized (`Fit`, like Flutter's `Card`
    // sizing to its child, `card.dart:253-270`); only an explicit
    // `Percent(100)` width stretches across the cross axis so flexbox
    // subtracts the 4 dp margin.
    assert_eq!(elevated_node.width, Val::Auto);
    assert_eq!(elevated_node.align_self, bevy::ui::AlignSelf::Auto);
    assert_eq!(elevated_node.height, Val::Auto);
    assert_eq!(elevated_node.padding, UiRect::all(Val::Px(16.0)));
    assert_eq!(elevated_node.row_gap, Val::Px(12.0));
    assert_eq!(
        elevated_node.border_radius,
        BorderRadius::px(
            CARD_CORNER_RADIUS_DP,
            CARD_CORNER_RADIUS_DP,
            CARD_CORNER_RADIUS_DP,
            CARD_CORNER_RADIUS_DP
        )
    );
    // M3 `clipBehavior` defaults to `Clip.none` (`card.dart:304`).
    assert_eq!(elevated_node.overflow, Overflow::visible());
    assert_eq!(
        app.world().get::<ThemeContext>(elevated),
        Some(&ThemeContext::Card)
    );
    assert_eq!(
        app.world().get::<ThemeElevation>(elevated),
        Some(&ThemeElevation::new(Md3CardVariant::Elevated.elevation()))
    );

    let outlined_node = node(&app, outlined);
    // WP-27-1/F04: the default `borderOnForeground: true` paints the
    // outline from the overlay child, so the card node carries none.
    assert_eq!(outlined_node.border, UiRect::ZERO);
    assert_eq!(
        app.world().get::<ThemeElevation>(outlined),
        Some(&ThemeElevation::new(ElevationLevel::Level0))
    );
    assert!(app.world().get::<BorderColor>(outlined).is_some());

    let dialog_node = node(&app, basic_dialog);
    // Loose width: `Auto` with only the 280 dp floor — Flutter sets no
    // maximum (`dialog.dart:275`); 560 dp is opt-in via `.max_width(...)`
    // on both the `Node` and the `Md3LayoutSpec`.
    assert_eq!(dialog_node.width, Val::Auto);
    assert_eq!(dialog_node.height, Val::Auto);
    assert_eq!(dialog_node.min_width, Val::Px(DIALOG_BASIC_MIN_WIDTH_DP));
    assert_eq!(dialog_node.max_width, Val::Auto);
    assert_eq!(
        app.world()
            .get::<Md3LayoutSpec>(basic_dialog)
            .expect("dialog spec")
            .max_width,
        None
    );
    // WP-3/M03: surface padding/gap are zero; sections carry their own
    // Flutter paddings (title wrapper asserted in the parity tests).
    assert_eq!(dialog_node.padding, UiRect::ZERO);
    assert_eq!(dialog_node.row_gap, Val::Px(0.0));
    assert_eq!(
        dialog_node.border_radius,
        BorderRadius::px(
            DIALOG_CORNER_RADIUS_DP,
            DIALOG_CORNER_RADIUS_DP,
            DIALOG_CORNER_RADIUS_DP,
            DIALOG_CORNER_RADIUS_DP
        )
    );
    assert_eq!(
        app.world().get::<ThemeContext>(basic_dialog),
        Some(&ThemeContext::Dialog)
    );
    // M3 dialogs bind the 6 dp elevation level (F08).
    assert_eq!(
        app.world().get::<ThemeElevation>(basic_dialog),
        Some(&ThemeElevation::new(ElevationLevel::Level3))
    );

    let full_node = node(&app, full_dialog);
    assert_eq!(full_node.width, Val::Percent(100.0));
    assert_eq!(full_node.height, Val::Percent(100.0));
    assert_eq!(full_node.max_width, Val::Auto);
    assert_eq!(
        full_node.border_radius,
        BorderRadius::px(0.0, 0.0, 0.0, 0.0)
    );

    let standard_node = node(&app, standard_sheet);
    assert_eq!(standard_node.width, Val::Px(304.0));
    assert_eq!(standard_node.height, Val::Percent(100.0));
    assert_eq!(standard_node.padding, UiRect::all(Val::Px(16.0)));
    assert_eq!(standard_node.overflow, Overflow::clip());
    assert_eq!(
        standard_node.border_radius,
        BorderRadius::px(
            0.0,
            SIDE_SHEET_MODAL_RADIUS_DP,
            SIDE_SHEET_MODAL_RADIUS_DP,
            0.0
        )
    );
    assert_eq!(
        app.world().get::<ThemeContext>(standard_sheet),
        Some(&ThemeContext::Sheet)
    );
    // Side sheets are tonal-only in M3.
    assert!(app.world().get::<ThemeElevation>(standard_sheet).is_none());
    assert!(app.world().get::<BoxShadow>(standard_sheet).is_none());

    let modal_node = node(&app, modal_sheet);
    assert_eq!(
        modal_node.border_radius,
        BorderRadius::px(
            0.0,
            SIDE_SHEET_MODAL_RADIUS_DP,
            SIDE_SHEET_MODAL_RADIUS_DP,
            0.0
        )
    );
    assert!(app.world().get::<ThemeElevation>(modal_sheet).is_none());
    assert!(app.world().get::<BoxShadow>(modal_sheet).is_none());
}

#[test]
fn app_bar_and_list_item_heights_match_the_material_grid() {
    let mut app = test_app();
    let mut bars = Vec::new();
    let mut items = Vec::new();
    let mut segmented = Entity::PLACEHOLDER;

    spawn_tree_with_theme(&mut app, |parent, theme| {
        for variant in Md3AppBarVariant::ALL {
            bars.push(
                Md3AppBar::new("Planning")
                    .variant(variant)
                    .spawn(parent, theme),
            );
        }
        for lines in Md3ListItemLines::ALL {
            items.push(
                Md3ListItem::<()>::new()
                    .lines(lines)
                    .headline("Item")
                    .spawn(parent, theme),
            );
        }
        segmented = Md3ListItem::<()>::new()
            .kind(Md3ListItemKind::Segmented)
            .headline("Segmented")
            .spawn(parent, theme);
    });

    for (bar, variant) in bars.into_iter().zip(Md3AppBarVariant::ALL) {
        let node = node(&app, bar);
        assert_eq!(node.width, Val::Percent(100.0));
        let expected_height = if variant == Md3AppBarVariant::SearchAppBar {
            variant.stacked_height_dp()
        } else {
            variant.height_dp()
        };
        assert_eq!(node.min_height, Val::Px(expected_height));
        // The gallery builds the small and centre-aligned bars with
        // `toolbarHeight: 80` (Flutter gallery `_topAppBar`/`_centerAlignedAppBar`): a 48 dp action
        // row plus 16 dp vertical padding. The flexible and search bars keep
        // the 12 dp inset.
        let vertical_padding = match variant {
            Md3AppBarVariant::Small | Md3AppBarVariant::CenterAligned => 16.0,
            Md3AppBarVariant::MediumFlexible
            | Md3AppBarVariant::LargeFlexible
            | Md3AppBarVariant::SearchAppBar
            | _ => 12.0,
        };
        // WP-5: the root is a column; padding lives on the toolbar row.
        let row = children_of(&app, bar)[0];
        let row_node = app.world().entity(row).get::<Node>().expect("row node");
        assert_eq!(
            row_node.padding,
            UiRect::axes(Val::Px(16.0), Val::Px(vertical_padding)),
            "{variant:?} padding"
        );
        let radius = variant.bottom_radius_dp();
        assert_eq!(
            node.border_radius,
            BorderRadius::px(0.0, 0.0, radius, radius),
            "{variant:?} bottom radius"
        );
        assert_eq!(
            app.world().get::<ThemeElevation>(bar),
            Some(&ThemeElevation::new(ElevationLevel::Level0))
        );
    }

    for (item, lines) in items.into_iter().zip(Md3ListItemLines::ALL) {
        let node = node(&app, item);
        assert_eq!(node.width, Val::Percent(100.0));
        // The tier is a minimum height (`list_tile.dart:1620`); the tile
        // height itself stays intrinsic so content can grow it.
        assert_eq!(node.height, Val::Auto);
        assert_eq!(node.min_height, Val::Px(lines.height_dp()));
        assert_eq!(
            node.padding,
            UiRect::new(
                Val::Px(LIST_ITEM_START_PADDING_DP),
                Val::Px(LIST_ITEM_END_PADDING_DP),
                Val::ZERO,
                Val::ZERO,
            ),
            "{lines:?} padding"
        );
        assert_eq!(node.border_radius, BorderRadius::ZERO);
        assert_eq!(
            lines.height_dp(),
            match lines {
                Md3ListItemLines::OneLine => ONE_LINE_HEIGHT_DP,
                Md3ListItemLines::TwoLine => TWO_LINE_HEIGHT_DP,
                Md3ListItemLines::ThreeLine => THREE_LINE_HEIGHT_DP,
                _ => panic!("unexpected line count"),
            }
        );
    }

    let segmented_node = node(&app, segmented);
    assert_eq!(
        segmented_node.border_radius,
        BorderRadius::all(Val::Px(SEGMENTED_ITEM_RADIUS_DP))
    );
}

#[test]
fn scroll_and_virtual_list_layout_invariants_hold() {
    let mut state = Md3VirtualListState::new(1_000, 50.0, 2);
    state.recompute_visible(500.0, 200.0);
    assert_eq!(state.visible_range, 8..16);
    assert_close(
        state.content_height_dp(),
        50_000.0,
        TOLERANCE,
        "layout value",
    );

    let mut huge = Md3VirtualListState::new(10_000, 56.0, 3);
    huge.recompute_visible(0.0, 600.0);
    assert_eq!(huge.visible_range, 0..14);
    assert!(
        huge.visible_range.end - huge.visible_range.start < huge.total_items,
        "the materialized window stays far below the logical item count"
    );

    let mut invalid = Md3VirtualListState::new(1_000, 0.0, 2);
    invalid.recompute_visible(100.0, 400.0);
    assert_eq!(invalid.visible_range, 0..0);

    let mut viewport = Md3ScrollViewport::new(Vec2::new(800.0, 2_400.0), Vec2::new(400.0, 600.0));
    assert_eq!(viewport.max_offset(), Vec2::new(400.0, 1_800.0));
    viewport.offset = Vec2::new(9_999.0, 9_999.0);
    viewport.clamp_offset();
    assert_eq!(viewport.offset, Vec2::new(400.0, 1_800.0));

    viewport.offset = Vec2::new(-32.0, -32.0);
    viewport.clamp_offset();
    assert_eq!(viewport.offset, Vec2::ZERO);

    let mut short = Md3ScrollViewport::new(Vec2::new(320.0, 200.0), Vec2::new(400.0, 600.0));
    short.offset = Vec2::new(50.0, 50.0);
    short.clamp_offset();
    assert_eq!(short.max_offset(), Vec2::ZERO);
    assert_eq!(short.offset, Vec2::ZERO);

    let mut app = test_app();
    let mut list = Entity::PLACEHOLDER;
    spawn_tree_with_theme(&mut app, |parent, theme| {
        list = Md3List::new()
            .virtualized(1_000, ONE_LINE_HEIGHT_DP, 2)
            .viewport_height(300.0)
            .scroll_offset(1_000.0)
            .spawn(parent, theme);
    });

    let virtual_state = app
        .world()
        .get::<Md3VirtualListState>(list)
        .expect("virtual list state");
    assert_eq!(virtual_state.visible_range, 15..25);
    assert_eq!(materialized_items(&app, list), 10);
    assert!(materialized_items(&app, list) < 1_000);

    let list_viewport = app
        .world()
        .get::<Md3ScrollViewport>(list)
        .expect("list scroll viewport");
    assert_close(
        list_viewport.content_size.y,
        56_000.0,
        TOLERANCE,
        "layout value",
    );
    // In headless MinimalPlugins without a camera/window, ComputedNode::size()
    // resolves to 0.0 and syncs back into viewport_size; content_size and
    // clamped_offset still stay bounded.
    assert_eq!(list_viewport.clamped_offset(), Vec2::new(0.0, 1_000.0));
}
