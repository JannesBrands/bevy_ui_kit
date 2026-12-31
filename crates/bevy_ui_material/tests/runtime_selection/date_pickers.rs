use super::common::{
    activate, border_token, children_of, current_theme, has_text, root, test_app, tick,
};

use super::{click_pointer, labeled_descendant};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use std::time::Duration;

use bevy::prelude::Node;

use bevy::ui::{UiTransform, Val};

use bevy_ui_foundation::date::Locale;

use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerEntryMode, Md3DatePickerMode, Md3DatePickerSelection,
    Md3DatePickerState, weekday,
};

use bevy_ui_material::core::events::Md3Date;

use bevy_ui_material::foundations::color::SemanticToken;

#[test]
fn date_picker_state_navigation_and_constraints() {
    let mut state =
        Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 1, 15));

    // `show_month` clamps the month into `1..=12`
    // (`src/components/selection/pickers.rs:194-198`).
    state.show_month(2026, 13);
    assert_eq!((state.visible_year, state.visible_month), (2026, 12));
    state.show_month(2026, 0);
    assert_eq!(state.visible_month, 1);

    // Month paging crosses year boundaries (`pickers.rs:200-218`).
    state.previous_month();
    assert_eq!((state.visible_year, state.visible_month), (2025, 12));
    state.next_month();
    assert_eq!((state.visible_year, state.visible_month), (2026, 1));

    // January 2026 starts on a Thursday (0 = Sunday, `pickers.rs:320-342`);
    // the six-week grid always holds 42 cells with blank adjacent-month slots.
    let grid = state.calendar_grid();
    assert_eq!(grid.len(), 42);
    assert_eq!(weekday(Md3Date::new(2026, 1, 1)), 4);
    assert_eq!(grid.iter().take_while(|cell| cell.is_none()).count(), 4);
    assert_eq!(grid.iter().flatten().count(), 31);

    // Only dates on the visible page are selectable (`pickers.rs:252-256`).
    assert!(state.select(Md3Date::new(2026, 1, 20)));
    assert_eq!(
        state.selection,
        Md3DatePickerSelection::Single(Md3Date::new(2026, 1, 20))
    );
    assert!(!state.select(Md3Date::new(2026, 2, 1)));
    assert_eq!(
        state.selection,
        Md3DatePickerSelection::Single(Md3Date::new(2026, 1, 20))
    );

    // Minimum, maximum, and explicitly disabled dates (`pickers.rs:220-238`).
    let constrained = state
        .with_min_date(Md3Date::new(2026, 1, 10))
        .with_max_date(Md3Date::new(2026, 1, 20))
        .with_disabled_date(Md3Date::new(2026, 1, 12));
    assert!(!constrained.is_date_enabled(Md3Date::new(2026, 1, 9)));
    assert!(!constrained.is_date_enabled(Md3Date::new(2026, 1, 21)));
    assert!(!constrained.is_date_enabled(Md3Date::new(2026, 1, 12)));
    assert!(constrained.is_date_enabled(Md3Date::new(2026, 1, 11)));
    assert_eq!(constrained.enabled_day_count(), 10);
    let mut constrained = constrained;
    assert!(!constrained.select(Md3Date::new(2026, 1, 12)));
    assert!(constrained.select(Md3Date::new(2026, 1, 19)));
    assert_eq!(
        constrained.picked_event(Entity::PLACEHOLDER).start,
        Md3Date::new(2026, 1, 19)
    );

    // Defaults are single-date docked pickers (`pickers.rs:138-142`).
    let default = Md3DatePickerState::default();
    assert_eq!(default.mode, Md3DatePickerMode::Docked);
    assert!(!default.mode.is_modal());
    assert_eq!(default.selection.start(), Md3Date::new(2026, 1, 1));

    // Header paging stops at the configured bound months, so the chevrons can
    // mirror Flutter's disabled buttons at `firstDate`/`lastDate`.
    let january =
        Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 1, 1))
            .with_min_date(Md3Date::new(2026, 1, 1))
            .with_max_date(Md3Date::new(2026, 3, 31));
    assert!(!january.can_previous_month());
    assert!(january.can_next_month());
    let march = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 3, 1))
        .with_min_date(Md3Date::new(2026, 1, 1))
        .with_max_date(Md3Date::new(2026, 3, 31));
    assert!(march.can_previous_month());
    assert!(!march.can_next_month());
    let unbounded =
        Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 1, 1));
    assert!(unbounded.can_previous_month());
    assert!(unbounded.can_next_month());
}

