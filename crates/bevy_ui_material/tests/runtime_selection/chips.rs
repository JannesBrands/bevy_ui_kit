use super::common::{
    activate, background_token, border_token, children_of, chip_state, current_theme, has_text,
    root, test_app, text_token, tick,
};

use super::{
    click_pointer, descendants, labeled_descendant, observe_activate, observe_toggled,
    press_pointer,
};

use std::assert_matches;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::ecs::observer::On;
use bevy::prelude::{Entity, Node, Text};
use std::time::Duration;

use bevy::ui::{
    BackgroundColor, BorderColor, BorderRadius, BoxShadow, Display, InteractionDisabled, Pressed,
    Val,
};

use bevy_ui_material::components::selection::{Md3Chip, Md3ChipDeleted, Md3ChipKind};
use bevy_ui_material::foundations::state_layer::disabled_color;

use bevy_ui_material::core::assets::{Md3IconId, material_symbol_glyph};

use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};

/// The two checkmark stroke entities of `chip` (short leg, long leg),
/// found through the plate under the slot (or under the avatar).
fn stroke_entities(app: &App, chip: Entity) -> (Entity, Entity) {
    let paint = children_of(app, chip)[0];
    for child in children_of(app, paint) {
        for sub in children_of(app, child) {
            let subs = children_of(app, sub);
            if subs.len() == 2 {
                return (subs[0], subs[1]);
            }
        }
    }
    panic!("chip checkmark plate with two strokes")
}

/// Node width in px of `entity`.
fn px_width(app: &App, entity: Entity) -> f32 {
    match app.world().get::<Node>(entity).expect("node").width {
        Val::Px(px) => px,
        other => panic!("width must be px, got {other:?}"),
    }
}

/// Painted colour of a checkmark stroke entity.
fn stroke_color(app: &App, entity: Entity) -> bevy::color::Color {
    app.world()
        .get::<BackgroundColor>(entity)
        .expect("stroke colour")
        .0
}
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};

