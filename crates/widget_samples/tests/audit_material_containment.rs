//! Audit regression tests for Material containment samples (batches 20/21).
//!
//! Sample-level tests spawn the real sample routes headlessly and assert the
//! structural expectations from the audit reports. Shared-widget tests assert
//! the widget-side expectations; those that require a fix in `bevy_ui_material`
//! stay red on purpose and are listed as handoffs in the fix report.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![cfg(feature = "runtime-material")]
#![allow(
    clippy::doc_markdown,
    clippy::expect_used,
    clippy::map_unwrap_or,
    clippy::panic,
    clippy::too_many_lines,
    clippy::unwrap_used
)]

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{AlignItems, FlexDirection, UiRect, Val};

use bevy_ui_material::components::actions::Md3ButtonMarker;
use bevy_ui_material::components::containment::{
    DATA_TABLE_SORT_ARROW_GAP_DP, Md3BottomSheet, Md3ContainmentPlugin, Md3DataTable,
    Md3DataTableCell, Md3Dialog, Md3DialogAction, Md3ExpansionPanel, Md3ExpansionPanelList,
    Md3ExpansionTileState, Md3List, Md3ListItem, Md3ListItemIndex, Md3ListItemKind,
    Md3ListItemLines, Md3ListItemStyle, Md3SheetDetent, Md3SheetDragHandle, Md3SideSheet,
    Md3SimpleDialog, Md3SimpleDialogOption, Md3Step, Md3StepContent, Md3StepControlButton,
    Md3StepState, Md3Stepper, Md3StepperAxis,
};
use bevy_ui_material::core::a11y::Md3FocusRing;
use bevy_ui_material::{Md3Plugin, Md3Theme, ModalDialog};

use widget_samples::runtime::{SampleContext, SampleEnv};

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.add_plugins(Md3Plugin);
    if !app.is_plugin_added::<Md3ContainmentPlugin>() {
        app.add_plugins(Md3ContainmentPlugin);
    }
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

/// Like [`test_app`], but with real `UiPlugin` layout so geometry
/// assertions (label insets inside carousel items) measure laid-out
/// rects instead of zero-sized nodes.
fn layout_test_app() -> App {
    use bevy::asset::AssetApp as _;
    use bevy::time::{Time, Virtual};

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::camera::visibility::VisibilityPlugin,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy_ui_foundation::UiFoundationPlugin,
        Md3Plugin,
    ));
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.init_asset::<Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

fn spawn_sample(app: &mut App, route: &str) {
    let theme = app.world().resource::<Md3Theme>().clone();
    let env = SampleEnv::default();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(960.0),
                height: Val::Px(1200.0),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .id();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent,
            env: &env,
            md3_theme: &theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "sample route {route} should spawn"
        );
    }
    app.world_mut().flush();
    app.update();
}

fn spawn_widget<F>(app: &mut App, spawn: F) -> Entity
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, &Md3Theme) -> Entity,
{
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut entity = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|children| {
            entity = spawn(children, &theme);
        });
    }
    app.world_mut().flush();
    app.update();
    entity
}

fn all_texts(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query::<&Text>();
    let world = &*world;
    query.iter(world).map(|t| t.0.clone()).collect()
}

fn text_entity(app: &mut App, exact: &str) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    let world = &*world;
    query
        .iter(world)
        .find(|(_, t)| t.0 == exact)
        .map(|(e, _)| e)
}

fn subtree_texts(app: &App, root: Entity) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(text) = app.world().get::<Text>(entity) {
            out.push(text.0.clone());
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter());
        }
    }
    out
}

fn ancestors(app: &App, mut entity: Entity, depth: usize) -> Vec<Entity> {
    let mut out = Vec::new();
    for _ in 0..depth {
        match app.world().get::<ChildOf>(entity) {
            Some(parent) => {
                out.push(parent.0);
                entity = parent.0;
            }
            None => break,
        }
    }
    out
}

/// The action-button root (`Md3ButtonMarker`) wrapping the given exact label.
fn button_root_for_label(app: &mut App, label: &str) -> Entity {
    let text = text_entity(app, label).unwrap_or_else(|| panic!("label {label:?} not spawned"));
    ancestors(app, text, 8)
        .into_iter()
        .find(|e| app.world().get::<Md3ButtonMarker>(*e).is_some())
        .unwrap_or_else(|| panic!("no button root above label {label:?}"))
}

