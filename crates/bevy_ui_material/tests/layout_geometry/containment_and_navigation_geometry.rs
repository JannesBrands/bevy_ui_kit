use super::common::{
    assert_close, children_of, current_theme, node, spawn_tree_with_theme, test_app,
    test_app_with_ui,
};

use super::TOLERANCE;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;

use bevy::math::Vec2;

use bevy::ui::{
    BorderColor, BorderRadius, BoxShadow, ComputedNode, Node, Overflow, UiGlobalTransform, UiRect,
    Val,
};

use bevy_ui_material::components::containment::{
    CARD_CORNER_RADIUS_DP, DIALOG_BASIC_MIN_WIDTH_DP, DIALOG_CORNER_RADIUS_DP,
    LIST_ITEM_END_PADDING_DP, LIST_ITEM_START_PADDING_DP, Md3BottomSheet, Md3Card, Md3CardVariant,
    Md3Dialog, Md3DialogAction, Md3List, Md3ListItem, Md3ListItemIndex, Md3ListItemKind,
    Md3ListItemLines, Md3SideSheet, ONE_LINE_HEIGHT_DP, SEGMENTED_ITEM_RADIUS_DP,
    SIDE_SHEET_MODAL_RADIUS_DP, THREE_LINE_HEIGHT_DP, TWO_LINE_HEIGHT_DP,
};

use bevy_ui_material::components::navigation::{Md3AppBar, Md3AppBarVariant};

use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3ScrollViewport, Md3VirtualListState};

use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};
use bevy_ui_material::{ElevationLevel, Md3IconId, ThemeContext, ThemeElevation};

/// Spawns `spawn` under a fixed-size root in the real-layout app and runs one
/// frame, returning `(root, widget)`. `UiPlugin` resolves `ComputedNode`
/// sizes and `UiGlobalTransform` positions from Taffy.
fn spawn_sized(
    app: &mut App,
    size: Vec2,
    spawn: impl FnOnce(&mut ChildSpawnerCommands<'_>, &Md3Theme) -> Entity,
) -> (Entity, Entity) {
    let theme = current_theme(app);
    let mut widget = Entity::PLACEHOLDER;
    let root = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(size.x),
                height: Val::Px(size.y),
                ..Node::default()
            })
            .id();
        commands.entity(root).with_children(|parent| {
            widget = spawn(parent, &theme);
        });
        root
    };
    app.update();
    (root, widget)
}

/// Computed layout size of `entity` in logical pixels.
fn size_of(app: &App, entity: Entity) -> Vec2 {
    app.world()
        .get::<ComputedNode>(entity)
        .expect("laid-out node has a ComputedNode")
        .size()
}

/// Global centre of `entity` (Bevy's `UiGlobalTransform` translation).
fn centre_of(app: &App, entity: Entity) -> Vec2 {
    app.world()
        .get::<UiGlobalTransform>(entity)
        .expect("laid-out node has a UiGlobalTransform")
        .translation
}

