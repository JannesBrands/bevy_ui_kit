use super::common::{
    component, find_text, press_logical_key, search_state, settle, spawn_ui, test_app, tick,
    type_text,
};

use super::{
    EPSILON, click_pointer, descendants, find_marked, focus, observe_text_changed,
    press_clear_glyph, press_select_all, press_with_modifiers, release_clear_glyph,
    with_search_state,
};

use std::assert_matches;

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};

use bevy::prelude::Visibility;

use bevy_ui_material::components::text_inputs::{
    Md3NativeTextInput, Md3Search, Md3SearchBarContainer, Md3SearchClearButton, Md3SearchItem,
    Md3SearchViewIcon, Md3SearchViewMotion, Md3SearchViewPanel,
};

use bevy_ui_material::Md3Theme;
use bevy_ui_material::foundations::theme::ThemeColorAlpha;

/// The search bar supports the same selection contract as a Flutter
/// `TextField`: `Shift+Arrow` extends, `Ctrl+A` selects all, and typing over a
/// selection replaces it.
///
/// Sources: `SearchBar` embeds a `TextField` (`search_anchor.dart:1780-1810`),
/// so it inherits `EditableText`'s `TextSelection` handling.
#[test]
fn search_shift_selection_and_select_all_replace_the_query() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("foo bar")
            .suggestions([Md3SearchItem::new("foo")])
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, search, FocusCause::Pressed);
    assert!(search_state(&app, search).expanded);

    let changes = observe_text_changed(&mut app, search);
    press_logical_key(&mut app, KeyCode::End, Key::End);
    press_with_modifiers(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        &[KeyCode::ShiftLeft],
    );
    assert_eq!(search_state(&app, search).selection, Some((6, 7)));
    assert_eq!(search_state(&app, search).selected_text(), Some("r"));

    press_select_all(&mut app);
    assert_eq!(search_state(&app, search).selection, Some((0, 7)));
    assert_eq!(search_state(&app, search).selected_text(), Some("foo bar"));

    type_text(&mut app, "q");
    let state = search_state(&app, search);
    assert_eq!(state.query, "q", "typing replaces the selection");
    assert_eq!(state.selection, None);
    assert_eq!(state.cursor, 1);
    assert_eq!(
        *changes.lock().expect("text log"),
        vec!["q"],
        "only the replacement emits a change"
    );
}

/// The search bar's opt-in clear action empties the query, keeps focus, and
/// leaves the suggestion view open.
#[test]
fn search_clear_button_clears_the_query_and_keeps_the_view_open() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("docu")
            .clear_button(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let button = find_marked::<Md3SearchClearButton>(&app, search).expect("clear action");
    assert_eq!(component::<Visibility>(&app, button), Visibility::Hidden);

    focus(&mut app, search, FocusCause::Pressed);
    tick(&mut app, Duration::ZERO);
    assert!(search_state(&app, search).expanded);
    assert_eq!(component::<Visibility>(&app, button), Visibility::Inherited);

    let changed = observe_text_changed(&mut app, search);
    click_pointer(&mut app, button);
    tick(&mut app, Duration::ZERO);
    let state = search_state(&app, search);
    assert_eq!(state.query, "");
    assert!(state.focused, "clearing keeps the bar focused");
    assert!(state.expanded, "clearing keeps the suggestions open");
    assert_eq!(*changed.lock().expect("text log"), vec![String::new()]);
    assert_eq!(component::<Visibility>(&app, button), Visibility::Hidden);
    assert_matches!(find_text(&app, search, "Documents"), Some(_));
}

/// The search bar's clear press behaves the same way: focus landing on the
/// button mid-press must neither blur the bar (which would close the view
/// and hide the action before the release) nor lose the click.
#[test]
fn search_clear_button_survives_the_pointer_focus_steal_of_its_own_press() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("card")
            .clear_button(true)
            .suggestions([Md3SearchItem::new("Card")])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let button = find_marked::<Md3SearchClearButton>(&app, search).expect("clear action");
    // WP-9: the clear glyph is the Material Symbols Close glyph.
    let glyph = find_text(&app, search, "\u{E5CD}").expect("clear glyph");
    let native = find_marked::<Md3NativeTextInput>(&app, search).expect("native editor");

    focus(&mut app, search, FocusCause::Pressed);
    assert!(search_state(&app, search).expanded);
    assert_eq!(component::<Visibility>(&app, button), Visibility::Inherited);

    let changed = observe_text_changed(&mut app, search);
    press_clear_glyph(&mut app, glyph, button);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(button));
    let mid_press = search_state(&app, search);
    assert!(mid_press.focused, "pressing clear keeps the bar focused");
    assert!(mid_press.expanded, "pressing clear keeps the view open");
    assert_eq!(
        component::<Visibility>(&app, button),
        Visibility::Inherited,
        "a pressed clear button must not hide before the release"
    );

    release_clear_glyph(&mut app, glyph);
    tick(&mut app, Duration::ZERO);
    let state = search_state(&app, search);
    assert_eq!(state.query, "");
    assert_eq!(*changed.lock().expect("text log"), vec![String::new()]);
    assert!(state.focused, "clearing keeps the bar focused");
    assert!(state.expanded, "clearing keeps the suggestions open");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(native),
        "focus returns to the native editor, not the hidden button"
    );
    assert_eq!(component::<Visibility>(&app, button), Visibility::Hidden);
}