fn assert_button_does_not_shrink(route: &str, label: &str) {
    let mut app = test_app();
    spawn_sample(&mut app, route);
    let root = button_root_for_label(&mut app, label);
    let node = app.world().get::<Node>(root).expect("button root node");
    assert_eq!(
        node.flex_shrink, 0.0,
        "{route}: action button {label:?} must not shrink/wrap its label in a wrap row \
         (root flex_shrink must be 0), got {}",
        node.flex_shrink
    );
}

// ---------------------------------------------------------------------------
// Sample-level findings (fixable inside the sample code)
// ---------------------------------------------------------------------------

#[test]
fn audit_sample_divider_action_buttons_do_not_shrink() {
    // X02-1: "Full width" button wrapped to two lines at ~86 px.
    assert_button_does_not_shrink("material-md3divider", "Full width");
}

#[test]
fn audit_sample_dialog_action_buttons_do_not_shrink() {
    // X03-2 / X04-2: open-dialog buttons wrapped to 3-4 lines.
    assert_button_does_not_shrink("material-md3dialog", "Open basic dialog");
    assert_button_does_not_shrink("material-md3simpledialog", "Open simple dialog");
}

#[test]
fn audit_sample_carousel_action_buttons_do_not_shrink() {
    // X07-1: "Jump to last" button wrapped to two lines.
    assert_button_does_not_shrink("material-md3carousel", "Jump to last");
}

#[test]
fn audit_sample_datatable_caption_names_selected_cupcake() {
    // X12-1: caption claimed "Yoghurt row starts selected" while the
    // Cupcake row is pre-selected (docs say Cupcake too).
    let mut app = test_app();
    spawn_sample(&mut app, "material-md3datatable");
    let texts = all_texts(&mut app);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Cupcake row starts selected")),
        "caption should name the pre-selected Cupcake row, texts: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("Yoghurt row starts selected")),
        "caption must not claim the Yoghurt row starts selected"
    );
}

fn expanded_tile_with_title(app: &mut App, title: &str) -> bool {
    let expanded: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3ExpansionTileState)>();
        let world = &*world;
        query
            .iter(world)
            .filter(|(_, state)| state.is_expanded())
            .map(|(e, _)| e)
            .collect()
    };
    expanded
        .iter()
        .any(|entity| subtree_texts(app, *entity).iter().any(|t| t == title))
}

#[test]
fn audit_sample_radio_panel_account_starts_open() {
    // X11-1 (sample side): caption/docs promise "Account starts open".
    let mut app = test_app();
    spawn_sample(&mut app, "material-md3expansionpanellist");
    assert!(
        expanded_tile_with_title(&mut app, "Account"),
        "radio sample: the Account panel should start expanded"
    );
}

#[test]
fn audit_sample_carousel_items_are_labelled() {
    // X07-2: carousel items were indistinguishable empty placeholders;
    // the sample should use the item-builder path with index labels.
    let mut app = test_app();
    spawn_sample(&mut app, "material-md3carousel");
    let texts = all_texts(&mut app);
    for label in ["Item 0", "Item 1"] {
        assert!(
            texts.iter().any(|t| t == label),
            "carousel sample should label its items ({label} missing)"
        );
    }
}

