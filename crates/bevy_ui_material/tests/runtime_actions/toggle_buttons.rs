//! WP-7: Flutter `ToggleButtons` parity — geometry, paint defaults,
//! activation events, `Changed` repaint, and axis mirroring.
//!
//! Flutter references are to `packages/flutter/lib/src/material/
//! toggle_buttons.dart` (unless noted otherwise).

use super::common::{activate, assert_close, current_theme, root, test_app};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::{
    BackgroundColor, BorderColor, BorderRadius, Color, FlexDirection, Node, UiRect, Val,
};
use bevy::text::{FontSize, TextColor, TextFont};

use bevy_ui_material::components::actions::{
    Md3TapTargetSize, Md3ToggleButtonCell, Md3ToggleButtons, ToggleButtons,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yToggled};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::events::{Md3MultiSelectionChanged, Md3Toggled};
use bevy_ui_material::core::states::Md3Disabled;
use bevy_ui_material::effects::Md3StateLayerFade;
use bevy_ui_material::{LayoutDirection, Md3Theme, SemanticToken};

/// Observes `Md3MultiSelectionChanged` on the group root.
fn observe_multi(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Vec<usize>>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3MultiSelectionChanged>| {
            sink.lock()
                .expect("multi selection log")
                .push(event.indices.clone());
        });
    events
}

/// Observes `Md3Toggled` on one cell.
fn observe_cell_toggled(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<bool>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3Toggled>| {
            sink.lock().expect("toggle log").push(event.selected);
        });
    events
}

fn items_of(app: &App, root: Entity) -> Vec<Entity> {
    app.world()
        .entity(root)
        .get::<ToggleButtons>()
        .expect("toggle buttons")
        .items
        .clone()
}

fn cell_of(app: &App, entity: Entity) -> Md3ToggleButtonCell {
    app.world()
        .entity(entity)
        .get::<Md3ToggleButtonCell>()
        .expect("toggle cell")
        .clone()
}

fn surface_background(app: &App, cell: Entity) -> Color {
    let surface = cell_of(app, cell).surface;
    app.world()
        .entity(surface)
        .get::<BackgroundColor>()
        .expect("surface background")
        .0
}

fn label_color(app: &App, cell: Entity) -> Color {
    let label = cell_of(app, cell).label_entity.expect("label entity");
    app.world()
        .entity(label)
        .get::<TextColor>()
        .expect("label colour")
        .0
}

fn spawn_three(app: &mut App, parent: Entity, theme: &Md3Theme, selected: usize) -> Entity {
    let mut commands = app.world_mut().commands();
    Md3ToggleButtons::new()
        .item("Day")
        .item("Week")
        .item("Month")
        .selected(selected, true)
        .spawn(&mut commands, parent, theme)
}