/// The search view grows and fades in over `_kOpenViewDuration` (600 ms) with
/// the staggered Flutter intervals, plays the reverse transition on close, and
/// resolves immediately under Reduced Motion.
///
/// Sources: `search_anchor.dart:38-48` (`_kOpenViewDuration`,
/// `_kViewFadeOnInterval`, `_kViewDividerFadeOnInterval`,
/// `_kViewListFadeOnInterval`) and the `easeInOutCubicEmphasized` rect tween in
/// `_SearchViewRoute.buildPage`.
#[test]
fn search_view_open_and_close_animate_with_staggered_fades() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .suggestions([
                Md3SearchItem::new("Documents").with_group("Files"),
                Md3SearchItem::new("Downloads").with_group("Files"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), None);

    // Focusing the bar is SearchAnchor's `openView`: the panel is spawned by
    // `sync_search_view_system` and starts at progress zero.
    focus(&mut app, search, FocusCause::Pressed);

    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel");
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert_eq!(motion.progress(), 0.0, "a fresh open starts closed");
    assert!(motion.view_opacity() < EPSILON);
    assert!(motion.list_opacity() < EPSILON);
    assert!(component::<ThemeColorAlpha>(&app, panel).0 < EPSILON);

    // 100 ms: the surface is a third opaque, the divider and headings are in.
    tick(&mut app, Duration::from_millis(100));
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert!((motion.progress() - 1.0 / 6.0).abs() < EPSILON);
    assert!((motion.view_opacity() - 1.0 / 3.0).abs() < EPSILON);
    assert!((motion.divider_opacity() - 1.0).abs() < EPSILON);
    assert!(motion.list_opacity() < EPSILON);
    assert!((component::<ThemeColorAlpha>(&app, panel).0 - 1.0 / 3.0).abs() < EPSILON);

    // 250 ms: the list fade (`133..233 ms`) has completed.
    tick(&mut app, Duration::from_millis(150));
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert!((motion.list_opacity() - 1.0).abs() < EPSILON);

    // 600 ms: the transition is complete.
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(100));
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert!((motion.progress() - 1.0).abs() < EPSILON);

    // Closing reverses the same transition and despawns at zero.
    with_search_state(&mut app, search, |state| {
        let _ = state.set_expanded(false);
    });
    tick(&mut app, Duration::ZERO);
    assert!(component::<Md3SearchViewMotion>(&app, panel).is_closing());
    tick(&mut app, Duration::from_millis(250));
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), Some(_));
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), None);

    // Reduced Motion opens straight in the end state.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    let quick = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .suggestions([Md3SearchItem::new("Card")])
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, quick, FocusCause::Pressed);
    let panel = find_marked::<Md3SearchViewPanel>(&app, quick).expect("panel");
    assert!((component::<Md3SearchViewMotion>(&app, panel).progress() - 1.0).abs() < EPSILON);
    assert!((component::<ThemeColorAlpha>(&app, panel).0 - 1.0).abs() < EPSILON);
}