#[test]
fn audit_sample_carousel_item_labels_sit_inside_their_items() {
    // X07 follow-up: bare item-builder text lands at the surface's
    // top-left corner, where the 28 dp item radius clips its first
    // glyphs ("Item 0" renders as "em 0"). The labels must sit inside
    // the item slot with a clear inset from every edge.
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use bevy_ui_material::components::containment::Md3CarouselItemIndex;

    fn laid_out_rect(app: &App, entity: Entity) -> Rect {
        let entity_ref = app.world().entity(entity);
        let computed = entity_ref.get::<ComputedNode>().expect("computed node");
        let inverse = computed.inverse_scale_factor;
        let centre = entity_ref
            .get::<UiGlobalTransform>()
            .expect("global transform")
            .translation
            * inverse;
        Rect::from_center_size(centre, computed.size() * inverse)
    }

    let mut app = layout_test_app();
    spawn_sample(&mut app, "material-md3carousel");
    for _ in 0..3 {
        app.update();
    }
    let labels: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Text)>();
        query
            .iter(world)
            .filter_map(|(entity, text)| (text.0 == "Item 0").then_some(entity))
            .collect()
    };
    assert!(
        labels.len() >= 4,
        "expected an Item 0 label per layout, got {}",
        labels.len()
    );
    for label in labels {
        let slot = ancestors(&app, label, 8)
            .into_iter()
            .find(|ancestor| {
                app.world()
                    .get::<Md3CarouselItemIndex>(*ancestor)
                    .is_some_and(|index| index.0 == 0)
            })
            .expect("carousel item slot for Item 0");
        let text_rect = laid_out_rect(&app, label);
        let slot_rect = laid_out_rect(&app, slot);
        assert!(
            text_rect.min.x >= slot_rect.min.x + 8.0
                && text_rect.min.y >= slot_rect.min.y + 8.0
                && text_rect.max.x <= slot_rect.max.x - 8.0
                && text_rect.max.y <= slot_rect.max.y - 8.0,
            "carousel label rect {text_rect:?} must sit inside its item slot {slot_rect:?} \
             with at least 8dp inset (corner radius must not clip the glyphs)"
        );
    }
}

#[test]
fn audit_sample_expansion_tile_leading_is_not_bullet_text() {
    // X10-1: the "Leading icon" tile used a tiny "●" text glyph instead
    // of an icon-sized leading slot.
    let mut app = test_app();
    spawn_sample(&mut app, "material-md3expansiontile");
    let texts = all_texts(&mut app);
    assert!(
        !texts.iter().any(|t| t == "●"),
        "expansion tile sample must not use a bullet text glyph as leading icon"
    );
}

#[test]
fn audit_sample_listitem_three_line_is_representative() {
    // X09-2: three-line item showed only two text lines and a tiny
    // bullet-glyph leading slot.
    let mut app = test_app();
    spawn_sample(&mut app, "material-md3listitem");
    let texts = all_texts(&mut app);
    assert!(
        !texts.iter().any(|t| t == "●"),
        "three-line item must not use a bullet text glyph as its leading slot"
    );
    assert!(
        texts.iter().any(|t| t.contains('\n')),
        "three-line item should carry three text lines (headline + two supporting lines)"
    );
}

#[test]
fn audit_sample_dialog_stages_have_placeholder_hint() {
    // X03-3 / X04-3: dialog stages were large, completely empty fields;
    // the sample should label the host stage.
    for route in ["material-md3dialog", "material-md3simpledialog"] {
        let mut app = test_app();
        spawn_sample(&mut app, route);
        let texts = all_texts(&mut app);
        assert!(
            texts
                .iter()
                .any(|t| t.contains("Closed dialog appears here")),
            "{route}: stage should explain that the closed dialog appears there, got {texts:?}"
        );
    }
}

#[test]
fn audit_sample_divider_stage_height_fits_content() {
    // X02-2: the interactive preview stage was 140 px high for roughly
    // half that much content.
    let mut app = test_app();
    spawn_sample(&mut app, "material-md3divider");
    let world = app.world_mut();
    let mut query = world.query::<&Node>();
    let world = &*world;
    // Stage-scale heights only (the harness root is 1200px): the old
    // 140px stage must be gone, replaced by a content-fitting height.
    let stage_heights: Vec<f32> = query
        .iter(world)
        .filter_map(|node| match node.height {
            Val::Px(h) if (100.0..300.0).contains(&h) => Some(h),
            _ => None,
        })
        .collect();
    assert!(
        stage_heights.is_empty(),
        "divider interactive stage height should fit its content (no 100-300px stage), got {stage_heights:?}"
    );
}

// ---------------------------------------------------------------------------
// Shared-widget handoffs (expected red until bevy_ui_material is fixed)
// ---------------------------------------------------------------------------