/// Spawn geometry and paint defaults (Flutter: minimum 48×48 per cell
/// line 762, radius 0 line 501, padding 0 line 809, borders
/// `onSurface` 12 % in every state lines 596-619, selected fill
/// `primary` 12 % line 929, content primary / onSurface 87 % lines
/// 746-751, overlay alphas 4/12/16 lines 958-980, `checked` semantics
/// line 838).
#[test]
fn toggle_buttons_spawn_paints_flutter_defaults() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let border = scheme.color(SemanticToken::OnSurface).with_alpha(0.12);
    let primary = scheme.color(SemanticToken::Primary);

    let group = spawn_three(&mut app, parent, &theme, 1);
    app.update();

    let spec = app
        .world()
        .entity(group)
        .get::<ToggleButtons>()
        .expect("toggle buttons")
        .clone();
    assert_eq!(spec.selected, vec![1]);
    assert!(spec.allow_multiple_selection);
    assert_eq!(spec.items.len(), 3);

    // The group root carries the outer border: 1 dp on every side,
    // radius 0, `onSurface` at 12 %.
    let root_node = app.world().entity(group).get::<Node>().expect("root node");
    assert_eq!(root_node.border, UiRect::all(Val::Px(1.0)));
    assert_eq!(root_node.border_radius, BorderRadius::ZERO);
    assert_eq!(root_node.padding, UiRect::ZERO);
    assert_eq!(
        app.world()
            .entity(group)
            .get::<BorderColor>()
            .expect("root border colour"),
        &BorderColor::all(border)
    );

    let items = spec.items;
    for (index, item) in items.iter().enumerate() {
        let cell = cell_of(&app, *item);
        assert_eq!(cell.index, index);
        assert_eq!(cell.selected, index == 1);

        // Outer footprint: horizontal cells floor the cross axis
        // (height) at 48 dp and the main axis at the 48 dp cell
        // minimum (`toggle_buttons.dart:762,768`).
        let outer = app.world().entity(*item).get::<Node>().expect("cell node");
        assert_eq!(outer.min_width, Val::Px(48.0));
        assert_eq!(outer.min_height, Val::Px(48.0));

        // Painted surface: radius 0, horizontal content padding 8 dp
        // (audit A09-1), divider on the leading edge only.
        let surface_node = app
            .world()
            .entity(cell.surface)
            .get::<Node>()
            .expect("surface node");
        assert_eq!(surface_node.border_radius, BorderRadius::ZERO);
        assert_eq!(
            surface_node.padding,
            UiRect {
                left: Val::Px(8.0),
                right: Val::Px(8.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
            }
        );
        if index == 0 {
            assert_eq!(surface_node.border, UiRect::ZERO);
        } else {
            assert_eq!(surface_node.border.left, Val::Px(1.0));
            assert_eq!(surface_node.border.right, Val::Px(0.0));
        }
        assert_eq!(
            app.world()
                .entity(cell.surface)
                .get::<BorderColor>()
                .expect("surface border colour"),
            &BorderColor::all(border),
            "divider keeps the 12 % border in every state"
        );

        // Fill and content per selection state.
        if index == 1 {
            assert_eq!(
                surface_background(&app, *item),
                primary.with_alpha(0.12),
                "selected fill is primary at 12 % (toggle_buttons.dart:929)"
            );
            assert_eq!(label_color(&app, *item), primary);
        } else {
            assert_eq!(surface_background(&app, *item), Color::NONE);
            assert_eq!(
                label_color(&app, *item),
                scheme.color(SemanticToken::OnSurface).with_alpha(0.87),
                "unselected content is onSurface at 87 % (toggle_buttons.dart:751)"
            );
        }

        // `checked` semantics: toggled mirrors the selection,
        // `selected` never set.
        let a11y = app
            .world()
            .entity(*item)
            .get::<Md3A11yMeta>()
            .expect("cell a11y");
        assert_eq!(
            a11y.toggled,
            Some(if index == 1 {
                Md3A11yToggled::True
            } else {
                Md3A11yToggled::False
            })
        );
        assert!(!a11y.selected);
        assert!(!a11y.disabled);

        // ToggleButtons overlay alphas 4/12/16 %.
        let fade = app
            .world()
            .entity(*item)
            .get::<Md3StateLayerFade>()
            .expect("cell fade");
        assert_close(fade.hover_alpha, 0.04, 1.0e-6, "toggle hover alpha");
        assert_close(fade.focus_alpha, 0.12, 1.0e-6, "toggle focus alpha");
        assert_close(fade.pressed_alpha, 0.16, 1.0e-6, "toggle pressed alpha");
    }
}

/// Multi-select activation toggles cells independently and emits both
/// events with the complete set.
#[test]
fn toggle_buttons_multi_activation_host_events() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = spawn_three(&mut app, parent, &theme, 1);
    app.update();
    let items = items_of(&app, group);
    let multi = observe_multi(&mut app, group);
    let first_toggles = observe_cell_toggled(&mut app, items[0]);

    activate(&mut app, items[0]);
    assert_eq!(*first_toggles.lock().expect("toggle log"), vec![true]);
    assert_eq!(*multi.lock().expect("multi log"), vec![vec![0, 1]]);
    assert_eq!(
        app.world()
            .entity(group)
            .get::<ToggleButtons>()
            .expect("group")
            .selected,
        vec![0, 1]
    );

    // Re-tap toggles the same cell back off (Flutter example rule,
    // `toggle_buttons.dart:87-89`).
    activate(&mut app, items[0]);
    assert_eq!(
        *first_toggles.lock().expect("toggle log"),
        vec![true, false]
    );
    assert_eq!(*multi.lock().expect("multi log"), vec![vec![0, 1], vec![1]]);
    let a11y = app
        .world()
        .entity(items[0])
        .get::<Md3A11yMeta>()
        .expect("cell a11y");
    assert_eq!(a11y.toggled, Some(Md3A11yToggled::False));
}

