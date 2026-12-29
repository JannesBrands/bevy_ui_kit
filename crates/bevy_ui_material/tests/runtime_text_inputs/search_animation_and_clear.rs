use super::common::{
    component, find_text, press_logical_key, search_state, settle, spawn_ui, test_app, tick,
    type_text,
};

use super::{
    EPSILON, click_pointer, descendants, find_marked, observe_text_changed, press_clear_glyph,
    press_select_all, press_with_modifiers, release_clear_glyph, with_search_state,
};

use std::assert_matches;

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::InputFocus;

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
    click_pointer(&mut app, search);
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

    click_pointer(&mut app, search);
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

    click_pointer(&mut app, search);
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
    click_pointer(&mut app, search);

    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel");
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert_eq!(motion.progress(), 0.0, "a fresh open starts closed");
    assert!(motion.view_opacity() < EPSILON);
    assert!(motion.list_opacity() < EPSILON);
    assert!(component::<ThemeColorAlpha>(&app, panel).0 < EPSILON);

    // 100 ms: the surface is a third opaque (raw interval), while
    // the content intervals — which parent the route's curved
    // animation in Flutter (`search_anchor.dart:947,1108-1122`) —
    // already read the eased progress (~0.41), past the divider,
    // icons, and list intervals, so all three are fully in (the
    // header icons paint at interval × surface group fade).
    tick(&mut app, Duration::from_millis(100));
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert!((motion.progress() - 1.0 / 6.0).abs() < EPSILON);
    assert!((motion.view_opacity() - 1.0 / 3.0).abs() < EPSILON);
    assert!((motion.divider_opacity() - 1.0).abs() < EPSILON);
    assert!((motion.icons_opacity() - 1.0).abs() < EPSILON);
    assert!((motion.list_opacity() - 1.0).abs() < EPSILON);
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
    click_pointer(&mut app, quick);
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

    click_pointer(&mut app, search);
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel");

    // Anchor fade: 75 ms into the 150 ms fade the bar is at 0.5
    // opacity (Flutter's `AnimatedOpacity` defaults to a linear
    // curve, `search_anchor.dart:682-686`).
    tick(&mut app, Duration::from_millis(75));
    let anchor_alpha = component::<ThemeColorAlpha>(&app, bar).0;
    assert!(
        (anchor_alpha - 0.5).abs() < 0.02,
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

    // 150 ms into the close the controller is at 0.75. The content
    // intervals parent the route's curved animation in Flutter
    // (`_ViewContent` receives `curvedAnimation`,
    // `search_anchor.dart:947,1108-1122`), so on the way out they
    // read the flipped interval on the *eased* elapsed progress:
    // `easeInOutCubicEmphasized(0.25) ≈ 0.61` is already past the
    // icon interval's end (`2/6`), so the header icons have cleared
    // (recorded Flutter frames at 100 ms into the pop likewise show
    // no header icons). The surface curve parents the raw animation
    // (`search_anchor.dart:924-928`) and still reads 0.5.
    tick(&mut app, Duration::from_millis(150));
    let motion = component::<Md3SearchViewMotion>(&app, panel);
    assert!((motion.progress() - 0.75).abs() < EPSILON);
    assert!(
        motion.icons_opacity().abs() < EPSILON,
        "icons cleared by the eased flipped interval mid-close, got {}",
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
    // The list interval likewise reads the eased elapsed progress
    // on the way out: 0.61 is past its end (233/600), so it has
    // cleared too (the raw flipped reading was ~0.83).
    assert!(
        motion.list_opacity().abs() < EPSILON,
        "list cleared by the eased flipped interval mid-close, got {}",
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
    // (`search_anchor.dart:42`, flipped while closing): the header's
    // back and clear glyphs carry the marker here too.
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("doc")
            .clear_button(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);

    click_pointer(&mut app, search);
    // Settle the 600 ms open transition.
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(100));

    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("settled open panel");
    // The header row ahead of the divider carries the back and clear
    // glyphs (Flutter's `defaultLeading`/`defaultTrailing` icons).
    let header_icons: Vec<Entity> = descendants(&app, panel)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3SearchViewIcon>()
                .is_some()
        })
        .collect();
    assert_eq!(
        header_icons.len(),
        2,
        "back and clear glyphs are the panel's icon row"
    );
    let icon = header_icons[1];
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

    // 150 ms into the close the flipped icon interval (sampled on
    // the eased elapsed progress, ~0.61) has already cleared, and
    // the surface group fade (`search_anchor.dart:935-937`) only
    // compounds that: the header glyph is fully transparent.
    tick(&mut app, Duration::from_millis(150));
    assert!(
        component::<ThemeColorAlpha>(&app, icon).0.abs() < EPSILON,
        "icon alpha cleared by the eased flipped interval mid-close, got {}",
        component::<ThemeColorAlpha>(&app, icon).0
    );

    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(200));
    assert_matches!(find_marked::<Md3SearchViewPanel>(&app, search), None);
    // The bar's own clear glyph (back in the bar after the editor
    // restore) is fully opaque again once the view has closed.
    let bar = find_marked::<Md3SearchBarContainer>(&app, search).expect("search bar");
    let bar_icon = descendants(&app, bar)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3SearchViewIcon>()
                .is_some()
        })
        .expect("bar clear glyph");
    assert!(
        (component::<ThemeColorAlpha>(&app, bar_icon).0 - 1.0).abs() < EPSILON,
        "bar clear icon is restored once the view has closed"
    );
}
