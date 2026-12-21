//! Regression tests for the Batch-23/24 Material selection sample audit.
//!
//! Each test spawns one sample route headlessly (no window/GPU) and pins
//! the sample-level contract the audit reports require: wrapping rows
//! top-align their cells (S03-1/S08-3/S09-3), discrete slider value
//! labels are visible at rest (S08-1), the inset-icon caption describes
//! the accessible-only label truthfully (S08-2), the modal date-picker
//! stage fits the dialog incl. OK/Cancel (B17), sample action buttons
//! keep a single-line minimum width (S09-3/B11/B15/B19), input-mode time
//! picker cards hug their content (B24) and show their initial values
//! (B21), and the sample docs describe the demos that actually exist
//! (S09-2/S09-4/S10-1/S10-2, B2/B4/B8/B13/B14/B16/B18/B20/B25).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![cfg(feature = "runtime-material")]
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::Overflow;
use bevy_ui_material::components::selection::{
    Md3DatePickerMode, Md3DatePickerState, Md3ShowValueIndicator, Md3SliderState,
    Md3TimePickerState,
};
use bevy_ui_material::{Md3ActionPaintedSurface, Md3Plugin, Md3Theme};

use widget_samples::runtime::{SampleContext, SampleEnv};

fn sample_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.add_plugins(AssetPlugin::default());
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    app.add_plugins(Md3Plugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

/// Spawns `route` under a fresh root and flushes commands (no frame:
/// node/text components are inspected exactly as authored).
fn spawn_sample(route: &str) -> App {
    let mut app = sample_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    let env = SampleEnv::default();
    {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(960.0),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .id();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            md3_theme: &theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "unknown sample route {route}"
        );
    }
    app.world_mut().flush();
    app
}

/// Like [`spawn_sample`], but with Bevy's real `UiPlugin`/`TextPlugin`
/// layout and text stack (still no window or renderer).
fn sample_app_with_ui(route: &str) -> App {
    use bevy::asset::AssetApp as _;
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

    let theme = app.world().resource::<Md3Theme>().clone();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    let env = SampleEnv::default();
    {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(960.0),
                height: Val::Px(1200.0),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .id();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            md3_theme: &theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "unknown sample route {route}"
        );
    }
    app.world_mut().flush();
    app
}

/// Advances the frozen clock by `step` for exactly one frame.
fn tick(app: &mut App, step: Duration) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
}

fn px(val: Val) -> Option<f32> {
    match val {
        Val::Px(v) => Some(v),
        _ => None,
    }
}

fn parent_of(app: &App, entity: Entity) -> Option<Entity> {
    app.world()
        .entity(entity)
        .get::<ChildOf>()
        .map(ChildOf::parent)
}

fn ancestors(app: &App, mut entity: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    while let Some(parent) = parent_of(app, entity) {
        out.push(parent);
        entity = parent;
    }
    out
}

fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let mut out = vec![root];
    let mut index = 0;
    while index < out.len() {
        let entity = out[index];
        index += 1;
        if let Some(children) = app.world().entity(entity).get::<Children>() {
            for child in children.iter() {
                out.push(child);
            }
        }
    }
    out
}

fn text_entity(app: &mut App, label: &str) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &Text)>();
    query
        .iter(app.world())
        .find(|(_, text)| text.0 == label)
        .unwrap_or_else(|| panic!("label text entity {label:?} not found"))
        .0
}

fn has_caption(app: &mut App, label: &str) -> bool {
    let mut query = app.world_mut().query::<&Text>();
    query.iter(app.world()).any(|text| text.0 == label)
}

fn all_slider_states(app: &mut App) -> Vec<Md3SliderState> {
    let mut query = app.world_mut().query::<&Md3SliderState>();
    query.iter(app.world()).cloned().collect()
}

fn doc(name: &str) -> String {
    let path = format!(
        "{}/../../docs/src/material/{name}.md",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("reading {} failed: {err}", path))
}

/// S03-1/S08-3/S09-3: the shared wrapping row centres cells vertically,
/// so captions of differently tall cells (3 vs 2 radios, the 140 dp
/// vertical slider, 4- vs 3-entry menus) sit on different lines. The
/// row must top-align its cells.
#[test]
fn selection_rows_top_align_their_cells() {
    for (route, caption) in [
        ("material-md3radiobutton-group", "Enabled group"),
        ("material-md3slider", "Vertical"),
        ("material-md3menu", "Standard"),
    ] {
        let mut app = spawn_sample(route);
        let caption = text_entity(&mut app, caption);
        // caption -> cell -> row
        let cell = parent_of(&app, caption).expect("caption cell");
        let row = parent_of(&app, cell).expect("cell row");
        let node = app
            .world()
            .entity(row)
            .get::<Node>()
            .expect("row node")
            .clone();
        assert_eq!(
            node.align_items,
            AlignItems::FlexStart,
            "{route}: wrapping row must top-align cells so captions line up"
        );
    }
}