#[test]
fn audit_shared_closed_dialog_has_no_modal_registration() {
    // X03-1 / X04-1: a closed dialog must not register ModalDialog /
    // a modal TabGroup (dialog_surface.rs:243-248 inserts both
    // unconditionally), which produced "No focusable entities" warnings.
    let mut app = test_app();
    let dialog = spawn_widget(&mut app, |parent, theme| {
        Md3Dialog::new()
            .open(false)
            .title("Basic dialog")
            .actions([Md3DialogAction::new("Cancel")])
            .spawn(parent, theme)
    });
    assert!(
        app.world().get::<ModalDialog>(dialog).is_none(),
        "closed Md3Dialog must not carry ModalDialog"
    );
    assert!(
        app.world().get::<TabGroup>(dialog).is_none_or(|g| !g.modal),
        "closed Md3Dialog must not carry a modal TabGroup"
    );
    let simple = spawn_widget(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .open(false)
            .title("Select assignment")
            .options([Md3SimpleDialogOption::new(
                "treasury",
                "Treasury department",
            )])
            .spawn(parent, theme)
    });
    assert!(
        app.world().get::<ModalDialog>(simple).is_none(),
        "closed Md3SimpleDialog must not carry ModalDialog"
    );
    assert!(
        app.world().get::<TabGroup>(simple).is_none_or(|g| !g.modal),
        "closed Md3SimpleDialog must not carry a modal TabGroup"
    );
}

fn sheet_handle_wrapper(app: &mut App) -> Entity {
    let pill = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3SheetDragHandle)>();
        let world = &*world;
        query.iter(world).next().expect("sheet drag-handle pill").0
    };
    app.world().get::<ChildOf>(pill).expect("pill parent").0
}

#[test]
fn audit_shared_bottom_sheet_handle_focus_ring_is_compact() {
    // X05-1: Md3FocusRing on the full-width 48dp handle wrapper paints a
    // thick rectangle around the whole hit zone (sheet_interaction.rs:296).
    let mut app = test_app();
    spawn_widget(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .title("Modal sheet")
            .detent(Md3SheetDetent::Collapsed)
            .drag_handle(true)
            .modal()
            .spawn(parent, theme)
    });
    let wrapper = sheet_handle_wrapper(&mut app);
    assert!(
        app.world().get::<Md3FocusRing>(wrapper).is_none(),
        "focus ring must not sit on the full-width handle wrapper; \
         it belongs on the compact pill"
    );
}

#[test]
fn audit_shared_side_sheet_handle_focus_ring_is_compact() {
    // X06-2: same focus-ring-on-wrapper problem on the side sheet's
    // 48dp x 100% handle strip.
    let mut app = test_app();
    spawn_widget(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .title("Trailing sheet")
            .width(180.0)
            .drag_handle(true)
            .trailing()
            .modal()
            .spawn(parent, theme)
    });
    let wrapper = sheet_handle_wrapper(&mut app);
    assert!(
        app.world().get::<Md3FocusRing>(wrapper).is_none(),
        "focus ring must not sit on the full-height handle strip; \
         it belongs on the compact pill"
    );
}

#[test]
fn audit_shared_side_sheet_surface_is_row_layout() {
    // X06-1 (High): side-sheet surface is a Column, so the 100%-height
    // handle strip consumes the whole area, clipping title/content.
    // Expected: Row (handle strip beside the content column).
    let mut app = test_app();
    let sheet = spawn_widget(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .title("Leading sheet")
            .width(180.0)
            .drag_handle(true)
            .standard()
            .spawn(parent, theme)
    });
    let node = app.world().get::<Node>(sheet).expect("side sheet node");
    assert_eq!(
        node.flex_direction,
        FlexDirection::Row,
        "side sheet surface should lay out handle strip and content side by side"
    );
}

fn first_list_item_background(app: &mut App) -> Color {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3ListItemIndex, &BackgroundColor)>();
    let world = &*world;
    query
        .iter(world)
        .min_by_key(|(_, index, _)| index.0)
        .map(|(_, _, bg)| bg.0)
        .expect("a generated list item with a background")
}

