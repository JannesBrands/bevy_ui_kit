use super::common::{
    activate, background_token, current_theme, has_text, interaction, root, test_app, text_token,
    tick,
};

use super::{click_pointer, descendants, labeled_descendant, observe_activate};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use std::assert_matches;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::prelude::Node;

use bevy::ui::Val;

use bevy_ui_material::components::selection::{
    Md3DateChanged, Md3DatePicker, Md3DatePickerMode, Md3DatePickerSelection, Md3DatePickerState,
    Md3PickerCancelled,
};

use bevy_ui_material::core::a11y::Md3A11yMeta;

use bevy_ui_material::core::events::{Md3Date, Md3DatePicked};

use bevy_ui_material::core::states::Md3Disabled;

use bevy_ui_material::foundations::color::SemanticToken;

/// Observes `Md3DatePicked` and records start/end pairs.
fn observe_date_picked(
    app: &mut App,
    entity: Entity,
) -> Arc<Mutex<Vec<(Md3Date, Option<Md3Date>)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3DatePicked>| {
            sink.lock()
                .expect("date log")
                .push((event.start, event.end));
        });
    events
}

/// Observes `Md3DateChanged` and records start/end pairs.
fn observe_date_changed(
    app: &mut App,
    entity: Entity,
) -> Arc<Mutex<Vec<(Md3Date, Option<Md3Date>)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3DateChanged>| {
            sink.lock()
                .expect("date change log")
                .push((event.start, event.end));
        });
    events
}

/// Counts descendants of `root` whose themed background is `token`.
fn background_token_count(app: &App, root: Entity, token: SemanticToken) -> usize {
    descendants(app, root)
        .into_iter()
        .filter(|entity| background_token(app, *entity) == Some(token))
        .count()
}

#[test]
fn date_picker_day_selection_repaints_and_confirms() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        // Modal so the OK confirmation below has an action row
        // (WP-10: docked pickers spawn no Cancel/OK).
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 1, 1),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // The calendar spawns one button per in-month day and one blank node per
    // adjacent-month cell (`pickers.rs`).
    assert!(has_text(&app, picker, "31"), "January has 31 day buttons");
    assert!(has_text(&app, picker, "January 2026"));

    let first = labeled_descendant(&app, picker, "Thursday, Jan 1, 2026");
    let fifteenth = labeled_descendant(&app, picker, "Thursday, Jan 15, 2026");
    // Selected day: primary background and on-primary label; unselected days
    // stay on surface (`calendar_date_picker.dart` day roles).
    assert_eq!(background_token(&app, first), Some(SemanticToken::Primary));
    assert_eq!(text_token(&app, first), Some(SemanticToken::OnPrimary));
    assert_eq!(background_token(&app, fifteenth), None);
    assert_eq!(text_token(&app, fifteenth), Some(SemanticToken::OnSurface));

    // A real click moves the selection and repaints both day cells.
    let picked = observe_date_picked(&mut app, picker);
    let activations = observe_activate(&mut app, fifteenth);
    click_pointer(&mut app, fifteenth);
    assert_eq!(activations.load(Ordering::SeqCst), 1);
    assert!(
        picked.lock().expect("date log").is_empty(),
        "selecting a day does not confirm the picker"
    );
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("date picker state");
    assert_eq!(state.selection.start(), Md3Date::new(2026, 1, 15));
    assert_eq!(background_token(&app, first), None);
    assert_eq!(text_token(&app, first), Some(SemanticToken::OnSurface));
    assert_eq!(
        background_token(&app, fifteenth),
        Some(SemanticToken::Primary)
    );
    assert_eq!(text_token(&app, fifteenth), Some(SemanticToken::OnPrimary));
    assert!(interaction(&app, fifteenth).selected);
    assert!(!interaction(&app, first).selected);

    // `OK` confirms the pending selection through `Md3DatePicked`.
    let ok = labeled_descendant(&app, picker, "OK");
    activate(&mut app, ok);
    let log = picked.lock().expect("date log").clone();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].0, Md3Date::new(2026, 1, 15));
    assert_eq!(log[0].1, None);

    // Mutating the state after spawn repaints the calendar (the frame system
    // diffs `Changed<Md3DatePickerState>`).
    let _ = app
        .world_mut()
        .get_mut::<Md3DatePickerState>(picker)
        .expect("date picker state")
        .select(Md3Date::new(2026, 1, 20));
    app.update();
    let twentieth = labeled_descendant(&app, picker, "Tuesday, Jan 20, 2026");
    assert_eq!(
        background_token(&app, twentieth),
        Some(SemanticToken::Primary)
    );
    assert_eq!(text_token(&app, twentieth), Some(SemanticToken::OnPrimary));
    assert_eq!(background_token(&app, fifteenth), None);
}

