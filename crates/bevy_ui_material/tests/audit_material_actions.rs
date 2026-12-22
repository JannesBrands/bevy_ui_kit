//! Audit Batch 18 (material actions, MD3-A01…A09) regression tests.
//!
//! Two groups live here:
//! * Behaviour pins that are green by design (disabled-FAB Flutter parity,
//!   A03-1/A04-2) — they prove the docs, not the widget, were wrong.
//! * Shared-code handoffs: tests that FAIL against the current
//!   `bevy_ui_material` implementation because the fix belongs in shared
//!   widget code outside the sample crates. Each such test names the
//!   finding it pins; see
//!   `bevy_ui_kit_internal_notes/widget_sample_audit/fix_reports/material_actions.md`.
//!
//! Layout-sensitive tests install the real Inter/Material fonts (like the
//! sample runtime) so Taffy measures text the way the samples render it.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::default_trait_access,
    clippy::expect_used,
    clippy::panic,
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
use common::{current_theme, painted_of, root, spawn_widget_frame, test_app, test_app_with_ui};

use bevy::app::App;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::{AlignItems, FlexDirection, FlexWrap, Node, Text, Val};
use bevy::ui::{BackgroundColor, ComputedNode};

use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::actions::{
    Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3ExtendedFab, Md3Fab, Md3FabMenu,
    Md3SegmentedButton, Md3SegmentedButtonState, Md3SplitButton, Md3ToggleButtonCell,
    Md3ToggleButtons, SegmentedButton, SplitButton, ToggleButtons,
};
use bevy_ui_material::components::communication::Md3TooltipState;
use bevy_ui_material::components::selection::Md3MenuItem;

/// Installs the bundled Inter (text) and Material Symbols (icons) fonts the
/// same way the sample runtime does, so headless Taffy layout measures
/// labels and icon glyphs at their rendered widths.
fn install_fonts(app: &mut App) {
    use bevy::asset::AssetId;
    use bevy::text::Font;
    let _ = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .insert(
            AssetId::default(),
            Font::from_bytes(include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec()),
        );
    let inter = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    let material = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/MaterialSymbolsRounded.ttf").to_vec(),
        ));
    app.world_mut()
        .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter));
    app.world_mut()
        .insert_resource(bevy_ui_material::Md3IconFontOverride::new(material));
}

fn size_of(app: &App, entity: Entity) -> bevy::math::Vec2 {
    app.world()
        .get::<ComputedNode>(entity)
        .expect("computed node")
        .size()
}

/// A 900 px page column with one wrapping row (mirrors the sample helpers).
fn page_with_row(app: &mut App) -> Entity {
    let page = app
        .world_mut()
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            width: Val::Px(900.0),
            height: Val::Px(700.0),
            ..Node::default()
        })
        .id();
    app.world_mut()
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(8.0),
                ..Node::default()
            },
            ChildOf(page),
        ))
        .id()
}

fn settle(app: &mut App) {
    app.world_mut().flush();
    for _ in 0..4 {
        app.update();
    }
}

/// Heights (px) of every visible `Text` entity whose content equals `label`.
fn label_heights(app: &mut App, label: &str) -> Vec<f32> {
    // Query creation needs `&mut World`; scope it so the read-only sizes
    // below can borrow the app again.
    let entities: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Text)>();
        query
            .iter(world)
            .filter(|(_, text)| text.0 == label)
            .map(|(entity, _)| entity)
            .collect()
    };
    entities
        .iter()
        .map(|entity| size_of(app, *entity).y)
        .collect()
}

fn painted_bg(app: &App, entity: Entity) -> Color {
    app.world()
        .get::<BackgroundColor>(painted_of(app, entity))
        .expect("painted background")
        .0
}