/// S08-1: `.value_label()` alone defaults to `OnlyForDiscrete`, which
/// hides the bubble at rest; the sample captions promise a value label
/// in the static preview, so both discrete specimens must pin
/// `AlwaysVisible`.
#[test]
fn discrete_slider_value_labels_are_visible_at_rest() {
    let mut app = spawn_sample("material-md3slider");
    let states = all_slider_states(&mut app);
    for steps in [5, 10] {
        let state = states
            .iter()
            .find(|state| state.steps == Some(steps) && state.value_label)
            .unwrap_or_else(|| panic!("discrete slider with {steps} steps not found"));
        assert_eq!(
            state.show_value_indicator,
            Md3ShowValueIndicator::AlwaysVisible,
            "steps={steps}: value indicator must be visible in the preview \
             without dragging"
        );
    }
}

/// S08-2: `.inset_icon()` spawns only a dot and `.label("Volume")` is an
/// accessible-only label, so the caption must not promise a visible
/// "Volume" label.
#[test]
fn inset_icon_caption_describes_accessible_label() {
    let mut app = spawn_sample("material-md3slider");
    assert!(
        !has_caption(&mut app, "Inset icon and label"),
        "caption promises a visible label the widget never paints"
    );
    assert!(
        has_caption(&mut app, "Inset icon (accessible label: Volume)"),
        "caption must state that Volume is the accessible label"
    );
}

/// B17: the modal date-picker stage is 440 dp tall — exactly the
/// calendar height, with no room for the dialog offset and the
/// OK/Cancel row, so the dialog was clipped. The clipping stage must
/// be taller than the 440 dp calendar presentation.
#[test]
fn modal_date_picker_stage_fits_the_dialog() {
    let mut app = spawn_sample("material-md3datepicker");
    let modal = {
        let mut query = app.world_mut().query::<(Entity, &Md3DatePickerState)>();
        query
            .iter(app.world())
            .find(|(_, state)| state.mode == Md3DatePickerMode::Modal)
            .expect("modal date picker")
            .0
    };
    let stage = ancestors(&app, modal)
        .into_iter()
        .find(|ancestor| {
            app.world()
                .entity(*ancestor)
                .get::<Node>()
                .is_some_and(|node| node.overflow == Overflow::clip())
        })
        .expect("clipping stage ancestor");
    let height = px(app
        .world()
        .entity(stage)
        .get::<Node>()
        .expect("stage node")
        .height)
    .expect("stage height in px");
    assert!(
        height >= 500.0,
        "stage height {height} dp cannot fit the 440 dp calendar dialog \
         plus its offset and OK/Cancel row"
    );
    // OK/Cancel exist inside the stage subtree.
    let texts: Vec<String> = descendants(&app, stage)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Text>()
                .map(|t| t.0.clone())
        })
        .collect();
    assert!(texts.iter().any(|t| t == "OK"), "modal OK action missing");
    assert!(
        texts.iter().any(|t| t == "Cancel"),
        "modal Cancel action missing"
    );
}

/// S09-3/B11/B15/B19: sample action buttons wrap onto two or three
/// lines because their painted surface may shrink to the longest word.
/// The painted surface must reserve a single-line minimum width for
/// the label.
#[test]
fn action_buttons_reserve_single_line_width() {
    for (route, label) in [
        ("material-md3menu", "Toggle expressive"),
        ("material-md3dropdownmenuformfield", "Inspect validation"),
        ("material-md3dropdownbuttonformfield", "Inspect validation"),
        (
            "material-md3inputdatepickerformfield",
            "Inspect parsed dates",
        ),
    ] {
        let mut app = spawn_sample(route);
        let text = text_entity(&mut app, label);
        let root = ancestors(&app, text)
            .into_iter()
            .find(|ancestor| {
                app.world()
                    .entity(*ancestor)
                    .get::<Md3ActionPaintedSurface>()
                    .is_some()
            })
            .unwrap_or_else(|| panic!("{route}: no painted button for {label:?}"));
        let painted = app
            .world()
            .entity(root)
            .get::<Md3ActionPaintedSurface>()
            .expect("painted surface marker")
            .painted;
        let min_width = px(app
            .world()
            .entity(painted)
            .get::<Node>()
            .expect("painted node")
            .min_width)
        .unwrap_or_else(|| panic!("{route}: painted min_width must be px"));
        let needed = label.chars().count() as f32 * 7.0 + 40.0;
        assert!(
            min_width >= needed,
            "{route}: {label:?} painted min_width {min_width} dp < \
             single-line estimate {needed} dp (label will wrap)"
        );
    }
}