#[test]
fn date_picker_spawn_snapshots_the_theme_locale() {
    let mut app = test_app();
    let parent = root(&mut app);

    // The builder state defaults to `en`; spawning against a `de-DE` theme
    // must snapshot that locale into the picker state, shift the calendar
    // grid to a Monday start, and paint the German weekday header, while
    // the numeric `yyyy-mm` header stays locale-independent.
    let mut german_theme = current_theme(&app);
    german_theme.locale = Locale::parse("de-DE").expect("valid locale");
    let state = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 1, 15));
    assert_eq!(state.locale.as_str(), "en");
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(state).spawn(&mut commands, parent, &german_theme)
    };
    app.update();

    let spawned = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(spawned.locale, german_theme.locale);
    assert_eq!(spawned.locale.as_str(), "de-DE");
    let grid = spawned.calendar_grid();
    assert_eq!(grid.iter().take_while(|cell| cell.is_none()).count(), 3);
    assert_eq!(grid[3], Some(Md3Date::new(2026, 1, 1)));
    assert!(has_text(&app, picker, "M"), "narrow Monday label");
    assert!(has_text(&app, picker, "Januar 2026"));

    // The default theme keeps the legacy Sunday-first presentation.
    let default_theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 1, 15),
        ))
        .spawn(&mut commands, parent, &default_theme)
    };
    app.update();

    let spawned = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(spawned.locale.as_str(), "en");
    let grid = spawned.calendar_grid();
    assert_eq!(grid.iter().take_while(|cell| cell.is_none()).count(), 4);
    assert_eq!(grid[4], Some(Md3Date::new(2026, 1, 1)));
    assert!(has_text(&app, picker, "S"), "narrow Sunday label");
    assert!(has_text(&app, picker, "January 2026"));
}

#[test]
fn date_picker_range_selection_and_picked_event() {
    let mut state =
        Md3DatePickerState::new_range(Md3DatePickerMode::Modal, Md3Date::new(2026, 3, 10), None);

    // First pick sets the end, a later pick starts a new range
    // (`pickers.rs:240-280`).
    assert!(state.select(Md3Date::new(2026, 3, 20)));
    assert_eq!(
        state.selection,
        Md3DatePickerSelection::Range(Md3Date::new(2026, 3, 10), Some(Md3Date::new(2026, 3, 20)))
    );
    let event = state.picked_event(Entity::PLACEHOLDER);
    assert_eq!(event.start, Md3Date::new(2026, 3, 10));
    assert_eq!(event.end, Some(Md3Date::new(2026, 3, 20)));

    // A third pick discards the old range end.
    assert!(state.select(Md3Date::new(2026, 3, 25)));
    assert_eq!(
        state.selection,
        Md3DatePickerSelection::Range(Md3Date::new(2026, 3, 25), None)
    );
    assert_eq!(state.picked_event(Entity::PLACEHOLDER).end, None);

    // Picking before the start swaps the two dates.
    let mut swapped =
        Md3DatePickerState::new_range(Md3DatePickerMode::Modal, Md3Date::new(2026, 3, 10), None);
    assert!(swapped.select(Md3Date::new(2026, 3, 5)));
    assert_eq!(
        swapped.selection,
        Md3DatePickerSelection::Range(Md3Date::new(2026, 3, 5), Some(Md3Date::new(2026, 3, 10)))
    );
    assert_eq!(swapped.selection.start(), Md3Date::new(2026, 3, 5));
    assert_eq!(swapped.selection.end(), Some(Md3Date::new(2026, 3, 10)));

    // The spawned picker keeps the state and derives the same pick payload
    // (`pickers.rs:282-290,869-905`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(swapped)
            .mode(Md3DatePickerMode::ModalInput)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let spawned = app
        .world()
        .get::<Md3DatePickerState>(entity)
        .expect("date picker state");
    assert!(spawned.mode.is_modal());
    assert_eq!(spawned.picked_event(entity).start, Md3Date::new(2026, 3, 5));
    assert_eq!(
        spawned.picked_event(entity).end,
        Some(Md3Date::new(2026, 3, 10))
    );
    assert_eq!(
        app.world()
            .get::<bevy_ui_material::foundations::theme::ThemeContext>(entity),
        Some(&bevy_ui_material::foundations::theme::ThemeContext::Dialog)
    );
}