#[test]
fn filter_chip_hold_toggle_and_deselect_colours() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Documents", Md3ChipKind::Filter)
            .checkmark()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let toggles = observe_toggled(&mut app, chip);

    let paint = children_of(&app, chip)[0];
    let checkmark = children_of(&app, paint)[0];
    let label = children_of(&app, paint)[1];
    // The border binds on the foreground overlay, the paint node's last
    // child (`Md3ChipBorderOverlay`), not on the paint node itself.
    let overlay = *children_of(&app, paint)
        .last()
        .expect("chip border overlay is the paint node's last child");
    assert!(
        app.world()
            .entity(overlay)
            .contains::<bevy_ui_material::Md3ChipBorderOverlay>(),
        "border rides the foreground overlay"
    );
    // Framework default (`filter_chip.dart:332-338`): an unselected filter
    // chip label is `onSurfaceVariant`, not the gallery's `onSurface`.
    assert_eq!(
        text_token(&app, label),
        Some(SemanticToken::OnSurfaceVariant)
    );

    // Holding the pointer only sets `Pressed`; the chip must not toggle before
    // the click is completed (`bevy_ui_widgets-0.20.1/src/button.rs:60-113`).
    press_pointer(&mut app, chip);
    assert_matches!(app.world().entity(chip).get::<Pressed>(), Some(_));
    assert!(!chip_state(&app, chip).selected);
    assert!(toggles.lock().expect("toggle log").is_empty());

    click_pointer(&mut app, chip);
    assert_matches!(app.world().entity(chip).get::<Pressed>(), None);
    let state = chip_state(&app, chip);
    assert!(state.selected);
    assert_eq!(state.kind, Md3ChipKind::Filter);
    assert_matches!(app.world().entity(chip).get::<Md3Selected>(), Some(_));
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);
    // Selected filter chip (`filter_chip.dart:341-390`): `secondaryContainer`
    // fill, transparent side (no border binding), plus the checkmark.
    assert_eq!(
        background_token(&app, paint),
        Some(SemanticToken::SecondaryContainer)
    );
    assert_eq!(
        border_token(&app, overlay),
        None,
        "a selected chip's side is transparent in Flutter"
    );
    assert_eq!(
        text_token(&app, label),
        Some(SemanticToken::OnSecondaryContainer)
    );
    // The stroked path replaces the font glyph: at the toggle instant
    // the forward interval has not started drawing, so both legs are
    // still width 0 while the slot mounts.
    let (short, long) = stroke_entities(&app, chip);
    assert_eq!(px_width(&app, short), 0.0, "short leg not drawn yet");
    assert_eq!(px_width(&app, long), 0.0, "long leg not drawn yet");
    assert_eq!(
        app.world()
            .get::<Node>(checkmark)
            .expect("checkmark node")
            .display,
        Display::Flex
    );
    // Let the 195 ms select run settle before deselecting, exactly as a
    // real release sequence would: the reverse run starts from progress 1.
    tick(&mut app, Duration::from_millis(200));

    // Deselecting restores the flat framework row (`filter_chip.dart`):
    // the ink colour is `null`, so the chip `Material`'s opaque surface
    // canvas shows, with the `outlineVariant` border.
    click_pointer(&mut app, chip);
    assert!(!chip_state(&app, chip).selected);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true, false]);
    assert_matches!(app.world().entity(chip).get::<Md3Selected>(), None);
    // The shape side animates over 75 ms (`chip.dart:999,1408`): the
    // outlineVariant binding is held off while the side lerps and is
    // restored at settle (asserted after the checkmark asserts below).
    assert_eq!(
        background_token(&app, paint),
        Some(SemanticToken::Surface),
        "a flat unselected chip paints the Material surface canvas (Flutter null ink colour)"
    );
    assert_eq!(
        text_token(&app, label),
        Some(SemanticToken::OnSurfaceVariant)
    );
    // The checkmark fades/scales out over the reverse run's 50 ms interval
    // tail inside the full 195 ms controller (`chip.dart:42-44`) before
    // the slot unmounts and clears its glyph.
    assert_eq!(
        app.world()
            .get::<Node>(checkmark)
            .expect("checkmark node")
            .display,
        Display::Flex,
        "the checkmark stays mounted during the reverse run"
    );
    assert_ne!(
        stroke_color(&app, long),
        bevy::color::Color::NONE,
        "the full stroke path survives (fading) until the reverse run settles"
    );
    tick(&mut app, Duration::from_millis(30));
    {
        use bevy::color::Alpha as _;
        let midway = app
            .world()
            .get::<BorderColor>(overlay)
            .expect("overlay border")
            .top
            .alpha();
        assert!(
            (0.3..0.8).contains(&midway),
            "mid-lerp border alpha ({midway}) is between the transparent and outline endpoints"
        );
        assert_eq!(
            border_token(&app, overlay),
            None,
            "the theme binding stays off while the side lerps"
        );
    }
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        border_token(&app, overlay),
        Some(SemanticToken::OutlineVariant)
    );
    tick(&mut app, Duration::from_millis(200));
    let settled_checkmark = app.world().get::<Node>(checkmark).expect("checkmark node");
    assert_eq!(
        settled_checkmark.display,
        Display::Flex,
        "the settled slot-capable checkmark stays mounted at width 0"
    );
    assert_eq!(
        settled_checkmark.width,
        Val::Px(0.0),
        "the settled deselected slot reserves no width"
    );
    assert_eq!(
        stroke_color(&app, long),
        bevy::color::Color::NONE,
        "the settled deselected chip paints no checkmark stroke"
    );
    let background = app
        .world()
        .get::<BackgroundColor>(paint)
        .expect("chip background")
        .0;
    assert_eq!(
        background,
        current_theme(&app)
            .color_scheme()
            .color(SemanticToken::Surface),
        "deselecting returns the flat filter chip to the surface canvas"
    );
}