// ---------------------------------------------------------------------------
// A01-1 (Medium, SHARED HANDOFF): multi-word common-button labels wrap to
// two lines because the label node may shrink to min-content
// (`buttons/surface.rs` label `flex_shrink: 1`, `min_width: 0`) instead of
// growing the button to max-content. Expected: every label stays on one
// line (height of a single 14sp line ≈ 20px, never two lines ≈ 40px).
// ---------------------------------------------------------------------------
#[test]
fn a01_1_common_button_multiline_labels_stay_on_one_line() {
    let mut app = test_app_with_ui();
    install_fonts(&mut app);
    let row = page_with_row(&mut app);
    let theme = current_theme(&app);
    let baseline_h = Md3ButtonSize::Baseline.hit_target_dp();
    {
        let mut commands = app.world_mut().commands();
        for (label, selected) in [("Star on", true), ("Star off", false)] {
            let _ = Md3CommonButton::new(label)
                .variant(Md3ButtonVariant::Outlined)
                .icon(Md3IconId::Star)
                .toggle(selected)
                .minimum_height_dp(baseline_h)
                .spawn(&mut commands, row, &theme);
        }
        for (label, variant) in [
            ("Disabled filled", Md3ButtonVariant::Filled),
            ("Disabled outlined", Md3ButtonVariant::Outlined),
        ] {
            let _ = Md3CommonButton::new(label)
                .variant(variant)
                .disabled(true)
                .minimum_height_dp(baseline_h)
                .spawn(&mut commands, row, &theme);
        }
    }
    settle(&mut app);
    for label in [
        "Star on",
        "Star off",
        "Disabled filled",
        "Disabled outlined",
    ] {
        let heights = label_heights(&mut app, label);
        assert!(!heights.is_empty(), "label {label:?} spawned");
        for height in &heights {
            assert!(
                *height <= 26.0,
                "A01-1: {label:?} wraps to multiple lines (label height {height}px); \
                 expected a single line"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// A01-2 (Low, SHARED HANDOFF): a selected Baseline common button paints
// pixel-identically to an unselected one (no shape morph, no selected icon
// API, same palette colours). Expected: selected and unselected toggle
// buttons differ visibly in their painted container/content colour.
// ---------------------------------------------------------------------------
#[test]
fn a01_2_selected_common_button_paints_differently_than_unselected() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (on, off) = {
        let mut commands = app.world_mut().commands();
        let spawn = |commands: &mut bevy::ecs::system::Commands<'_, '_>, selected: bool| {
            Md3CommonButton::new("Star")
                .variant(Md3ButtonVariant::Outlined)
                .icon(Md3IconId::Star)
                .toggle(selected)
                .spawn(commands, parent, &theme)
        };
        (spawn(&mut commands, true), spawn(&mut commands, false))
    };
    app.world_mut().flush();
    app.update();
    assert_ne!(
        painted_bg(&app, on),
        painted_bg(&app, off),
        "A01-2: selected and unselected common buttons paint identically"
    );
}

// ---------------------------------------------------------------------------
// A03-1 / A04-2 (pinned green): Flutter paints a disabled FAB with its
// enabled colours (`fab.rs` `paint_enabled_colors_when_disabled`); the
// widget is correct and `docs/src/material/md3fab.md` was wrong to promise
// dimming (fixed there). These pins keep the parity contract explicit.
// ---------------------------------------------------------------------------
#[test]
fn a03_1_disabled_fab_paints_with_enabled_colours() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (enabled, disabled) = {
        let mut commands = app.world_mut().commands();
        let enabled =
            Md3Fab::new(Md3IconId::Delete)
                .label("Enabled")
                .spawn(&mut commands, parent, &theme);
        let disabled = Md3Fab::new(Md3IconId::Delete)
            .disabled(true)
            .label("Disabled")
            .spawn(&mut commands, parent, &theme);
        (enabled, disabled)
    };
    app.world_mut().flush();
    app.update();
    assert_eq!(
        painted_bg(&app, disabled),
        painted_bg(&app, enabled),
        "disabled FAB must keep enabled colours (Flutter parity)"
    );
}

#[test]
fn a04_2_disabled_extended_fab_paints_with_enabled_colours() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (enabled, disabled) = {
        let mut commands = app.world_mut().commands();
        let enabled =
            Md3ExtendedFab::new(Md3IconId::Edit, "Compose").spawn(&mut commands, parent, &theme);
        let disabled = Md3ExtendedFab::new(Md3IconId::Edit, "Compose")
            .disabled(true)
            .spawn(&mut commands, parent, &theme);
        (enabled, disabled)
    };
    app.world_mut().flush();
    app.update();
    assert_eq!(
        painted_bg(&app, disabled),
        painted_bg(&app, enabled),
        "disabled extended FAB must keep enabled colours (Flutter parity)"
    );
}

// ---------------------------------------------------------------------------
// A04-1 (Medium, SHARED HANDOFF): the expanded "Collapsible on" extended
// FAB wraps its two-word label (same shrinkable-label mechanism as A01-1).
// Expected: single-line label.
// ---------------------------------------------------------------------------
#[test]
fn a04_1_extended_fab_multiline_label_stays_on_one_line() {
    let mut app = test_app_with_ui();
    install_fonts(&mut app);
    let row = page_with_row(&mut app);
    let theme = current_theme(&app);
    {
        let mut commands = app.world_mut().commands();
        let _ = Md3ExtendedFab::text_only("Compose").spawn(&mut commands, row, &theme);
        let _ = Md3ExtendedFab::new(Md3IconId::Favorite, "Collapsible on")
            .collapsible(true)
            .expanded(true)
            .spawn(&mut commands, row, &theme);
    }
    settle(&mut app);
    for label in ["Compose", "Collapsible on"] {
        let heights = label_heights(&mut app, label);
        assert!(!heights.is_empty(), "label {label:?} spawned");
        for height in &heights {
            assert!(
                *height <= 26.0,
                "A04-1: {label:?} wraps to multiple lines (label height {height}px)"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// A05-2 (High, SHARED HANDOFF): `Md3FabMenu` action labels are documented
// as visible ("Accessible and visible label", `fab_menu.rs`) but spawn
// only sets the FAB accessible name — no `Text` node carries "Edit"/"Share".
// Expected: opening the menu shows each action's label as visible text in
// the menu subtree.
// ---------------------------------------------------------------------------
#[test]
fn a05_2_fab_menu_open_actions_carry_visible_text_labels() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3FabMenu::new()
            .trigger_icon(Md3IconId::Add)
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Share, "Share")
            .open(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();

    // Collect every visible Text string inside the menu subtree.
    fn collect_texts(app: &App, entity: Entity, out: &mut Vec<String>) {
        let world = app.world();
        if let Some(text) = world.get::<Text>(entity) {
            out.push(text.0.clone());
        }
        if let Some(children) = world.get::<bevy::ecs::hierarchy::Children>(entity) {
            for child in children.iter() {
                collect_texts(app, *child, out);
            }
        }
    }
    let mut texts = Vec::new();
    collect_texts(&app, menu, &mut texts);
    for expected in ["Edit", "Share"] {
        assert!(
            texts.iter().any(|text| text == expected),
            "A05-2: open FAB menu must show visible label {expected:?}; \
             subtree texts are {texts:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// A07-1 (High, SHARED HANDOFF): `.selected([..])` initial indices (the
// documented API) do not reserve the selected-icon slot in the spawn-time
// width measurement, while `.segment_selected(true)` on the segment does.
// Both spellings promise the same initial state, so the group widths must
// be equal; currently the `.selected` group is one icon slot (26dp) per
// selected segment narrower and the checkmark+label overflow the pill.
// ---------------------------------------------------------------------------
#[test]
fn a07_1_segmented_selected_indices_reserve_icon_slot() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let width_of = |app: &App, group: Entity| -> f32 {
        match app.world().get::<Node>(group).expect("group node").width {
            Val::Px(width) => width,
            other => panic!("expected fixed group width, got {other:?}"),
        }
    };
    let (single_selected, single_segment, multi_selected, multi_segment) = {
        let mut commands = app.world_mut().commands();
        let single_selected = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .selected([1])
            .spawn(&mut commands, parent, &theme);
        let single_segment = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .segment_selected(true)
            .segment("Month")
            .spawn(&mut commands, parent, &theme);
        let multi_selected = Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
            .segment("Bold")
            .segment("Italic")
            .segment("Underline")
            .selected([0, 2])
            .spawn(&mut commands, parent, &theme);
        let multi_segment = Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
            .segment("Bold")
            .segment_selected(true)
            .segment("Italic")
            .segment("Underline")
            .segment_selected(true)
            .spawn(&mut commands, parent, &theme);
        (
            single_selected,
            single_segment,
            multi_selected,
            multi_segment,
        )
    };
    app.world_mut().flush();
    app.update();

    // Sanity: both spellings resolve to the same selection.
    for (group, expected) in [
        (single_selected, vec![1usize]),
        (multi_selected, vec![0, 2]),
    ] {
        let spec = app
            .world()
            .get::<SegmentedButton>(group)
            .expect("segmented spec");
        assert_eq!(spec.selected, expected);
    }
    assert!(
        (width_of(&app, single_selected) - width_of(&app, single_segment)).abs() < 0.01,
        "A07-1: single-select '.selected([1])' width {} must equal '.segment_selected(true)' width {}",
        width_of(&app, single_selected),
        width_of(&app, single_segment)
    );
    assert!(
        (width_of(&app, multi_selected) - width_of(&app, multi_segment)).abs() < 0.01,
        "A07-1: multi-select '.selected([0, 2])' width {} must equal per-segment width {}",
        width_of(&app, multi_selected),
        width_of(&app, multi_segment)
    );
}

// ---------------------------------------------------------------------------
// A08-1 (Medium, SHARED HANDOFF): for the Elevated and Text split-button
// variants the menu trigger maps to the transparent `Standard` icon-button
// variant, so the 48dp trigger half paints no container and the arrow
// floats detached. Expected: the trigger half paints a visible container.
// ---------------------------------------------------------------------------
#[test]
fn a08_1_split_elevated_and_text_triggers_paint_a_container() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let triggers = {
        let mut commands = app.world_mut().commands();
        let mut triggers = Vec::new();
        for (label, variant) in [
            ("Elevated", Md3ButtonVariant::Elevated),
            ("Text", Md3ButtonVariant::Text),
        ] {
            let split = Md3SplitButton::new(label)
                .variant(variant)
                .item(Md3MenuItem::new("edit", "Edit"))
                .spawn(&mut commands, parent, &theme);
            triggers.push((label, split));
        }
        triggers
    };
    app.world_mut().flush();
    app.update();
    for (label, split) in triggers {
        let spec = app.world().get::<SplitButton>(split).expect("split spec");
        let bg = app
            .world()
            .get::<BackgroundColor>(painted_of(&app, spec.trigger));
        let alpha = bg.map_or(0.0, |bg| bg.0.alpha());
        assert!(
            alpha > 0.0,
            "A08-1: {label} split trigger paints no container (alpha {alpha})"
        );
    }
}

// ---------------------------------------------------------------------------
// A08-2 (Low, SHARED HANDOFF): the disabled split trigger still receives
// the "Open menu" tooltip from the spawn path, so hovering a disabled
// control promises an action the docs say is ignored. Expected: a
// disabled trigger carries no tooltip state.
// ---------------------------------------------------------------------------
#[test]
fn a08_2_disabled_split_trigger_has_no_tooltip() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Disabled")
            .variant(Md3ButtonVariant::Outlined)
            .disabled(true)
            .item(Md3MenuItem::new("disabled-edit", "Edit"))
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();
    let spec = app.world().get::<SplitButton>(split).expect("split spec");
    assert!(
        app.world().get::<Md3TooltipState>(spec.trigger).is_none(),
        "A08-2: disabled split trigger must not carry a hover tooltip"
    );
}

// ---------------------------------------------------------------------------
// A05-2 follow-up: the visible action labels must sit beside (not on top of)
// their action FABs. The absolute label holder previously used `right: 0`,
// which made the label pill cover the FAB's icon.
// ---------------------------------------------------------------------------
fn laid_out_rect(app: &App, entity: Entity) -> bevy::math::Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<bevy::ui::UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

fn descendant_with_text(app: &App, root: Entity, label: &str) -> Option<Entity> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .entity(entity)
            .get::<Text>()
            .is_some_and(|text| text.0 == label)
        {
            return Some(entity);
        }
        if let Some(children) = app
            .world()
            .entity(entity)
            .get::<bevy::ecs::hierarchy::Children>()
        {
            stack.extend(children.iter().copied());
        }
    }
    None
}

#[test]
fn a05_2_fab_menu_action_labels_sit_beside_their_fabs() {
    use bevy_ui_material::components::actions::{FabMenu, Md3FabSize};

    let mut app = test_app_with_ui();
    install_fonts(&mut app);
    let menu = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3FabMenu::new()
            .size(Md3FabSize::Small)
            .trigger_icon(Md3IconId::Add)
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Share, "Share")
            .open(true)
            .spawn(commands, parent, theme)
    });
    settle(&mut app);
    let spec = app.world().get::<FabMenu>(menu).expect("fab menu").clone();
    for (action, label) in spec.actions.iter().zip(["Edit", "Share"]) {
        let label_entity = descendant_with_text(&app, *action, label)
            .unwrap_or_else(|| panic!("visible label {label:?} missing"));
        let action_rect = laid_out_rect(&app, *action);
        let label_rect = laid_out_rect(&app, label_entity);
        assert!(
            label_rect.max.x <= action_rect.min.x - 7.5,
            "A05-2: label {label:?} rect {label_rect:?} must sit left of its action FAB \
             {action_rect:?} with an 8px gap, not cover it"
        );
    }
}