#[test]
fn date_picker_mode_container_and_month_slide_animate() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 1, 15),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        app.world().get::<Node>(picker).expect("picker node").height,
        Val::Auto,
        "the settled container keeps its natural height"
    );

    // Switching to the input presentation animates the dialog container
    // over 200 ms on `Curves.easeIn` (`date_picker.dart:51,756-760`):
    // `easeIn(0.5) = 0.3154` moves 440 dp -> 320 dp to ~402 dp halfway.
    // WP-23-14/MAT-07: entry mode and live toggle state move with the
    // presentation mode (the builder's `mode()` keeps them in sync;
    // direct field mutation must do the same).
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DatePickerState>(picker)
            .expect("date picker state");
        state.mode = Md3DatePickerMode::ModalInput;
        state.initial_entry_mode = Md3DatePickerEntryMode::Input;
        state.show_input = true;
    }
    app.update();
    tick(&mut app, Duration::from_millis(100));
    let mid_height = match app.world().get::<Node>(picker).expect("picker node").height {
        Val::Px(height) => height,
        other => panic!("expected px height mid-animation, got {other:?}"),
    };
    assert!(
        (390.0..415.0).contains(&mid_height),
        "container height is ~402 dp at the midpoint, got {mid_height}"
    );
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        app.world().get::<Node>(picker).expect("picker node").height,
        Val::Auto,
        "the settled container returns to its natural height"
    );

    // Month paging slides the incoming page in over 200 ms on
    // `Curves.ease` (`calendar_date_picker.dart:748-765`): at the midpoint
    // (`ease(0.5) = 0.8024`) the page sits ~65 dp from rest.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DatePickerState>(picker)
            .expect("date picker state");
        state.mode = Md3DatePickerMode::Modal;
        state.initial_entry_mode = Md3DatePickerEntryMode::Calendar;
        state.show_input = false;
    }
    app.update();
    // WP-10 structure: root children are [header block, content, ...];
    // the calendar node is the content container's first child, and
    // the day grid sits inside its clipped slide area.
    let content = children_of(&app, picker)[1];
    let calendar = children_of(&app, content)[0];
    let slide_area = children_of(&app, calendar)[0];
    let grid = children_of(&app, slide_area)[1];
    let next = labeled_descendant(&app, picker, "Next month");
    click_pointer(&mut app, next);
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("date picker state");
    assert_eq!(state.visible_month, 2);
    let offset_x = |app: &App| match app
        .world()
        .get::<UiTransform>(grid)
        .expect("grid transform")
        .translation
        .x
    {
        Val::Px(dp) => dp,
        Val::Percent(pct) => pct,
        other => panic!("month slide offset must be px/percent, got {other:?}"),
    };
    assert!(
        offset_x(&app) > 300.0,
        "the incoming February page starts a page width out, got {}",
        offset_x(&app)
    );
    tick(&mut app, Duration::from_millis(100));
    let mid_offset = offset_x(&app);
    assert!(
        (40.0..90.0).contains(&mid_offset),
        "the page is ~65 dp out at the slide midpoint, got {mid_offset}"
    );
    tick(&mut app, Duration::from_millis(100));
    assert!(
        offset_x(&app).abs() < 0.01,
        "the settled page rests at zero offset"
    );
}

#[test]
fn date_picker_outlines_today_including_when_selected() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let today = Md3Date::new(2026, 1, 15);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(
            Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 1, 10))
                .with_today(today),
        )
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let day = labeled_descendant(&app, picker, "Thursday, Jan 15, 2026, Today");
    assert_eq!(
        app.world().get::<Node>(day).expect("today node").border,
        bevy::ui::UiRect::all(Val::Px(1.0)),
        "today is outlined with a 1 dp border"
    );
    assert_eq!(border_token(&app, day), Some(SemanticToken::Primary));

    // Selecting today keeps the 1dp outline, repainted in
    // `onPrimary` inside the filled selection circle (measured in
    // the Flutter reference render).
    activate(&mut app, day);
    assert_eq!(
        app.world().get::<Node>(day).expect("selected node").border,
        bevy::ui::UiRect::all(Val::Px(1.0))
    );
    assert_eq!(border_token(&app, day), Some(SemanticToken::OnPrimary));
}