#[test]
fn chip_variants_follow_the_crate_contract() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let assist = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Plan", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    let suggestion = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Tomorrow", Md3ChipKind::Suggestion).spawn(&mut commands, parent, &theme)
    };
    let input = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .selected(true)
            .trailing_remove()
            .spawn(&mut commands, parent, &theme)
    };
    let elevated = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Lift", Md3ChipKind::Filter)
            .elevated()
            .spawn(&mut commands, parent, &theme)
    };
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Disabled", Md3ChipKind::Filter)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // `Filter`, `Choice`, and `Input` chips toggle; `Assist` and
    // `Suggestion` attach no activation observer.
    for chip in [assist, suggestion] {
        let activations = observe_activate(&mut app, chip);
        let toggles = observe_toggled(&mut app, chip);
        click_pointer(&mut app, chip);
        assert_eq!(activations.load(Ordering::SeqCst), 1);
        assert!(toggles.lock().expect("toggle log").is_empty());
        assert!(!chip_state(&app, chip).selected);
    }

    // WP-5/Z-11: input chips toggle like filter chips; the trailing
    // remove affordance is a separate path (`Md3ChipDeleted`).
    let input_toggles = observe_toggled(&mut app, input);
    assert!(chip_state(&app, input).trailing_remove);
    // Selected input paint before the toggle below deselects it.
    let input_paint = children_of(&app, input)[0];
    assert_eq!(
        background_token(&app, input_paint),
        Some(SemanticToken::SecondaryContainer)
    );
    click_pointer(&mut app, input);
    assert!(!chip_state(&app, input).selected);
    assert_eq!(*input_toggles.lock().expect("toggle log"), vec![false]);
    // Input chips paint `secondaryContainer` while selected
    // (`input_chip.dart:299-311`); assist labels stay `onSurface`
    // (`action_chip.dart:289-293`).
    let paint_of = |app: &App, entity| children_of(app, entity)[0];
    let assist_label = children_of(&app, paint_of(&app, assist))
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0 == "Plan")
        })
        .expect("assist label");
    assert_eq!(
        text_token(&app, assist_label),
        Some(SemanticToken::OnSurface)
    );
    // A disabled flat filter chip is transparent with the 12 % outline tint
    // (`filter_chip.dart:341-390`).
    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(paint_of(&app, disabled))
            .expect("disabled chip background")
            .0,
        bevy::color::Color::NONE
    );
    // The disabled outline rides the foreground border overlay, the
    // paint node's last child.
    let disabled_overlay = *children_of(&app, paint_of(&app, disabled))
        .last()
        .expect("chip border overlay is the paint node's last child");
    assert_eq!(
        app.world()
            .get::<BorderColor>(disabled_overlay)
            .expect("disabled chip border")
            .top,
        disabled_color(&scheme, 0.12)
    );
    // The input chip asserted `secondaryContainer` above, before its
    // click deselected it; flat unselected it now paints the surface canvas.
    assert_eq!(
        background_token(&app, paint_of(&app, input)),
        Some(SemanticToken::Surface)
    );

    // Elevated, unselected chips sit on `surfaceContainerLow`.
    assert!(chip_state(&app, elevated).elevated);
    assert_eq!(
        background_token(&app, paint_of(&app, elevated)),
        Some(SemanticToken::SurfaceContainerLow)
    );
    click_pointer(&mut app, elevated);
    assert!(chip_state(&app, elevated).selected);
    assert_eq!(
        background_token(&app, paint_of(&app, elevated)),
        Some(SemanticToken::SecondaryContainer)
    );

    // Disabled chips ignore both the pointer and the semantic path
    // (`toggles.rs:1962-1969` + `InteractionDisabled`).
    assert!(
        app.world()
            .entity(disabled)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert_matches!(app.world().entity(disabled).get::<Md3Disabled>(), Some(_));
    let disabled_toggles = observe_toggled(&mut app, disabled);
    click_pointer(&mut app, disabled);
    activate(&mut app, disabled);
    assert!(!chip_state(&app, disabled).selected);
    assert!(disabled_toggles.lock().expect("toggle log").is_empty());
}

// ---------------------------------------------------------------------------
// Radio group
// ---------------------------------------------------------------------------