/// Parity scenario `date_picker_click_day`: the docked calendar starts on
/// 2026-06-15 and clicking day 20 fires `CalendarDatePicker.onDateChanged`
/// with the new date. The crate reports the pending change through
/// `Md3DateChanged` immediately, while `Md3DatePicked` stays reserved for
/// the `OK` confirmation.
#[test]
fn date_picker_day_click_emits_date_changed_with_new_date() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 6, 15),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let changed = observe_date_changed(&mut app, picker);
    let picked = observe_date_picked(&mut app, picker);

    let twentieth = labeled_descendant(&app, picker, "Saturday, Jun 20, 2026");
    click_pointer(&mut app, twentieth);

    let log = changed.lock().expect("date change log").clone();
    assert_eq!(
        log,
        vec![(Md3Date::new(2026, 6, 20), None)],
        "day click reports the new date through Md3DateChanged"
    );
    assert!(
        picked.lock().expect("date log").is_empty(),
        "a day click alone does not confirm the picker"
    );
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("date picker state");
    assert_eq!(state.selection.start(), Md3Date::new(2026, 6, 20));

    // Re-clicking the selected day changes nothing and emits nothing.
    click_pointer(&mut app, twentieth);
    assert_eq!(changed.lock().expect("date change log").len(), 1);
}

/// The 52 dp header exposes the M3 month chevrons and paging rebuilds the grid.
#[test]
fn date_picker_month_arrows_page_the_calendar() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 6, 15),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // The month row is 52 dp tall and keeps the title, year caret, and both
    // chevrons (`calendar_date_picker.dart` `_subHeaderHeight`); WP-10
    // wraps it in the header block (help/headline rows for modal modes).
    let header = descendants(&app, picker)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.height == Val::Px(52.0))
        })
        .expect("52 dp calendar header");
    assert_eq!(
        app.world()
            .get::<Node>(header)
            .expect("header node")
            .flex_direction,
        bevy::ui::FlexDirection::Row
    );
    assert!(has_text(&app, header, "June 2026"));
    assert!(has_text(&app, header, "\u{E5C5}"), "year-toggle caret");
    assert!(has_text(&app, header, "\u{E5CB}"), "previous-month chevron");
    assert!(has_text(&app, header, "\u{E5CC}"), "next-month chevron");

    // A click on the next chevron advances the page and rebuilds all 42 cells.
    let next = labeled_descendant(&app, picker, "Next month");
    click_pointer(&mut app, next);
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3DatePickerState>(picker)
            .expect("date picker state")
            .visible_month,
        7
    );
    assert!(has_text(&app, picker, "July 2026"));
    let july_fifteenth = labeled_descendant(&app, picker, "Wednesday, Jul 15, 2026");
    assert_eq!(
        app.world()
            .get::<Md3DatePickerState>(picker)
            .expect("date picker state")
            .selection
            .start(),
        Md3Date::new(2026, 6, 15),
        "paging keeps the selected date"
    );
    assert_eq!(
        background_token(&app, july_fifteenth),
        None,
        "July 15 is not the selected June date"
    );
    // The outgoing June page slides out over 200 ms beside July
    // (Flutter's PageView); once the slide lands its cells are gone.
    tick(&mut app, Duration::from_millis(250));
    assert!(
        descendants(&app, picker).into_iter().all(|entity| {
            app.world()
                .get::<Md3A11yMeta>(entity)
                .and_then(|meta| meta.label.as_deref())
                != Some("Monday, Jun 15, 2026")
        }),
        "June cells are gone after paging"
    );

    // The previous chevron returns to June.
    let previous = labeled_descendant(&app, picker, "Previous month");
    click_pointer(&mut app, previous);
    app.update();
    assert!(has_text(&app, picker, "June 2026"));
    let june_fifteenth = labeled_descendant(&app, picker, "Monday, Jun 15, 2026");
    assert_eq!(
        background_token(&app, june_fifteenth),
        Some(SemanticToken::Primary)
    );

    // A programmatic `show_month` goes through the same rebuild path, so the
    // day labels and enabled states follow the visible page.
    let _ = app
        .world_mut()
        .get_mut::<Md3DatePickerState>(picker)
        .expect("date picker state")
        .show_month(2026, 2);
    app.update();
    app.update();
    assert!(has_text(&app, picker, "February 2026"));
    let _ = labeled_descendant(&app, picker, "Sunday, Feb 1, 2026");
    // The June page slides out over 200 ms beside February; once
    // the slide lands the stale June cells are gone.
    tick(&mut app, Duration::from_millis(250));
    assert!(
        descendants(&app, picker).into_iter().all(|entity| {
            app.world()
                .get::<Md3A11yMeta>(entity)
                .and_then(|meta| meta.label.as_deref())
                != Some("Monday, Jun 15, 2026")
        }),
        "the stale June grid is replaced"
    );
}