/// Single-select activation picks only the tapped cell; a re-tap
/// clears the selection (the documented ECS convention: Flutter is
/// stateless and host-driven — its examples install exactly these
/// rules in `onPressed`, `toggle_buttons.dart:107-122`).
#[test]
fn toggle_buttons_single_activation_selects_only_tapped() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .allow_multiple_selection(false)
            .item("Day")
            .item("Week")
            .item("Month")
            .selected(0, true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = items_of(&app, group);
    let multi = observe_multi(&mut app, group);
    let third_toggles = observe_cell_toggled(&mut app, items[2]);

    activate(&mut app, items[2]);
    assert_eq!(*third_toggles.lock().expect("toggle log"), vec![true]);
    assert_eq!(*multi.lock().expect("multi log"), vec![vec![2]]);
    assert_eq!(
        app.world()
            .entity(group)
            .get::<ToggleButtons>()
            .expect("group")
            .selected,
        vec![2]
    );
    // The previously selected cell loses `checked`.
    let first_a11y = app
        .world()
        .entity(items[0])
        .get::<Md3A11yMeta>()
        .expect("first a11y");
    assert_eq!(first_a11y.toggled, Some(Md3A11yToggled::False));

    // Re-tap of the only selected cell clears it (ECS convention).
    activate(&mut app, items[2]);
    assert_eq!(
        *third_toggles.lock().expect("toggle log"),
        vec![true, false]
    );
    assert_eq!(
        *multi.lock().expect("multi log"),
        vec![vec![2], Vec::<usize>::new()]
    );
    assert_eq!(
        app.world()
            .entity(group)
            .get::<ToggleButtons>()
            .expect("group")
            .selected,
        [] as [usize; 0]
    );
}

/// Programmatic `Changed<ToggleButtons>` mutations repaint without
/// events (selection and the group disabled switch, which must land
/// on exactly the disabled paint a disabled spawn would produce).
#[test]
fn toggle_buttons_changed_sync_repaints_without_events() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let group = spawn_three(&mut app, parent, &theme, 1);
    app.update();
    let items = items_of(&app, group);
    let multi = observe_multi(&mut app, group);
    let cell_toggles = observe_cell_toggled(&mut app, items[2]);

    app.world_mut()
        .get_mut::<ToggleButtons>(group)
        .expect("group")
        .selected = vec![2];
    app.update();
    app.update();

    assert!(
        multi.lock().expect("multi log").is_empty(),
        "Changed sync is event-free"
    );
    assert!(cell_toggles.lock().expect("toggle log").is_empty());
    assert_eq!(
        surface_background(&app, items[2]),
        scheme.color(SemanticToken::Primary).with_alpha(0.12)
    );
    assert_eq!(
        surface_background(&app, items[1]),
        Color::NONE,
        "deselected cell loses its fill"
    );
    let a11y = app
        .world()
        .entity(items[1])
        .get::<Md3A11yMeta>()
        .expect("deselected a11y");
    assert_eq!(a11y.toggled, Some(Md3A11yToggled::False));

    // Group disable: fill drops (no `selected` state while
    // `onPressed == null`), content falls to 38 %, `checked` stands.
    app.world_mut()
        .get_mut::<ToggleButtons>(group)
        .expect("group")
        .disabled = true;
    app.update();
    app.update();
    assert_eq!(surface_background(&app, items[2]), Color::NONE);
    assert_eq!(
        label_color(&app, items[2]),
        scheme.color(SemanticToken::OnSurface).with_alpha(0.38),
        "disabled content is onSurface at 38 % (toggle_buttons.dart:756)"
    );
    let a11y = app
        .world()
        .entity(items[2])
        .get::<Md3A11yMeta>()
        .expect("disabled a11y");
    assert!(a11y.disabled);
    assert_eq!(a11y.toggled, Some(Md3A11yToggled::True));
    assert!(
        app.world().entity(items[2]).get::<TabIndex>().is_none(),
        "disabled cells lose their tab stop"
    );
    assert!(
        multi.lock().expect("multi log").is_empty(),
        "still no events from the sync"
    );

    // Re-enabling the group revives the cells (per-cell seed flags
    // were never group-disabled).
    app.world_mut()
        .get_mut::<ToggleButtons>(group)
        .expect("group")
        .disabled = false;
    app.update();
    app.update();
    assert_eq!(
        surface_background(&app, items[2]),
        scheme.color(SemanticToken::Primary).with_alpha(0.12)
    );
}