/// WP-5/Z-11: `showCheckmark=false` also holds across a runtime toggle:
/// selecting the chip draws neither the checkmark nor the avatar drawer
/// out (`chip.dart:1808,1876-1888`).
#[test]
fn chip_show_checkmark_false_survives_selection_toggle() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .avatar()
            .show_checkmark(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let paint_children = children_of(&app, paint);
    let checkmark = paint_children[0];
    let avatar = paint_children[1];

    activate(&mut app, chip);
    assert!(chip_state(&app, chip).selected);
    tick(&mut app, Duration::from_millis(300));

    assert_eq!(
        app.world()
            .get::<Node>(checkmark)
            .expect("checkmark node")
            .display,
        Display::None,
        "the checkmark never mounts with showCheckmark=false"
    );
    let (short, _) = stroke_entities(&app, chip);
    assert_eq!(
        stroke_color(&app, short),
        bevy::color::Color::NONE,
        "no stroke paints with showCheckmark=false"
    );
    let avatar_node = app.world().get::<Node>(avatar).expect("avatar node");
    assert_eq!(
        avatar_node.display,
        Display::Flex,
        "the avatar stays mounted"
    );
    assert_eq!(
        avatar_node.width,
        Val::Px(20.0),
        "the avatar drawer never draws the avatar out"
    );
}

#[test]
fn chip_checkmark_reverse_runs_inside_full_select_controller() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Filter", Md3ChipKind::Filter)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let checkmark = children_of(&app, paint)[0];
    let (short, long) = stroke_entities(&app, chip);
    let settled_long = px_width(&app, long);
    assert!(settled_long > 0.0, "settled selected long leg drawn");
    assert!(
        px_width(&app, short) > 0.0,
        "settled selected short leg drawn"
    );

    // Deselecting runs the full 195 ms select controller in reverse
    // (`chip.dart:42`). Flutter's `CurvedAnimation` evaluates the
    // reverse curve directly on the reversing controller
    // (`animations.dart:444-466`), so the checkmark's 50 ms reverse
    // tail (`Interval(1 - 50/195, 1)`, `chip.dart:44,1067-1070`) fades
    // it out over the *first* 50 ms of the reverse and it is gone
    // well before the controller settles at 195 ms.
    activate(&mut app, chip);
    assert!(!chip_state(&app, chip).selected);
    assert_eq!(
        app.world()
            .get::<Node>(checkmark)
            .expect("chip checkmark")
            .display,
        Display::Flex,
        "the checkmark stays mounted while the reverse run plays"
    );
    tick(&mut app, Duration::from_millis(25));
    // Flutter paints the full stroke path in reverse (`chip.dart:2180-2182`):
    // both legs keep their full drawn widths while the colour fades
    // through the transparent-to-paint tween (`chip.dart:2170-2173`).
    assert!(
        (px_width(&app, long) - settled_long).abs() < 0.01,
        "at 25 ms the reverse long leg is still full width, got {}",
        px_width(&app, long)
    );
    use bevy::color::Alpha as _;
    let alpha = stroke_color(&app, long).alpha();
    assert!(
        (0.05..0.98).contains(&alpha),
        "at 25 ms the reverse tail is mid-fade, got alpha {alpha}"
    );
    tick(&mut app, Duration::from_millis(75));
    assert_eq!(
        stroke_color(&app, long),
        bevy::color::Color::NONE,
        "at 100 ms of the reverse the checkmark has faded out"
    );
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        stroke_color(&app, long),
        bevy::color::Color::NONE,
        "the reverse settles at 195 ms with no stroke painted"
    );
    let settled = app.world().get::<Node>(checkmark).expect("chip checkmark");
    assert_eq!(
        settled.display,
        Display::Flex,
        "the settled reverse leaves the slot mounted at width 0"
    );
    assert_eq!(settled.width, Val::Px(0.0));
}