// ---------------------------------------------------------------------------
// Date picker range band and cancel
// ---------------------------------------------------------------------------

/// A range picker completes its band on the second click and repaints the
/// `secondaryContainer` strip between the two `primary` endpoints, like
/// Flutter's `_HighlightPainterStyle.highlightAll` (`date_picker.dart:2903`).
#[test]
fn date_picker_range_clicks_fill_the_secondary_container_band() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 3, 10),
            None,
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Only a start exists, so the calendar paints no strip yet.
    assert_eq!(
        background_token_count(&app, picker, SemanticToken::SecondaryContainer),
        0
    );
    let start = labeled_descendant(&app, picker, "Tuesday, Mar 10, 2026");
    assert_eq!(background_token(&app, start), Some(SemanticToken::Primary));

    // The second click completes 10..20 and paints days 11..19.
    let end = labeled_descendant(&app, picker, "Friday, Mar 20, 2026");
    let picked = observe_date_picked(&mut app, picker);
    click_pointer(&mut app, end);
    assert_eq!(
        app.world()
            .get::<Md3DatePickerState>(picker)
            .expect("date picker state")
            .selection,
        Md3DatePickerSelection::Range(Md3Date::new(2026, 3, 10), Some(Md3Date::new(2026, 3, 20)))
    );
    assert_eq!(background_token(&app, start), Some(SemanticToken::Primary));
    assert_eq!(background_token(&app, end), Some(SemanticToken::Primary));
    assert_eq!(
        background_token_count(&app, picker, SemanticToken::Primary),
        2,
        "only the endpoints keep the primary circle"
    );
    assert_eq!(
        background_token_count(&app, picker, SemanticToken::SecondaryContainer),
        9,
        "March 11..19 form the secondaryContainer band"
    );
    let interior = labeled_descendant(&app, picker, "Sunday, Mar 15, 2026");
    assert_eq!(
        background_token(&app, interior),
        None,
        "the band lives on the full-width tile, not on the day circle"
    );
    assert_eq!(
        text_token(&app, interior),
        Some(SemanticToken::OnSecondaryContainer)
    );
    assert!(
        picked.lock().expect("date log").is_empty(),
        "completing a range does not confirm it"
    );

    // `OK` reports the range through `Md3DatePicked`.
    let ok = labeled_descendant(&app, picker, "OK");
    click_pointer(&mut app, ok);
    assert_eq!(
        *picked.lock().expect("date log"),
        vec![(Md3Date::new(2026, 3, 10), Some(Md3Date::new(2026, 3, 20)))]
    );

    // A third click starts a new range; the strip disappears immediately.
    let new_start = labeled_descendant(&app, picker, "Thursday, Mar 5, 2026");
    click_pointer(&mut app, new_start);
    assert_eq!(
        app.world()
            .get::<Md3DatePickerState>(picker)
            .expect("date picker state")
            .selection,
        Md3DatePickerSelection::Range(Md3Date::new(2026, 3, 5), None)
    );
    assert_eq!(
        background_token_count(&app, picker, SemanticToken::SecondaryContainer),
        0
    );
    assert_eq!(
        background_token(&app, new_start),
        Some(SemanticToken::Primary)
    );
}