/// The search view closing transition samples the flipped intervals: at
/// controller progress 0.75 closing, the icons are half faded (forward
/// playback would still be at 1.0), and the anchor bar fades out over
/// 150 ms on open and back in on close.
///
/// Sources: `reverseCurve: FlippedCurve` per fade element and the 150 ms
/// anchor fade (`search_anchor.dart:40, 817, 1014`).
#[test]
fn search_closing_uses_flipped_intervals_and_anchor_fade() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);
    let bar = find_marked::<Md3SearchBarContainer>(&app, search).expect("search bar");

    focus(&mut app, search, FocusCause::Pressed);
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel");

    // Anchor fade: 75 ms into the 150 ms fade the bar is at
    // `1 - fastOutSlowIn(0.5) ≈ 0.225` opacity.
    tick(&mut app, Duration::from_millis(75));
    let anchor_alpha = component::<ThemeColorAlpha>(&app, bar).0;
    assert!(
        (anchor_alpha - 0.225).abs() < 0.02,
        "anchor bar mid-fade on open, got {anchor_alpha}"
    );
    tick(&mut app, Duration::from_millis(75));
    assert!(
        component::<ThemeColorAlpha>(&app, bar).0.abs() < 0.01,
        "anchor bar faded out after 150 ms"
    );

    // Settle the 600 ms open, then close.
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(200));
    assert!((component::<Md3SearchViewMotion>(&app, panel).progress() - 1.0).abs() < EPSILON);
    with_search_state(&mut app, search, |state| {
        let _ = state.set_expanded(false);
    });
    tick(&mut app, Duration::ZERO);
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert!(motion.is_closing());
    assert!(
        (motion.icons_opacity() - 1.0).abs() < EPSILON,
        "icons still fully visible at the start of the close"
    );

    // 150 ms into the close the controller is at 0.75; the flipped icon
    // interval reads `1 - interval(0.25, 1/6, 2/6) = 0.5`.
    tick(&mut app, Duration::from_millis(150));
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert!((motion.progress() - 0.75).abs() < EPSILON);
    assert!(
        (motion.icons_opacity() - 0.5).abs() < 0.01,
        "flipped icon interval mid-close, got {}",
        motion.icons_opacity()
    );
    assert!(
        (motion.view_opacity() - 0.5).abs() < 0.01,
        "flipped surface interval mid-close, got {}",
        motion.view_opacity()
    );
    assert!(
        (component::<ThemeColorAlpha>(&app, panel).0 - 0.5).abs() < 0.01,
        "the panel alpha follows the flipped surface interval"
    );
    assert!(
        (motion.list_opacity() - 0.83).abs() < 0.03,
        "flipped list interval mid-close, got {}",
        motion.list_opacity()
    );

    // The remaining 450 ms despawns the panel and restores the anchor bar.
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(200));
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), None);
    assert!(
        (component::<ThemeColorAlpha>(&app, bar).0 - 1.0).abs() < EPSILON,
        "anchor bar faded back in after the close"
    );
}

/// The search view header icons exist as built-in 24 dp nodes and fade on
/// the flipped `_kViewIconsFadeOnInterval` while the view closes.
///
/// Sources: `_kViewIconsFadeOnInterval` (`search_anchor.dart:42`), the
/// view's `defaultLeading` back button and `defaultTrailing` close button
/// (`search_anchor.dart:1042-1060`), and the flipped reverse curve
/// (`search_anchor.dart:1007-1012`).
#[test]
fn search_view_clear_icon_fades_on_flipped_interval() {
    // Flutter fades the view bar's icons on `_kViewIconsFadeOnInterval`
    // (`search_anchor.dart:42`, flipped while closing). In this crate's
    // merged bar+panel model the trailing clear glyph carries the marker;
    // the suggestion panel itself has no icon row (it starts with the
    // heading/list, exactly like the Flutter gallery composition).
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("doc")
            .clear_button(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);

    focus(&mut app, search, FocusCause::Pressed);
    // Settle the 600 ms open transition.
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(100));

    let icons: Vec<Entity> = descendants(&app, search)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3SearchViewIcon>()
                .is_some()
        })
        .collect();
    assert_eq!(
        icons.len(),
        1,
        "only the bar's trailing clear glyph carries the icon marker"
    );
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("settled open panel");
    assert!(
        !descendants(&app, panel).iter().any(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3SearchViewIcon>()
                .is_some()
        }),
        "the suggestion panel carries no icon row"
    );
    let icon = icons[0];
    assert!(
        (component::<ThemeColorAlpha>(&app, icon).0 - 1.0).abs() < EPSILON,
        "settled open clear icon is fully opaque"
    );

    with_search_state(&mut app, search, |state| {
        let _ = state.set_expanded(false);
    });
    tick(&mut app, Duration::ZERO);
    assert!(
        (component::<ThemeColorAlpha>(&app, icon).0 - 1.0).abs() < EPSILON,
        "icon still fully visible at the start of the close"
    );

    // 150 ms into the close the flipped icon interval reads 0.5.
    tick(&mut app, Duration::from_millis(150));
    assert!(
        (component::<ThemeColorAlpha>(&app, icon).0 - 0.5).abs() < 0.01,
        "icon alpha follows the flipped interval mid-close, got {}",
        component::<ThemeColorAlpha>(&app, icon).0
    );

    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(200));
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), None);
    assert!(
        (component::<ThemeColorAlpha>(&app, icon).0 - 1.0).abs() < EPSILON,
        "bar clear icon is restored once the view has closed"
    );
}