#[test]
fn audit_shared_expressive_segmented_list_item_paints_separated_surface() {
    // X08-1: Expressive is stored but never read at spawn, and Segmented
    // only sets radii over the same Surface colour as the container, so
    // the "separated rounded segments" are invisible.
    let mut app = test_app();
    let list = spawn_widget(&mut app, |parent, theme| {
        Md3List::new()
            .style(Md3ListItemStyle::Expressive)
            .kind(Md3ListItemKind::Segmented)
            .lines(Md3ListItemLines::TwoLine)
            .items(3)
            .gap(8.0)
            .spawn(parent, theme)
    });
    let container_bg = app
        .world()
        .get::<BackgroundColor>(list)
        .map(|bg| bg.0)
        .unwrap_or(Color::NONE);
    let item_bg = first_list_item_background(&mut app);
    assert_ne!(
        item_bg, container_bg,
        "segmented items must paint a surface that differs from the list container \
         (otherwise the separated segments are invisible)"
    );
}

#[test]
fn audit_shared_expressive_segmented_item_paints_separated_surface() {
    // X09-1: same root cause for the standalone expressive segmented item.
    let mut app = test_app();
    let item = spawn_widget(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .style(Md3ListItemStyle::Expressive)
            .kind(Md3ListItemKind::Segmented)
            .lines(Md3ListItemLines::TwoLine)
            .headline("Expressive segmented item")
            .spawn(parent, theme)
    });
    let theme = app.world().resource::<Md3Theme>().clone();
    let surface = theme.color_scheme().surface;
    let item_bg = app
        .world()
        .get::<BackgroundColor>(item)
        .map(|bg| bg.0)
        .unwrap_or(Color::NONE);
    assert_ne!(
        item_bg, surface,
        "standalone segmented item must not paint the plain page Surface colour"
    );
}

#[test]
fn audit_shared_expansion_panel_initial_open_value_order_independent() {
    // X11-1 (shared root cause): initial_open_value resolves against the
    // panels registered *so far* (expansion_panel_list.rs:497-511), so
    // calling it before .panel(...) silently opens nothing.
    let mut app = test_app();
    spawn_widget(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .radio(true)
            .initial_open_value("account")
            .panel(
                Md3ExpansionPanel::new("Account")
                    .value("account")
                    .can_tap_on_header(true)
                    .row("Profile settings"),
            )
            .panel(
                Md3ExpansionPanel::new("Notifications")
                    .value("notifications")
                    .row("Email alerts"),
            )
            .spawn(parent, theme)
    });
    assert!(
        expanded_tile_with_title(&mut app, "Account"),
        "initial_open_value(\"account\") before .panel(...) must still open Account at spawn"
    );
}

#[test]
fn audit_shared_datatable_sort_arrow_has_spacing() {
    // X12-2 revisited against Flutter's `_buildHeadingCell`
    // (data_table.dart:896-908): the label row is
    // [label, _SortArrow, SizedBox(2)] — the arrow box sits directly
    // beside the label and the `_sortArrowPadding` spacer goes on the
    // arrow's far side, so the visible label-arrow spacing is the
    // icon box plus that trailing 2 dp spacer.
    let mut app = test_app();
    spawn_widget(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dessert")
            .numeric_column("Calories")
            .row(["Cupcake", "305"])
            .sort(0, true)
            .spawn(parent, theme)
    });
    let world = app.world_mut();
    let mut query = world.query::<(&Md3DataTableCell, &Children)>();
    let world = &*world;
    let heading_cell = query
        .iter(world)
        .find(|(cell, _)| cell.row.is_none() && cell.column == 0)
        .map(|(_, children)| children.iter().collect::<Vec<_>>())
        .expect("Dessert heading cell");
    assert_eq!(
        heading_cell.len(),
        3,
        "heading cell is [label, arrow, spacer]"
    );
    let spacer = heading_cell[2];
    let spacer_node = world.get::<Node>(spacer).expect("spacer node");
    assert_eq!(
        spacer_node.width,
        Val::Px(DATA_TABLE_SORT_ARROW_GAP_DP),
        "the far-side spacer after the sort arrow is _sortArrowPadding"
    );
    assert_eq!(DATA_TABLE_SORT_ARROW_GAP_DP, 2.0);
}