/// A group spawned disabled paints the disabled palette from the
/// start and ignores activation; a disabled selected cell keeps
/// `checked` with no fill (`toggle_buttons.dart:738-757,838`).
#[test]
fn toggle_buttons_disabled_spawn_paints_disabled_palette() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .disabled(true)
            .item("Day")
            .item("Week")
            .item_disabled(true)
            .selected(0, true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = items_of(&app, group);
    assert!(app.world().entity(group).get::<Md3Disabled>().is_some());

    // Group-disabled selected cell.
    assert_eq!(surface_background(&app, items[0]), Color::NONE);
    assert_eq!(
        label_color(&app, items[0]),
        scheme.color(SemanticToken::OnSurface).with_alpha(0.38)
    );
    let a11y = app
        .world()
        .entity(items[0])
        .get::<Md3A11yMeta>()
        .expect("disabled selected a11y");
    assert!(a11y.disabled);
    assert_eq!(a11y.toggled, Some(Md3A11yToggled::True));
    assert!(app.world().entity(items[0]).get::<TabIndex>().is_none());

    // Borders keep the 12 % colour even while disabled.
    let border = scheme.color(SemanticToken::OnSurface).with_alpha(0.12);
    assert_eq!(
        app.world()
            .entity(group)
            .get::<BorderColor>()
            .expect("root border"),
        &BorderColor::all(border)
    );

    // Activation is ignored for the group-disabled cell and for the
    // per-cell disabled seed alike.
    let multi = observe_multi(&mut app, group);
    activate(&mut app, items[0]);
    activate(&mut app, items[1]);
    assert_eq!(
        app.world()
            .entity(group)
            .get::<ToggleButtons>()
            .expect("group")
            .selected,
        vec![0]
    );
    assert!(multi.lock().expect("multi log").is_empty());
}

/// Vertical stacking, the reversed vertical axis, and RTL mirroring
/// (`toggle_buttons.dart:845-853`: `Column` with `verticalDirection`;
/// dividers follow the reading order).
#[test]
fn toggle_buttons_vertical_reversed_and_rtl_axes() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let vertical = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .vertical(true)
            .item("Day")
            .item("Week")
            .spawn(&mut commands, parent, &theme)
    };
    let reversed = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .vertical(true)
            .vertical_direction_reversed(true)
            .item("Day")
            .item("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        app.world()
            .entity(vertical)
            .get::<Node>()
            .expect("node")
            .flex_direction,
        FlexDirection::Column
    );
    assert_eq!(
        app.world()
            .entity(reversed)
            .get::<Node>()
            .expect("node")
            .flex_direction,
        FlexDirection::ColumnReverse
    );
    let down_items = items_of(&app, vertical);
    let down_surface = cell_of(&app, down_items[1]).surface;
    let down_border = app
        .world()
        .entity(down_surface)
        .get::<Node>()
        .expect("surface node")
        .border;
    assert_eq!(down_border.top, Val::Px(1.0));
    assert_eq!(down_border.bottom, Val::Px(0.0));

    // Reversed: the predecessor sits below, so the divider moves to
    // the bottom edge.
    let up_items = items_of(&app, reversed);
    let up_surface = cell_of(&app, up_items[1]).surface;
    let up_border = app
        .world()
        .entity(up_surface)
        .get::<Node>()
        .expect("surface node")
        .border;
    assert_eq!(up_border.bottom, Val::Px(1.0));
    assert_eq!(up_border.top, Val::Px(0.0));

    // Vertical cells floor the cross axis (width) at 48 dp.
    let outer = app
        .world()
        .entity(down_items[0])
        .get::<Node>()
        .expect("cell node");
    assert_eq!(outer.min_width, Val::Px(48.0));

    // RTL horizontal: row reverses, divider faces right.
    let mut rtl_theme = current_theme(&app);
    rtl_theme.direction = LayoutDirection::Rtl;
    let rtl_group = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Day")
            .item("Week")
            .spawn(&mut commands, parent, &rtl_theme)
    };
    app.update();
    assert_eq!(
        app.world()
            .entity(rtl_group)
            .get::<Node>()
            .expect("node")
            .flex_direction,
        FlexDirection::RowReverse
    );
    let rtl_items = items_of(&app, rtl_group);
    let rtl_second = cell_of(&app, rtl_items[1]).surface;
    let rtl_border = app
        .world()
        .entity(rtl_second)
        .get::<Node>()
        .expect("surface node")
        .border;
    assert_eq!(rtl_border.right, Val::Px(1.0));
    assert_eq!(rtl_border.left, Val::Px(0.0));
}