/// Every rendered day is an independent click target in a single-date picker.
#[test]
fn date_picker_every_day_click_selects_that_day() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 1, 1),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for (day, weekday_name) in [(1_u8, "Thursday"), (15, "Thursday"), (31, "Saturday")] {
        let label = format!("{weekday_name}, Jan {day}, 2026"); // three-part semantics label (WP-9)
        let cell = labeled_descendant(&app, picker, &label);
        click_pointer(&mut app, cell);
        let state = app
            .world()
            .get::<Md3DatePickerState>(picker)
            .expect("date picker state");
        assert_eq!(
            state.selection.start(),
            Md3Date::new(2026, 1, day),
            "clicking {label} selects it"
        );
        assert_eq!(background_token(&app, cell), Some(SemanticToken::Primary));
        assert_eq!(text_token(&app, cell), Some(SemanticToken::OnPrimary));
    }

    // Days outside the constraints are disabled and ignore clicks.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DatePickerState>(picker)
            .expect("date picker state");
        state.min_date = Some(Md3Date::new(2026, 1, 10));
    }
    app.update();
    let blocked = labeled_descendant(&app, picker, "Monday, Jan 5, 2026");
    assert_matches!(app.world().entity(blocked).get::<Md3Disabled>(), Some(_));
    click_pointer(&mut app, blocked);
    assert_eq!(
        app.world()
            .get::<Md3DatePickerState>(picker)
            .expect("date picker state")
            .selection
            .start(),
        Md3Date::new(2026, 1, 31),
        "a disabled day does not change the selection"
    );
}

/// Cancel restores the committed day *and* the committed calendar page, then
/// reports `Md3PickerCancelled` (`DatePickerDialog` cancel semantics).
#[test]
fn date_picker_cancel_restores_the_month_and_rebuilds_the_grid() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 1, 15),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let cancelled = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&cancelled);
    app.world_mut()
        .entity_mut(picker)
        .observe(move |_: On<Md3PickerCancelled>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });

    // Page to February and pick a day there.
    let next = labeled_descendant(&app, picker, "Next month");
    click_pointer(&mut app, next);
    assert!(has_text(&app, picker, "February 2026"));
    let february = labeled_descendant(&app, picker, "Tuesday, Feb 3, 2026");
    click_pointer(&mut app, february);
    assert_eq!(
        app.world()
            .get::<Md3DatePickerState>(picker)
            .expect("date picker state")
            .selection
            .start(),
        Md3Date::new(2026, 2, 3)
    );

    // Cancel snaps the picker back to January 15 and rebuilds the grid.
    let cancel = labeled_descendant(&app, picker, "Cancel");
    click_pointer(&mut app, cancel);
    let state = app
        .world()
        .get::<Md3DatePickerState>(picker)
        .expect("date picker state")
        .clone();
    assert_eq!(state.selection.start(), Md3Date::new(2026, 1, 15));
    assert_eq!((state.visible_year, state.visible_month), (2026, 1));
    assert!(has_text(&app, picker, "January 2026"));
    let _ = labeled_descendant(&app, picker, "Thursday, Jan 15, 2026");
    // The February page slides out over 200 ms after the cancel
    // restores January; once it lands its cells are gone.
    tick(&mut app, Duration::from_millis(250));
    assert!(
        descendants(&app, picker).into_iter().all(|entity| {
            app.world()
                .get::<Md3A11yMeta>(entity)
                .and_then(|meta| meta.label.as_deref())
                != Some("Tuesday, Feb 3, 2026")
        }),
        "the February cells are gone after cancel"
    );
    assert_eq!(cancelled.load(Ordering::SeqCst), 1);

    // OK confirms a fresh click through `Md3DatePicked`.
    let picked = observe_date_picked(&mut app, picker);
    let twentieth = labeled_descendant(&app, picker, "Tuesday, Jan 20, 2026");
    click_pointer(&mut app, twentieth);
    let ok = labeled_descendant(&app, picker, "OK");
    click_pointer(&mut app, ok);
    assert_eq!(
        *picked.lock().expect("date log"),
        vec![(Md3Date::new(2026, 1, 20), None)]
    );
}

// ---------------------------------------------------------------------------
// Time picker
// ---------------------------------------------------------------------------