#[test]
fn audit_shared_vertical_stepper_body_centres_its_text() {
    // X13-1 revisited against recorded Flutter pixels (widget_parity
    // stepper_vertical/rest): Flutter's body Column centres the
    // content text in the padded content box (glyphs at x=143 in a
    // 312 dp stepper against the kit's former start-aligned x=85),
    // while the controls row fills the box width and start-aligns.
    // The kit body therefore stretches its children and centres the
    // content text with AlignSelf::Center.
    let mut app = test_app();
    spawn_widget(&mut app, |parent, theme| {
        Md3Stepper::new()
            .current_step(0)
            .step(
                Md3Step::new("Address")
                    .content("Street, city, and postal code.")
                    .state(Md3StepState::Editing)
                    .active(true),
            )
            .step(
                Md3Step::new("Payment")
                    .content("Card details and billing address.")
                    .state(Md3StepState::Indexed),
            )
            .spawn(parent, theme)
    });
    let (body_align, text_align) = {
        let world = app.world_mut();
        let mut query = world.query::<(&Md3StepContent, &Node, &Children)>();
        let (_content, node, children) = query
            .iter(world)
            .find(|(content, _, _)| content.0 == 0)
            .expect("active step body");
        let text = children
            .iter()
            .find(|entity| world.get::<Text>(*entity).is_some())
            .expect("body content text");
        let text_node = world.get::<Node>(text).expect("body text node");
        (node.align_items, text_node.align_self)
    };
    assert_eq!(
        body_align,
        AlignItems::Stretch,
        "vertical stepper body stretches its children so the controls row fills the content box"
    );
    assert_eq!(
        text_align,
        AlignSelf::Center,
        "vertical stepper body text centres in the padded content box like Flutter's"
    );
}

#[test]
fn audit_shared_horizontal_stepper_controls_have_start_inset() {
    // X13-2: horizontal controls wrapper has only top padding
    // (controls.rs:148-157), so Continue touches the stage's left edge
    // while the body text starts at the 24dp header padding.
    let mut app = test_app();
    spawn_widget(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .current_step(0)
            .step(
                Md3Step::new("Profile")
                    .content("Profile details.")
                    .state(Md3StepState::Editing)
                    .active(true),
            )
            .step(Md3Step::new("Workspace").content("Workspace preferences."))
            .spawn(parent, theme)
    });
    let button = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3StepControlButton)>();
        let world = &*world;
        query
            .iter(world)
            .next()
            .map(|(e, _)| e)
            .expect("a default stepper control button")
    };
    let wrapper = ancestors(&app, button, 4).into_iter().find(|e| {
        app.world().get::<Node>(*e).is_some_and(|node| {
            node.padding.top == Val::Px(16.0) && node.flex_direction == FlexDirection::Column
        })
    });
    let wrapper = wrapper.expect("controls wrapper (16dp top padding column)");
    let node = app
        .world()
        .get::<Node>(wrapper)
        .expect("controls wrapper node");
    assert_eq!(
        node.padding.left,
        Val::Px(24.0),
        "horizontal controls should share the body's 24dp start inset"
    );
    let _ = UiRect::ZERO;
}

#[test]
fn audit_shared_horizontal_stepper_disabled_label_is_dimmed() {
    // X13-3: spawn_step_label (widgets.rs:337-377) ignores
    // Md3StepState::Disabled, unlike the vertical label path.
    let mut app = test_app();
    spawn_widget(&mut app, |parent, theme| {
        Md3Stepper::new()
            .axis(Md3StepperAxis::Horizontal)
            .current_step(0)
            .step(
                Md3Step::new("Profile")
                    .content("Profile details.")
                    .state(Md3StepState::Editing)
                    .active(true),
            )
            .step(
                Md3Step::new("Archived")
                    .content("Disabled step.")
                    .state(Md3StepState::Disabled),
            )
            .spawn(parent, theme)
    });
    let label = text_entity(&mut app, "Archived").expect("Archived step label");
    let color = app
        .world()
        .get::<TextColor>(label)
        .expect("label text color")
        .0;
    assert!(
        color.alpha() < 0.99,
        "disabled horizontal step label should be dimmed (38% ink), alpha={}",
        color.alpha()
    );
}