// ---------------------------------------------------------------------------
// A09-1 (High, SHARED HANDOFF): with default constraints every horizontal
// toggle cell is exactly content-tight (0dp padding around icon+label), so
// neighbouring labels touch/merge across cell dividers (screenshot:
// "LockedDisabled"). Expected: each cell leaves at least 8dp of padding
// on both sides of its icon+label content (icon 24dp + 8dp gap when an
// icon is present).
// ---------------------------------------------------------------------------
#[test]
fn a09_1_toggle_cells_pad_icon_and_label() {
    let mut app = test_app_with_ui();
    install_fonts(&mut app);
    let row = page_with_row(&mut app);
    let theme = current_theme(&app);
    let groups = {
        let mut commands = app.world_mut().commands();
        let multi = Md3ToggleButtons::new()
            .item_icon(Md3IconId::Star, "Star")
            .item_icon(Md3IconId::Favorite, "Favourite")
            .item_icon(Md3IconId::Share, "Share")
            .selected(0, true)
            .spawn(&mut commands, row, &theme);
        let disabled = Md3ToggleButtons::new()
            .item("Locked")
            .item_selected(true)
            .item("Disabled")
            .disabled(true)
            .spawn(&mut commands, row, &theme);
        [multi, disabled]
    };
    settle(&mut app);
    for group in groups {
        let spec = app
            .world()
            .get::<ToggleButtons>(group)
            .expect("toggle spec")
            .clone();
        for item in &spec.items {
            let cell = app
                .world()
                .get::<Md3ToggleButtonCell>(*item)
                .expect("toggle cell")
                .clone();
            let label_width = cell
                .label_entity
                .map_or(0.0, |entity| size_of(&app, entity).x);
            let icon_width = cell
                .icon_entity
                .map_or(0.0, |entity| size_of(&app, entity).x);
            let gap = if cell.icon.is_some() && cell.label.is_some() {
                8.0
            } else {
                0.0
            };
            let cell_width = size_of(&app, *item).x;
            let required = label_width + icon_width + gap + 16.0;
            assert!(
                cell_width + 0.5 >= required,
                "A09-1: cell {:?} is {cell_width}px wide but needs {required}px \
                 (label {label_width} + icon {icon_width} + gap {gap} + 8dp padding per side)",
                cell.label
            );
        }
    }
}