/// WP-5/Z-11: at runtime, selecting an avatar chip with
/// `showCheckmark=false` keeps the avatar at full drawer width and never
/// mounts the checkmark (the transition gate, not just spawn).
#[test]
fn runtime_show_checkmark_false_keeps_avatar_on_toggle() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .avatar()
            .show_checkmark(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let paint = children_of(&app, chip)[0];
    let paint_children = children_of(&app, paint);
    let checkmark = paint_children[0];
    let avatar = paint_children[1];

    click_pointer(&mut app, chip);
    assert!(
        chip_state(&app, chip).selected,
        "input chips toggle on activation (WP-5/Z-11)"
    );
    tick(&mut app, Duration::from_millis(250));

    assert_eq!(
        app.world().get::<Node>(avatar).expect("avatar node").width,
        Val::Px(20.0),
        "the avatar drawer never draws out"
    );
    assert_eq!(
        app.world()
            .get::<Node>(avatar)
            .expect("avatar node")
            .display,
        Display::Flex,
        "the avatar stays mounted after selection"
    );
    let (short, _) = stroke_entities(&app, chip);
    assert_eq!(
        stroke_color(&app, short),
        bevy::color::Color::NONE,
        "the checkmark strokes never paint"
    );
    assert_eq!(
        app.world()
            .get::<Node>(checkmark)
            .expect("checkmark node")
            .display,
        Display::None
    );
}

#[test]
fn elevated_chip_paints_the_level_one_shadow() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Elevated", Md3ChipKind::Assist)
            .elevated()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    assert_eq!(
        app.world()
            .entity(paint)
            .get::<ThemeElevation>()
            .expect("elevated chip elevation")
            .level,
        ElevationLevel::Level1
    );

    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Disabled", Md3ChipKind::Assist)
            .elevated()
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, disabled)[0];
    assert_eq!(
        app.world()
            .entity(paint)
            .get::<ThemeElevation>()
            .expect("disabled chip elevation")
            .level,
        ElevationLevel::Level0
    );
}

#[test]
fn elevated_chip_shadow_paints_on_the_painted_surface_not_the_tap_target() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Elevated", Md3ChipKind::Assist)
            .elevated()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // The 48 dp root is only the tap target; a shadow there paints a
    // square rectangle taller than the 32 dp chip.
    assert!(
        app.world().entity(chip).get::<ThemeElevation>().is_none(),
        "tap-target root carries no elevation"
    );
    assert!(
        app.world().entity(chip).get::<BoxShadow>().is_none(),
        "tap-target root paints no shadow"
    );

    let paint = children_of(&app, chip)[0];
    assert_eq!(
        app.world()
            .entity(paint)
            .get::<ThemeElevation>()
            .expect("paint elevation")
            .level,
        ElevationLevel::Level1
    );
    assert!(
        app.world().entity(paint).get::<BoxShadow>().is_some(),
        "painted surface receives the shadow"
    );
    assert_eq!(
        app.world()
            .entity(paint)
            .get::<Node>()
            .expect("paint node")
            .border_radius,
        BorderRadius::all(Val::Px(8.0)),
        "the shadow follows the chip's 8 dp corners"
    );
}

#[test]
fn pressing_a_flat_chip_raises_its_painted_surface() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Flat", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let level = |app: &App| {
        app.world()
            .get::<ThemeElevation>(paint)
            .expect("paint elevation")
            .level
    };
    assert_eq!(level(&app), ElevationLevel::Level0);

    app.world_mut().entity_mut(chip).insert(Pressed);
    app.update();
    assert_eq!(level(&app), ElevationLevel::Level1);
    assert!(app.world().get::<BoxShadow>(chip).is_none());

    app.world_mut().entity_mut(chip).remove::<Pressed>();
    app.update();
    assert_eq!(level(&app), ElevationLevel::Level0);
}

// ---------------------------------------------------------------------------
// Wave 6 parity: chips, sliders, list tiles, dropdown menus, picker cancel
// ---------------------------------------------------------------------------