/// Constraints minimum and tap-target resolution: the painted
/// minimum follows `constraints_min`, the padded cross floor stays
/// 48 dp, and shrink-wrap drops it (`toggle_buttons.dart:760-775`).
#[test]
fn toggle_buttons_constraints_and_tap_target() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let custom = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Wide")
            .constraints_min(64.0, 56.0)
            .spawn(&mut commands, parent, &theme)
    };
    let padded_small = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Small")
            .constraints_min(32.0, 32.0)
            .spawn(&mut commands, parent, &theme)
    };
    let shrink_small = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Small")
            .constraints_min(32.0, 32.0)
            .tap_target_size(Md3TapTargetSize::ShrinkWrap)
            .spawn(&mut commands, parent, &theme)
    };
    // Theme fallback: a shrink-wrap theme resolves spec `None` to
    // shrink-wrap (Flutter `theme.materialTapTargetSize`).
    let mut shrink_theme = current_theme(&app);
    shrink_theme.material_tap_target_size = bevy_ui_material::Md3MaterialTapTargetSize::ShrinkWrap;
    let theme_shrunk = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Small")
            .constraints_min(32.0, 32.0)
            .spawn(&mut commands, parent, &shrink_theme)
    };
    app.update();

    let only_cell = |app: &App, group: Entity| items_of(app, group)[0];
    let outer_min = |app: &App, group: Entity| {
        let cell = only_cell(app, group);
        let node = app.world().entity(cell).get::<Node>().expect("cell node");
        (node.min_width, node.min_height)
    };
    assert_eq!(outer_min(&app, custom), (Val::Px(64.0), Val::Px(56.0)));
    // Padded: cross axis floors at 48 dp, main axis at the 32 dp minimum.
    assert_eq!(
        outer_min(&app, padded_small),
        (Val::Px(32.0), Val::Px(48.0))
    );
    assert_eq!(
        outer_min(&app, shrink_small),
        (Val::Px(32.0), Val::Px(32.0)),
        "shrink-wrap drops the cross floor"
    );
    assert_eq!(
        outer_min(&app, theme_shrunk),
        (Val::Px(32.0), Val::Px(32.0)),
        "spec None resolves from the theme tap-target policy"
    );

    // The painted surface floors at the constraints minimum.
    let custom_surface = cell_of(&app, only_cell(&app, custom)).surface;
    let surface_node = app
        .world()
        .entity(custom_surface)
        .get::<Node>()
        .expect("surface node");
    assert_eq!(surface_node.min_width, Val::Px(64.0));
    assert_eq!(surface_node.min_height, Val::Px(56.0));
}

/// Icon cells paint at 24 dp (`toggle_buttons.dart:793`) ahead of the
/// label, and the label uses the `bodyMedium` token (line 759).
#[test]
fn toggle_buttons_icon_cells_use_24dp_and_body_medium() {
    use bevy::prelude::Text;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item_icon(Md3IconId::Favorite, "Favourites")
            .item_icon_only(Md3IconId::Star)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = items_of(&app, group);

    let first = cell_of(&app, items[0]);
    let icon = first.icon_entity.expect("icon entity");
    let font = app
        .world()
        .entity(icon)
        .get::<TextFont>()
        .expect("icon font");
    assert!(
        matches!(font.font_size, FontSize::Px(size) if (size - 24.0).abs() < 1.0e-6),
        "toggle icons are 24 dp (toggle_buttons.dart:793), got {:?}",
        font.font_size
    );
    // Icon precedes the label in the painted row.
    let children = app
        .world()
        .get::<bevy::ecs::hierarchy::Children>(first.surface)
        .expect("surface children");
    let painted: Vec<Entity> = children.iter().copied().collect();
    let icon_pos = painted.iter().position(|entity| *entity == icon);
    let label_pos = painted
        .iter()
        .position(|entity| Some(*entity) == first.label_entity);
    assert!(
        icon_pos < label_pos,
        "leading icon precedes the label: {painted:?}"
    );

    let label = first.label_entity.expect("label entity");
    let label_font = app
        .world()
        .entity(label)
        .get::<TextFont>()
        .expect("label font");
    let body = bevy_ui_material::foundations::typography::TypeScaleToken::BodyMedium
        .style()
        .size_sp;
    assert_close(
        match label_font.font_size {
            FontSize::Px(size) => size,
            _ => 0.0,
        },
        theme.scaled_sp(body),
        1.0e-6,
        "toggle labels use bodyMedium (toggle_buttons.dart:759)",
    );
    assert_eq!(
        app.world()
            .entity(label)
            .get::<Text>()
            .expect("label text")
            .0,
        "Favourites"
    );

    // Icon-only cell: no label entity, a11y falls back to the icon name.
    let second = cell_of(&app, items[1]);
    assert!(second.label_entity.is_none());
    assert!(second.icon_entity.is_some());
    let a11y = app
        .world()
        .entity(items[1])
        .get::<Md3A11yMeta>()
        .expect("icon-only a11y");
    assert_eq!(a11y.label.as_deref(), Some(Md3IconId::Star.name()));
}