/// B24: the two input-mode time-picker cards keep the widget's 360 dp
/// minimum height while their content settles at 256 dp, leaving a
/// large empty block under Cancel/OK. In this inline sample the input
/// cards must hug their content (`min_height: auto`).
#[test]
fn input_time_picker_cards_hug_their_content() {
    let mut app = spawn_sample("material-md3timepicker");
    let inputs: Vec<Entity> = {
        let mut query = app.world_mut().query::<(Entity, &Md3TimePickerState)>();
        query
            .iter(app.world())
            .filter(|(_, state)| state.mode.is_input())
            .map(|(entity, _)| entity)
            .collect()
    };
    assert_eq!(inputs.len(), 2, "sample has two input-mode pickers");
    for picker in inputs {
        let node = app
            .world()
            .entity(picker)
            .get::<Node>()
            .expect("picker node");
        assert_eq!(
            node.min_height,
            Val::Auto,
            "input-mode card must not keep the 360 dp minimum height"
        );
    }
}

/// B21 (sample level): the input-mode pickers are constructed with
/// values (9:15 AM and disabled 07:00), so their hour/minute tiles must
/// still show those digits after several settled frames. This variant
/// runs with the real `UiPlugin`/`TextPlugin` stack the sample binary
/// uses, so the native editable-text projection also gets to run.
#[test]
fn sample_time_picker_input_fields_show_initial_values() {
    let mut app = sample_app_with_ui("material-md3timepicker");
    app.update();
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    app.update();

    let pickers: Vec<(Entity, Md3TimePickerState)> = {
        let mut query = app.world_mut().query::<(Entity, &Md3TimePickerState)>();
        query
            .iter(app.world())
            .map(|(entity, state)| (entity, *state))
            .collect()
    };
    let enabled = pickers
        .iter()
        .find(|(_, state)| {
            state.mode.is_input() && !state.disabled && (state.hour, state.minute) == (9, 15)
        })
        .expect("enabled 9:15 input picker")
        .0;
    let enabled_texts: Vec<String> = descendants(&app, enabled)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Text>()
                .map(|t| t.0.clone())
        })
        .collect();
    assert!(
        enabled_texts.iter().any(|t| t == "09") && enabled_texts.iter().any(|t| t == "15"),
        "9:15 input tiles must show 09/15, got {enabled_texts:?}"
    );
    for entity in descendants(&app, enabled) {
        let is_digit = app
            .world()
            .entity(entity)
            .get::<Text>()
            .is_some_and(|text| text.0 == "09" || text.0 == "15");
        if is_digit {
            let alpha = app
                .world()
                .entity(entity)
                .get::<TextColor>()
                .map_or(0.0, |color| color.0.alpha());
            assert!(
                alpha > 0.05,
                "09/15 digit text must be effectively visible, got alpha {alpha}"
            );
        }
    }

    let disabled = pickers
        .iter()
        .find(|(_, state)| {
            state.mode.is_input() && state.disabled && (state.hour, state.minute) == (7, 0)
        })
        .expect("disabled 07:00 input picker")
        .0;
    let disabled_texts: Vec<String> = descendants(&app, disabled)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Text>()
                .map(|t| t.0.clone())
        })
        .collect();
    assert!(
        disabled_texts.iter().any(|t| t == "07") && disabled_texts.iter().any(|t| t == "00"),
        "disabled 07:00 input tiles must show 07/00, got {disabled_texts:?}"
    );
}

// ---------------------------------------------------------------------------
// Documentation tests: the docs must describe the demos that exist.
// ---------------------------------------------------------------------------