#[test]
fn chip_renders_avatar_leading_icon_and_delete_callback() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let avatar_chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .avatar()
            .trailing_remove()
            .spawn(&mut commands, parent, &theme)
    };
    let icon_chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Assist", Md3ChipKind::Assist)
            .leading_icon("add")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // `RawChip` clips a content-size avatar into the leading slot and paints the
    // `person` glyph inside it.
    let avatar_container = descendants(&app, avatar_chip)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("content-size avatar container");
    assert!(
        has_text(
            &app,
            avatar_container,
            material_symbol_glyph(&Md3IconId::Person)
        ),
        "the avatar renders the person glyph"
    );
    assert_eq!(
        background_token(&app, avatar_container),
        Some(SemanticToken::SurfaceContainerHighest)
    );

    // The leading icon slot uses the 18 dp icon with the `add` glyph.
    assert!(
        has_text(&app, icon_chip, material_symbol_glyph(&Md3IconId::Add)),
        "Assist chips render their leading icon"
    );

    // The trailing remove affordance is a separate 18 dp button that reports
    // through `Md3ChipDeleted` instead of toggling the chip.
    let delete = labeled_descendant(&app, avatar_chip, "Remove Anna");
    let deletions = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&deletions);
    app.world_mut()
        .entity_mut(avatar_chip)
        .observe(move |_: On<Md3ChipDeleted>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    let toggles = observe_toggled(&mut app, avatar_chip);
    click_pointer(&mut app, delete);
    assert_eq!(deletions.load(Ordering::SeqCst), 1);
    assert!(
        toggles.lock().expect("toggle log").is_empty(),
        "the delete affordance does not toggle the chip"
    );
    assert!(
        !chip_state(&app, avatar_chip).selected,
        "the chip keeps its own state; the host removes it on the event"
    );
}

/// Keyboard activation of the trailing remove affordance reports exactly
/// one `Md3ChipDeleted` and does not toggle the chip.
#[test]
fn chip_trailing_remove_keyboard_deletes() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .selected(true)
            .trailing_remove()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let delete = labeled_descendant(&app, chip, "Remove Anna");
    let deletions = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&deletions);
    app.world_mut()
        .entity_mut(chip)
        .observe(move |_: On<Md3ChipDeleted>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    let toggles = observe_toggled(&mut app, chip);

    // The keyboard path: focus the affordance and activate it with the
    // semantic Activate contract Enter/Space emit.
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(delete, bevy::input_focus::FocusCause::Navigated);
    activate(&mut app, delete);

    assert_eq!(
        deletions.load(Ordering::SeqCst),
        1,
        "exactly one deletion is reported"
    );
    assert!(
        toggles.lock().expect("toggle log").is_empty(),
        "removing does not toggle the chip"
    );
    assert!(
        chip_state(&app, chip).selected,
        "the chip keeps its own state; the host removes it on the event"
    );
}

/// WP-4: chip label padding lerps 8 → 4 dp between text scales 1 and 2.
#[test]
fn chip_label_padding_lerps_with_text_scale() {
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.set_text_scale(2.0);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .avatar()
            .spawn(&mut commands, parent, &theme)
    };
    let plain = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Plan", Md3ChipKind::Assist).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let chip_paint = children_of(&app, chip)[0];
    let avatar_node = app.world().get::<Node>(chip_paint).expect("chip node");
    assert_eq!(avatar_node.column_gap, Val::Px(4.0));
    // Plain inset at scale 2: Flutter padding 8 + label padding 4 = 12 dp
    // from the `RenderChip` edge, 13 dp from the painted edge including
    // the ink frame (`chip.dart:2543,2554-2562`); the 1 dp border sits
    // inside that edge, so 12 dp of Node padding here.
    let plain_paint = children_of(&app, plain)[0];
    let plain_node = app.world().get::<Node>(plain_paint).expect("chip node");
    assert_eq!(plain_node.padding.left, Val::Px(12.0));
    assert_eq!(plain_node.padding.right, Val::Px(12.0));
}

/// WP-5: RTL chips reverse their slots (avatar at the right edge with the
/// 8 dp Flutter padding inset, mirrored by `theme.direction`).
#[test]
fn rtl_chip_mirrors_avatar_side() {
    use bevy_ui_material::LayoutDirection;

    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.direction = LayoutDirection::Rtl;
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .avatar()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let paint = children_of(&app, chip)[0];
    let node = app.world().get::<Node>(paint).expect("chip node");
    assert_eq!(
        node.flex_direction,
        bevy::prelude::FlexDirection::RowReverse
    );
    // Leading (avatar) side in RTL: Flutter padding 8 from the painted
    // edge (ink frame included) = 8 dp Node padding inside the 1 dp
    // border; trailing label inset 8 + labelPadding 8 + frame 1 = 17
    // outer = 16 dp Node padding.
    assert_eq!(node.padding.right, Val::Px(8.0));
    assert_eq!(node.padding.left, Val::Px(16.0));
}