use super::common::{press_logical_key, type_text};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;
use bevy_ui_material::core::events::Md3DatePicked;

/// Modal-input date field: typing an ISO date and pressing Enter moves
/// the selection; invalid text latches the field error and leaves the
/// selection untouched. OK then reports the typed date.
#[test]
fn date_picker_modal_input_types_date() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::ModalInput,
            Md3Date::new(2026, 1, 15),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let field = {
        let world = app.world();
        let mut found = None;
        let mut stack = vec![picker];
        while let Some(entity) = stack.pop() {
            if world.get::<Md3TextFieldState>(entity).is_some() {
                found = Some(entity);
                break;
            }
            if let Some(children) = world.get::<bevy::ecs::hierarchy::Children>(entity) {
                stack.extend(children.iter().copied());
            }
        }
        found.expect("modal-input date text field")
    };
    // The field opens on Flutter's compact format (zero-padded
    // month/day, four-digit year).
    assert_eq!(
        app.world()
            .get::<Md3TextFieldState>(field)
            .expect("date field state")
            .value,
        "01/15/2026"
    );

    let picked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = std::sync::Arc::clone(&picked);
    app.world_mut().entity_mut(picker).observe(
        move |event: bevy::ecs::observer::On<Md3DatePicked>| {
            sink.lock()
                .expect("date log")
                .push((event.start, event.end));
        },
    );

    let clear_and_type = |app: &mut App, text: &str| {
        click_pointer(app, field);
        for _ in 0..16 {
            press_logical_key(
                app,
                bevy::input::keyboard::KeyCode::Backspace,
                bevy::input::keyboard::Key::Backspace,
            );
        }
        type_text(app, text);
        press_logical_key(
            app,
            bevy::input::keyboard::KeyCode::Enter,
            bevy::input::keyboard::Key::Enter,
        );
    };

    // Invalid ISO text: flagged, selection untouched.
    clear_and_type(&mut app, "2026-13-40");
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.selection.start(),
        Md3Date::new(2026, 1, 15),
        "invalid text does not move the selection"
    );
    let field_state = app
        .world()
        .get::<Md3TextFieldState>(field)
        .expect("date field state");
    assert!(
        !field_state.error_text.is_empty() || field_state.error_decoration,
        "invalid input is flagged on the field"
    );

    // Valid ISO text: selection follows, field normalizes, error clears.
    clear_and_type(&mut app, "2026-08-31");
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("picker state");
    assert_eq!(
        state.selection.start(),
        Md3Date::new(2026, 8, 31),
        "Enter commits the typed ISO date"
    );
    assert_eq!((state.visible_year, state.visible_month), (2026, 8));
    let field_state = app
        .world()
        .get::<Md3TextFieldState>(field)
        .expect("date field state");
    assert_eq!(field_state.value, "08/31/2026");
    assert!(
        field_state.error_text.is_empty(),
        "a valid commit clears the flag"
    );

    // OK reports the typed date through Md3DatePicked.
    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);
    assert_eq!(
        *picked.lock().expect("date log"),
        vec![(Md3Date::new(2026, 8, 31), None)]
    );
}

/// Smoke: `md_date_picker` spawns the picker state at the requested date.
#[test]
fn md_date_picker_wrapper_spawns_root_state() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        bevy_ui_material::components::selection::md_date_picker(
            &mut commands,
            parent,
            &theme,
            Md3Date::new(2026, 3, 5),
        )
    };
    app.update();
    let state = app
        .world()
        .entity(picker)
        .get::<Md3DatePickerState>()
        .expect("md_date_picker root state");
    assert_eq!(state.selection.start(), Md3Date::new(2026, 3, 5));
}