/// Horizontal edges `(left, right)` of `entity`.
fn x_edges(app: &App, entity: Entity) -> (f32, f32) {
    let centre = centre_of(app, entity).x;
    let half = size_of(app, entity).x * 0.5;
    (centre - half, centre + half)
}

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
            // Flexible variants spawn bottom-aligned (the expanded
            // title), which drops the centred vertical inset.
            Md3AppBarVariant::MediumFlexible | Md3AppBarVariant::LargeFlexible => 0.0,
            Md3AppBarVariant::SearchAppBar | _ => 12.0,
        };
        // WP-5: the root is a column; padding lives on the toolbar row.
        let row = children_of(&app, bar)[0];
        let row_node = app.world().entity(row).get::<Node>().expect("row node");
        assert_eq!(
            row_node.padding,
            UiRect::axes(Val::Px(0.0), Val::Px(vertical_padding)),
            "{variant:?} padding (Flutter's NavigationToolbar has no outer padding)"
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

/// Finds the first descendant (breadth-first, `root` included) matching
/// `predicate`.
fn find_in_subtree(
    app: &App,
    root: Entity,
    predicate: impl Fn(&App, Entity) -> bool,
) -> Option<Entity> {
    let mut queue = std::collections::VecDeque::from([root]);
    while let Some(entity) = queue.pop_front() {
        if predicate(app, entity) {
            return Some(entity);
        }
        queue.extend(children_of(app, entity));
    }
    None
}

/// Issue #18: the dialog surface stretches its sections to the surface
/// width, so the actions `OverflowBar` can end-align and the icon/title can
/// centre (Flutter's `Column(crossAxisAlignment: stretch)`,
/// `dialog.dart:960-983`).
#[test]
fn dialog_sections_stretch_and_align_inside_the_surface() {
    let mut app = test_app_with_ui();
    let (_, dialog) = spawn_sized(&mut app, Vec2::new(900.0, 800.0), |parent, theme| {
        Md3Dialog::new()
            .icon(Md3IconId::Info)
            .title("Heads up")
            .supporting_text("Body copy")
            .actions([Md3DialogAction::new("Cancel"), Md3DialogAction::new("OK")])
            .spawn(parent, theme)
    });
    // The `OverflowBar` runtime pass runs in `PostLayout`, so its alignment
    // lands on the next frame's layout.
    app.update();

    let dialog_width = size_of(&app, dialog).x;
    let dialog_centre = centre_of(&app, dialog).x;

    // Icon wrapper spans the surface and the glyph is centred in it.
    let icon_wrapper = children_of(&app, dialog)[0];
    assert_close(
        size_of(&app, icon_wrapper).x,
        dialog_width,
        TOLERANCE,
        "icon wrapper width",
    );
    let glyph = children_of(&app, icon_wrapper)[0];
    assert_close(
        centre_of(&app, glyph).x,
        dialog_centre,
        TOLERANCE,
        "icon centre",
    );

    // With an icon, the title text is centred too (`TextAlign.center`).
    let title_wrapper = children_of(&app, dialog)[1];
    let title = children_of(&app, title_wrapper)[0];
    assert_close(
        centre_of(&app, title).x,
        dialog_centre,
        TOLERANCE,
        "title centre",
    );

    // The actions row spans the surface, and its buttons are end-aligned.
    let actions = find_in_subtree(&app, dialog, |app, entity| {
        app.world()
            .get::<bevy_ui_foundation::OverflowBarNode>(entity)
            .is_some()
    })
    .expect("actions overflow bar");
    assert_close(
        size_of(&app, actions).x,
        dialog_width,
        TOLERANCE,
        "actions row width",
    );
    let buttons = children_of(&app, actions);
    assert_eq!(buttons.len(), 2);
    let (_, dialog_right) = x_edges(&app, dialog);
    let (_, last_right) = x_edges(&app, buttons[1]);
    assert_close(
        last_right,
        dialog_right - 24.0,
        TOLERANCE,
        "last action right edge",
    );
}

/// Issue #18 in RTL: the `OverflowBar` lays out `RowReverse`, so the end
/// alignment lands on the trailing (left) edge.
#[test]
fn dialog_actions_end_align_mirrors_in_rtl() {
    let mut app = test_app_with_ui();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let (_, dialog) = spawn_sized(&mut app, Vec2::new(900.0, 800.0), |parent, theme| {
        Md3Dialog::new()
            .title("Heads up")
            .actions([Md3DialogAction::new("Cancel"), Md3DialogAction::new("OK")])
            .spawn(parent, theme)
    });
    app.update();
    let actions = find_in_subtree(&app, dialog, |app, entity| {
        app.world()
            .get::<bevy_ui_foundation::OverflowBarNode>(entity)
            .is_some()
    })
    .expect("actions overflow bar");
    let buttons = children_of(&app, actions);
    let (dialog_left, _) = x_edges(&app, dialog);
    let min_left = buttons
        .iter()
        .map(|button| x_edges(&app, *button).0)
        .fold(f32::INFINITY, f32::min);
    assert_close(
        min_left,
        dialog_left + 24.0,
        TOLERANCE,
        "end-aligned action group in RTL",
    );
    // RTL lays the actions out right-to-left (`RowReverse`): the first
    // action sits at the right of the group.
    assert!(
        x_edges(&app, buttons[0]).0 > x_edges(&app, buttons[1]).0,
        "the first action is the rightmost one in RTL"
    );
}

/// Issue #18 with overflowing actions: the `OverflowBar` flips to a column
/// whose `End` alignment right-aligns every stacked button.
#[test]
fn dialog_stacked_actions_align_end() {
    let mut app = test_app_with_ui();
    let (_, dialog) = spawn_sized(&mut app, Vec2::new(900.0, 800.0), |parent, theme| {
        Md3Dialog::new()
            .max_width(280.0)
            .actions([
                Md3DialogAction::new("First"),
                Md3DialogAction::new("Second"),
                Md3DialogAction::new("Third"),
                Md3DialogAction::new("Fourth"),
                Md3DialogAction::new("Fifth"),
                Md3DialogAction::new("Sixth"),
            ])
            .spawn(parent, theme)
    });
    // The overflow bar measures children after the first layout pass and
    // lays the flipped column out on the following one.
    app.update();
    app.update();
    let actions = find_in_subtree(&app, dialog, |app, entity| {
        app.world()
            .get::<bevy_ui_foundation::OverflowBarNode>(entity)
            .is_some()
    })
    .expect("actions overflow bar");
    assert!(
        !app.world()
            .get::<bevy_ui_foundation::OverflowBarNode>(actions)
            .expect("bar")
            .horizontal,
        "long actions overflow into a column"
    );
    let buttons = children_of(&app, actions);
    assert_eq!(buttons.len(), 6);
    let (dialog_left, dialog_right) = x_edges(&app, dialog);
    assert!(
        dialog_right > dialog_left,
        "dialog has a real laid-out width"
    );
    let mut previous_y = f32::NEG_INFINITY;
    for button in &buttons {
        let (_, right) = x_edges(&app, *button);
        assert_close(right, dialog_right - 24.0, TOLERANCE, "action right edge");
        let y = centre_of(&app, *button).y;
        assert!(y > previous_y, "actions stack vertically in spawn order");
        previous_y = y;
    }
}

/// Issue #18 for custom content and full-screen dialogs: the host subtree
/// and every section still span the surface width.
#[test]
fn dialog_custom_content_and_full_screen_stretch() {
    let mut app = test_app_with_ui();
    let mut custom = Entity::PLACEHOLDER;
    let (_, dialog) = spawn_sized(&mut app, Vec2::new(900.0, 800.0), |parent, theme| {
        Md3Dialog::new()
            .title("Custom")
            .spawn_with_content(parent, theme, |content, _dialog| {
                custom = content.spawn(Node::default()).id();
            })
    });
    assert_close(
        size_of(&app, custom).x,
        size_of(&app, dialog).x,
        TOLERANCE,
        "custom content width",
    );

    let mut app = test_app_with_ui();
    let (_, full) = spawn_sized(&mut app, Vec2::new(900.0, 800.0), |parent, theme| {
        Md3Dialog::new()
            .full_screen()
            .title("Page")
            .spawn(parent, theme)
    });
    let title_wrapper = children_of(&app, full)[0];
    assert_close(
        size_of(&app, title_wrapper).x,
        size_of(&app, full).x,
        TOLERANCE,
        "full-screen title wrapper width",
    );
}

/// Issue #19: a capped bottom sheet centres horizontally instead of sticking
/// to the leading edge, in both the standard and the modal presentation.
#[test]
fn bottom_sheet_centres_under_wide_parents() {
    for modal in [false, true] {
        let mut app = test_app_with_ui();
        let (root, sheet) = spawn_sized(&mut app, Vec2::new(1206.0, 800.0), |parent, theme| {
            let builder = Md3BottomSheet::new().title("Sheet");
            let builder = if modal { builder.modal() } else { builder };
            builder.spawn(parent, theme)
        });
        assert_close(
            size_of(&app, sheet).x,
            640.0,
            TOLERANCE,
            "capped sheet width",
        );
        assert_close(
            centre_of(&app, sheet).x,
            centre_of(&app, root).x,
            TOLERANCE,
            "sheet centre",
        );
        // Docking is untouched: the sheet's bottom edge stays on the
        // parent's bottom edge.
        let sheet_bottom = size_of(&app, sheet)
            .y
            .mul_add(0.5, centre_of(&app, sheet).y);
        let root_bottom = size_of(&app, root).y.mul_add(0.5, centre_of(&app, root).y);
        assert_close(sheet_bottom, root_bottom, TOLERANCE, "sheet bottom edge");
    }
}

/// Issue #19 with a narrow parent, a custom cap and an explicitly unbounded
/// width: the sheet fills a narrow parent and centres only when capped.
#[test]
fn bottom_sheet_width_caps_stay_centred() {
    let mut app = test_app_with_ui();
    let (root, narrow) = spawn_sized(&mut app, Vec2::new(500.0, 800.0), |parent, theme| {
        Md3BottomSheet::new().spawn(parent, theme)
    });
    assert_close(
        size_of(&app, narrow).x,
        size_of(&app, root).x,
        TOLERANCE,
        "narrow sheet width",
    );
    assert_close(
        centre_of(&app, narrow).x,
        centre_of(&app, root).x,
        TOLERANCE,
        "narrow sheet centre",
    );

    let mut app = test_app_with_ui();
    let (root, capped) = spawn_sized(&mut app, Vec2::new(1206.0, 800.0), |parent, theme| {
        Md3BottomSheet::new()
            .max_width_dp(480.0)
            .spawn(parent, theme)
    });
    assert_close(size_of(&app, capped).x, 480.0, TOLERANCE, "custom cap");
    assert_close(
        centre_of(&app, capped).x,
        centre_of(&app, root).x,
        TOLERANCE,
        "custom-capped sheet centre",
    );

    let mut app = test_app_with_ui();
    let (root, unbounded) = spawn_sized(&mut app, Vec2::new(1206.0, 800.0), |parent, theme| {
        Md3BottomSheet::new().unbounded_width().spawn(parent, theme)
    });
    assert_close(
        size_of(&app, unbounded).x,
        size_of(&app, root).x,
        TOLERANCE,
        "unbounded sheet width",
    );
}

/// Issue #19 side effects: the drag handle follows the centred sheet, the
/// drag transform stays vertical-only, and side sheets keep their leading
/// dock.
#[test]
fn bottom_sheet_handle_transform_and_side_sheet_stay_correct() {
    let mut app = test_app_with_ui();
    let (_, sheet) = spawn_sized(&mut app, Vec2::new(1206.0, 800.0), |parent, theme| {
        Md3BottomSheet::new()
            .drag_handle(true)
            .title("Handle")
            .spawn(parent, theme)
    });
    let handle = children_of(&app, sheet)
        .into_iter()
        .find(|child| node(&app, *child).height == Val::Px(48.0))
        .expect("drag handle wrapper");
    assert_close(
        centre_of(&app, handle).x,
        centre_of(&app, sheet).x,
        TOLERANCE,
        "handle wrapper centre",
    );
    let pill = children_of(&app, handle)[0];
    assert_close(
        centre_of(&app, pill).x,
        centre_of(&app, sheet).x,
        TOLERANCE,
        "drag pill centre",
    );
    // The drag transform is a percentage vertical offset; centring must not
    // move it into the horizontal axis.
    let transform = app
        .world()
        .get::<bevy::ui::UiTransform>(sheet)
        .expect("sheet transform");
    assert_eq!(
        transform.translation.x,
        Val::Percent(0.0),
        "no horizontal drag translation"
    );

    let mut app = test_app_with_ui();
    let (_, side) = spawn_sized(&mut app, Vec2::new(1206.0, 800.0), |parent, theme| {
        Md3SideSheet::new().spawn(parent, theme)
    });
    let (side_left, _) = x_edges(&app, side);
    assert_close(side_left, 0.0, TOLERANCE, "side sheet stays docked leading");
    assert_eq!(node(&app, side).width, Val::Px(304.0), "side sheet width");
}