/// WP-7: chips carry a 48 dp tap-target root around the painted surface
/// (38 dp at standard density: the 20 dp `labelLarge` line height plus
/// 16 dp of vertical padding over the 32 dp floor, plus the ink frame),
/// with ripple state on the root aimed at the paint surface.
#[test]
fn chip_footprint_is_48_with_painted_height_paint() {
    use bevy_ui_material::effects::ripple::{Md3RipplePaintTarget, Md3RippleState};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let root_node = app.world().get::<Node>(chip).expect("root node");
    assert_eq!(root_node.height, Val::Px(48.0));
    assert_eq!(root_node.min_width, Val::Px(48.0));
    let paint = children_of(&app, chip)[0];
    assert_eq!(
        app.world()
            .get::<Node>(paint)
            .expect("paint node")
            .min_height,
        Val::Px(38.0)
    );
    assert!(app.world().get::<Md3RippleState>(chip).is_some());
    assert_eq!(
        app.world()
            .get::<Md3RipplePaintTarget>(chip)
            .map(|target| target.0),
        Some(paint)
    );
}

/// WP-7: choice chips toggle like filter chips; plain chips never select
/// and never show a checkmark.
#[test]
fn choice_toggles_and_plain_stays_unselected() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let choice = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Choice", Md3ChipKind::Choice).spawn(&mut commands, parent, &theme)
    };
    let plain = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Plain", Md3ChipKind::Plain)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let choice_toggles = observe_toggled(&mut app, choice);
    click_pointer(&mut app, choice);
    assert!(chip_state(&app, choice).selected);
    assert_eq!(*choice_toggles.lock().expect("toggle log"), vec![true]);

    click_pointer(&mut app, plain);
    assert!(
        chip_state(&app, plain).selected,
        "plain chips keep their seed state"
    );
    let plain_paint = children_of(&app, plain)[0];
    assert_eq!(
        background_token(&app, plain_paint),
        Some(SemanticToken::Surface),
        "plain chips paint the surface canvas, not a selected container"
    );
}

/// WP-7: a host avatar entity is clipped into the leading slot and the
/// delete affordance spans the full paint height with its own ripple.
#[test]
fn chip_avatar_entity_and_stretched_delete() {
    use bevy_ui_material::core::assets::Md3ButtonIcon;
    use bevy_ui_material::effects::ripple::Md3RippleState;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let host_avatar = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(20.0),
                height: Val::Px(20.0),
                ..Node::default()
            },
            BackgroundColor(bevy::color::Color::srgb(0.2, 0.4, 0.6)),
        ))
        .id();
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .avatar_entity(host_avatar)
            .trailing_remove()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // The host entity is reparented under the avatar container, which sits
    // under the paint surface and is content-size wide.
    let avatar_parent = app
        .world()
        .get::<bevy::ecs::hierarchy::ChildOf>(host_avatar)
        .expect("host avatar parent")
        .parent();
    assert_eq!(
        app.world().get::<Node>(avatar_parent).expect("node").width,
        Val::Px(20.0)
    );
    assert!(
        app.world().get::<Md3ButtonIcon>(host_avatar).is_none(),
        "the host subtree is untouched"
    );

    let delete = labeled_descendant(&app, chip, "Remove Anna");
    assert_eq!(
        app.world().get::<Node>(delete).expect("delete node").height,
        Val::Px(38.0),
        "the delete hit rect spans the full chip paint height"
    );
    assert!(app.world().get::<Md3RippleState>(delete).is_some());
}

/// WP-7: chip tooltip attaches to the root.
#[test]
fn chip_tooltip_attaches_to_root() {
    use bevy_ui_material::components::communication::Md3TooltipState;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .tooltip("Anna's chips")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert!(app.world().get::<Md3TooltipState>(chip).is_some());
}