/// The time help headline carries the style Flutter actually
/// paints: the M3 `helpTextStyle` is a `WidgetStateTextStyle`
/// handed to a plain `Text`, where it behaves as an empty style,
/// so the ambient dialog default (`bodyMedium`: 14sp, weight 400,
/// letterSpacing 0.25) is what renders
/// (`time_picker.dart`, `widget_state.dart:738`).
#[test]
fn time_help_text_carries_m3_typography() {
    use bevy::text::{FontSize, LetterSpacing, TextFont};
    use bevy_ui_material::components::selection::Md3TimePicker;
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    app.update();
    let world = app.world();
    let mut found = None;
    let mut stack = vec![picker];
    while let Some(entity) = stack.pop() {
        if let Some(text) = world.get::<bevy::prelude::Text>(entity)
            && text.0 == "Select time"
        {
            found = Some(entity);
            break;
        }
        if let Some(children) = world.get::<bevy::ecs::hierarchy::Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    let entity = found.expect("help text");
    let spacing = world.get::<LetterSpacing>(entity).copied();
    let font = world.get::<TextFont>(entity).expect("help font");
    assert_eq!(
        spacing,
        Some(LetterSpacing::Px(0.25)),
        "help letterSpacing, got {spacing:?}"
    );
    assert_eq!(
        font.weight.0, 400,
        "help weight, got {} size {:?}",
        font.weight.0, font.font_size
    );
    assert!(
        matches!(font.font_size, FontSize::Px(px) if (px - 14.0).abs() < 1e-3),
        "help size, got {:?}",
        font.font_size
    );
}

/// Toggling the date picker to its input presentation focuses the
/// field with all text selected (Flutter's auto-select on focus).
#[test]
fn date_input_field_selects_all_on_toggle() {
    use bevy_ui_material::components::text_inputs::Md3TextFieldState;
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2024, 5, 17),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let toggle = labeled_descendant(&app, picker, "Input");
    activate(&mut app, toggle);
    app.update();
    app.update();
    app.update();
    let world = app.world();
    let mut found = None;
    let mut stack = vec![picker];
    while let Some(entity) = stack.pop() {
        if let Some(state) = world.get::<Md3TextFieldState>(entity)
            && !state.value.is_empty()
        {
            found = Some((state.value.clone(), state.selection, state.focused));
            break;
        }
        if let Some(children) = world.get::<bevy::ecs::hierarchy::Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    let (value, selection, focused) = found.expect("input field state");
    assert!(
        focused,
        "field focused after toggle (value={value:?} selection={selection:?})"
    );
    assert_eq!(
        selection,
        Some((0, value.len())),
        "all text selected after toggle (value={value:?} focused={focused})"
    );
}

/// Same probe under the parity harness theme (seed colour +
/// Android platform + standard density): the resolved tracking
/// must survive the localization merge.
#[test]
fn time_help_text_tracks_under_seed_theme() {
    use bevy::text::{LetterSpacing, TextFont};
    use bevy_ui_material::components::selection::Md3TimePicker;
    use bevy_ui_material::{
        BASELINE_SEED, Md3MaterialTapTargetSize, Md3TargetPlatform, Md3Theme, Md3VisualDensity,
    };
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = Md3Theme::default();
    theme.set_seed_color(BASELINE_SEED);
    theme.platform = Some(Md3TargetPlatform::Android);
    theme.set_visual_density(Md3VisualDensity::STANDARD);
    theme.set_material_tap_target_size(Md3MaterialTapTargetSize::Padded);
    app.world_mut().insert_resource(theme.clone());
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    app.update();
    let world = app.world();
    let mut found = None;
    let mut stack = vec![picker];
    while let Some(entity) = stack.pop() {
        if let Some(text) = world.get::<bevy::prelude::Text>(entity)
            && text.0 == "Select time"
        {
            found = Some(entity);
            break;
        }
        if let Some(children) = world.get::<bevy::ecs::hierarchy::Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    let entity = found.expect("help text");
    let spacing = world.get::<LetterSpacing>(entity).copied();
    let font = world.get::<TextFont>(entity).expect("help font");
    assert_eq!(
        spacing,
        Some(LetterSpacing::Px(0.25)),
        "seed-theme help letterSpacing, got {spacing:?} weight {}",
        font.weight.0
    );
}