/// S09-2 + S09-4: menu doc claimed Ctrl+O, a Reopen button and
/// `<Section>: selected` statuses; the sample has Ctrl+N/Ctrl+S, three
/// toggle buttons and `Menu selected "<label>"`, and `.selected()` has
/// no visible fill in inline previews.
#[test]
fn doc_menu_matches_sample() {
    let doc = doc("md3menu");
    for stale in ["Ctrl+O", "Reopen closed previews", "Standard: selected"] {
        assert!(
            !doc.contains(stale),
            "md3menu.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "Ctrl+N",
        "Ctrl+S",
        "Toggle standard",
        "`Menu selected \"<label>\"`",
        "no fill in the inline preview",
    ] {
        assert!(
            doc.contains(expected),
            "md3menu.md must mention {expected:?}"
        );
    }
}

/// S10-1 + S10-2: menu-bar doc claimed a disabled "Help" section and
/// `<section>: selected/dismissed` statuses; the sample section is
/// named "Disabled", statuses are the generic `Menu selected …`, and
/// all panels start closed.
#[test]
fn doc_menubar_matches_sample() {
    let doc = doc("md3menubar");
    for stale in [
        "disabled Help section",
        "<section>: selected",
        "<section>: dismissed",
    ] {
        assert!(
            !doc.contains(stale),
            "md3menubar.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "\"Disabled\"",
        "`Menu selected \"<label>\"`",
        "start closed",
    ] {
        assert!(
            doc.contains(expected),
            "md3menubar.md must mention {expected:?}"
        );
    }
}

/// S08-2 (doc part): the slider doc repeated the "inset icon and label"
/// promise; the label is accessible-only.
#[test]
fn doc_slider_matches_sample() {
    let doc = doc("md3slider");
    assert!(
        !doc.contains("inset icon and label (Volume)"),
        "md3slider.md promises a visible Volume label"
    );
    assert!(
        doc.contains("accessible label"),
        "md3slider.md must call Volume an accessible label"
    );
}

/// B2: submenu-button doc described Share/Social/Empty demos that do
/// not exist; the sample shows File/Edit/Disabled.
#[test]
fn doc_submenu_button_matches_sample() {
    let doc = doc("md3submenubutton");
    for stale in [
        "Share button with nested submenus (Social",
        "Empty menu button",
        "`Share: opened`",
        "`Share: selected",
        "`Share: dismissed`",
    ] {
        assert!(
            !doc.contains(stale),
            "md3submenubutton.md still describes the old demo ({stale:?})"
        );
    }
    for expected in ["Export", "Unavailable", "`Menu selected \"<label>\"`"] {
        assert!(
            doc.contains(expected),
            "md3submenubutton.md must mention {expected:?}"
        );
    }
}

/// B4: popup-menu-button doc described Over/Under/Text-style popups
/// that do not exist; the sample shows the default MoreVert, the
/// Settings-icon under popup, and Disabled.
#[test]
fn doc_popup_menu_button_matches_sample() {
    let doc = doc("md3popupmenubutton");
    for stale in [
        "Text style popup",
        "Over popup: opened",
        "Under Share popup",
        "elevated `Text style`",
    ] {
        assert!(
            !doc.contains(stale),
            "md3popupmenubutton.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "Settings",
        "`Menu selected \"<label>\"`",
        "dismissed without a selection",
    ] {
        assert!(
            doc.contains(expected),
            "md3popupmenubutton.md must mention {expected:?}"
        );
    }
}

/// B8: dropdown-menu doc named Fruit/Account/Unavailable/Filter/
/// Invalid/Destination fields; the sample shows Flavor/Size/Place/
/// Delivery/Country/Locked/Fruit-filter.
#[test]
fn doc_dropdown_menu_matches_sample() {
    let doc = doc("md3dropdownmenu");
    for stale in [
        "enabled Fruit (helper `Pick a fruit`)",
        "leading-icon Account",
        "status pill reports `<name>: <text> (<value>)`",
    ] {
        assert!(
            !doc.contains(stale),
            "md3dropdownmenu.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "Flavor",
        "Choose a size",
        "Type to filter",
        "`Dropdown selected #<n> \"<text>\" (value \"<value>\")`",
    ] {
        assert!(
            doc.contains(expected),
            "md3dropdownmenu.md must mention {expected:?}"
        );
    }
}

/// B13: dropdown-menu-form-field doc described Plan/Legacy/Seat-class
/// fields; the sample shows Destination/Destination Work/Locked/
/// Server check.
#[test]
fn doc_dropdown_menu_form_field_matches_sample() {
    let doc = doc("md3dropdownmenuformfield");
    for stale in [
        "Plan field (helper `Choose Basic, Pro, or Legacy`)",
        "Legacy plan is no longer available",
        "Seat class is required",
    ] {
        assert!(
            !doc.contains(stale),
            "md3dropdownmenuformfield.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "Destination",
        "Please choose an option",
        "This value was rejected by the server",
        "Inspect validation",
    ] {
        assert!(
            doc.contains(expected),
            "md3dropdownmenuformfield.md must mention {expected:?}"
        );
    }
}

/// B14: dropdown-button doc described Start/Center/End alignment
/// demos; the sample shows Alpha/hint/Week/One/Green/Locked A.
#[test]
fn doc_dropdown_button_matches_sample() {
    let doc = doc("md3dropdownbutton");
    for stale in [
        "Start (default), Center, and End alignment dropdowns with Small/Medium/Large entries (Medium preselected)",
        "Click a Start, Center, or End alignment trigger",
    ] {
        assert!(
            !doc.contains(stale),
            "md3dropdownbutton.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "Alpha",
        "Select a size",
        "Dropdown button selected \"<text>\" (#<n>) with value \"<value>\"",
    ] {
        assert!(
            doc.contains(expected),
            "md3dropdownbutton.md must mention {expected:?}"
        );
    }
}

/// B16: dropdown-button-form-field doc described Free/Team/Legacy
/// fields; the sample shows destination/work/disabled/forced fields.
#[test]
fn doc_dropdown_button_form_field_matches_sample() {
    let doc = doc("md3dropdownbuttonformfield");
    for stale in [
        "interaction validation on a required Free/Team/Legacy choice (hint `Choose a plan`)",
        "Legacy plan is no longer available",
        "dense valid Team selection",
    ] {
        assert!(
            !doc.contains(stale),
            "md3dropdownbuttonformfield.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "Choose a destination",
        "This value was rejected by the server",
        "Inspect validation",
    ] {
        assert!(
            doc.contains(expected),
            "md3dropdownbuttonformfield.md must mention {expected:?}"
        );
    }
}

/// B18: date-picker doc promised Open-dialog buttons, disabled
/// 2026-06-19 and weekday-only picking; the sample permanently shows
/// the modal picker and disables 2026-06-20.
#[test]
fn doc_date_picker_matches_sample() {
    let doc = doc("md3datepicker");
    for stale in [
        "disabled 2026-06-19, weekdays-only",
        "Open single-date dialog",
        "Open date-range dialog",
        "weekends and 2026-06-19 are disabled",
        "`Single date: YYYY-MM-DD`",
    ] {
        assert!(
            !doc.contains(stale),
            "md3datepicker.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "2026-06-20",
        "`Docked single: <date>`",
        "`Modal pending: <date>`",
        "`Modal confirmed: <date>`",
        "Modal cancelled; restored the last confirmed date",
    ] {
        assert!(
            doc.contains(expected),
            "md3datepicker.md must mention {expected:?}"
        );
    }
}

/// B20: input-date doc described Start/End/Review fields; the sample
/// shows Event date/Deadline/Birthday.
#[test]
fn doc_input_date_picker_matches_sample() {
    let doc = doc("md3inputdatepickerformfield");
    for stale in [
        "prefilled Start date field that rejects empty input",
        "Review date field with custom",
        "`Submitted date text:",
        "Clear and submit Start date",
    ] {
        assert!(
            !doc.contains(stale),
            "md3inputdatepickerformfield.md still describes the old demo ({stale:?})"
        );
    }
    for expected in [
        "Event date",
        "Deadline",
        "Birthday",
        "`Submitted \"<text>\"`",
        "Inspect parsed dates",
    ] {
        assert!(
            doc.contains(expected),
            "md3inputdatepickerformfield.md must mention {expected:?}"
        );
    }
}

/// B25: time-picker doc described Start/End pickers and an
/// `Open landscape time dialog` button; the sample shows the Alarm,
/// Departure, Input and Disabled pickers.
#[test]
fn doc_time_picker_matches_sample() {
    let doc = doc("md3timepicker");
    for stale in [
        "12-hour Dial picker (Start time)",
        "24-hour vertical Input picker (End time)",
        "Open landscape time dialog",
    ] {
        assert!(
            !doc.contains(stale),
            "md3timepicker.md still describes the old demo ({stale:?})"
        );
    }
    for expected in ["10:30", "14:45", "9:15", "07:00", "picked"] {
        assert!(
            doc.contains(expected),
            "md3timepicker.md must mention {expected:?}"
        );
    }
}