/// Issue #7: an unselected chip must not reserve layout space for its
/// checkmark. The state sync used to force the checkmark node to
/// `Display::Flex` with the glyph mounted; with no transition running
/// nothing hid it again, so the label sat right of centre — and a later
/// theme change re-triggered the same wrong sync. Slot-capable chips
/// now stay mounted at width 0 with the glyph unmounted (the width is
/// what the selection drawer animates), which reserves no space.
#[test]
fn unselected_chip_checkmark_stays_collapsed_after_sync_and_theme_change() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Documents", Md3ChipKind::Filter)
            .checkmark()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let checkmark = children_of(&app, paint)[0];

    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(50));
    }
    let node = app.world().get::<Node>(checkmark).expect("checkmark node");
    assert_eq!(
        node.display,
        Display::Flex,
        "unselected chip checkmark node stays mounted at width 0 after sync"
    );
    assert_eq!(node.width, Val::Px(0.0));
    let (short, _) = stroke_entities(&app, chip);
    assert_eq!(
        stroke_color(&app, short),
        bevy::color::Color::NONE,
        "unselected chip checkmark strokes must paint nothing"
    );

    // A theme change replays the sync; it must not resurrect the slot.
    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .system_is_dark = true;
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(50));
    }
    let node = app.world().get::<Node>(checkmark).expect("checkmark node");
    assert_eq!(
        node.display,
        Display::Flex,
        "theme change must not resurrect the unselected checkmark slot width"
    );
    assert_eq!(node.width, Val::Px(0.0));
    assert_eq!(
        stroke_color(&app, short),
        bevy::color::Color::NONE,
        "theme change must not repaint the checkmark strokes"
    );
}

/// Issue #11: a chip label that cannot fit must end in an ellipsis
/// inside the chip instead of running past its edge.
#[test]
fn chip_label_truncates_with_ellipsis_in_narrow_parent() {
    use bevy::ui::ComputedNode;
    use bevy_ui_foundation::{UiTextLimits, UiTextOverflow};

    let mut app = super::common::test_app_with_ui();
    // Install the bundled font synchronously (as the sample runtime does):
    // without a loaded font the label never shapes and measures zero.
    {
        use bevy::asset::AssetId;
        use bevy::text::Font;
        let bytes = include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec();
        let _ = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .insert(AssetId::default(), Font::from_bytes(bytes.clone()));
        let inter = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .add(Font::from_bytes(bytes));
        app.world_mut()
            .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter));
    }
    app.update();
    let theme = current_theme(&app);
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(120.0),
            height: Val::Px(48.0),
            flex_direction: bevy::prelude::FlexDirection::Row,
            ..Default::default()
        })
        .id();
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new(
            "A very long label that cannot possibly fit into a narrow chip",
            Md3ChipKind::Filter,
        )
        .checkmark()
        .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    for _ in 0..6 {
        app.update();
    }

    let label = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Text)>();
        query
            .iter(world)
            .find_map(|(entity, text)| {
                (text.0.starts_with("A very long") || text.0.starts_with("A very"))
                    .then_some(entity)
            })
            .expect("chip label text")
    };
    assert_eq!(
        app.world().get::<UiTextLimits>(label),
        Some(&UiTextLimits {
            max_lines: Some(1),
            overflow: UiTextOverflow::Ellipsis,
        }),
        "chip label must carry one-line ellipsis limits"
    );
    let applied = app
        .world()
        .get::<Text>(label)
        .expect("chip label text")
        .0
        .clone();
    assert!(
        applied.ends_with('\u{2026}'),
        "truncated chip label must end in an ellipsis, got {applied:?}"
    );

    let chip_width = app
        .world()
        .get::<ComputedNode>(chip)
        .map_or(0.0, |computed| {
            computed.size().x * computed.inverse_scale_factor
        });
    assert!(
        chip_width <= 120.0,
        "chip must respect its narrow parent width, laid out {chip_width}px"
    );
}

#[path = "chips_border.rs"]
mod chips_border;

#[path = "chips_painted.rs"]
mod chips_painted;

#[path = "chips_check.rs"]
mod chips_check;
