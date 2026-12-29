//! WP-30-1 theme-foundations regression tests (MAT-23, MAT-24,
//! MAT-04-Rest, MAT-25, MAT-26, MAT-27).
//!
//! Covers `ThemeData.fontFamily` overriding the default aggregate
//! (`theme_data.dart:505-525`), runtime `TextColor` updates with sync
//! ownership (`material/theme.dart:136-153`), dark-mode
//! `primarySurfaceColor` selection (`theme_data.dart:446-466`),
//! disabled/state/ancestor mouse-cursor resolution
//! (`widget_state.dart:375-449`), the production `scrolledUnder`
//! app-bar writer (`material/app_bar.dart:534-535,824-882,916-953`),
//! and line-height multiplier inheritance (`painting/text_style.dart:
//! 133-134,1022,1035-1037,1084-1112`).

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::too_many_lines,
    clippy::unwrap_used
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
use common::{spawn_ui, test_app};

use bevy::app::{App, Update};
use bevy::asset::Assets;
use bevy::color::Color;
use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Font, MinimalPlugins, Node, Window};
use bevy::text::{FontSize, FontSource, LetterSpacing, LineHeight, TextColor, TextFont};
use bevy::ui::{BackgroundColor, InteractionDisabled, ScrollPosition};
use bevy::window::{CursorIcon, SystemCursorIcon};
use bevy_ui_foundation::MouseCursor;

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarState, Md3AppBarVariant, Md3SliverLinkOptions,
};
use bevy_ui_material::core::assets::{Md3FontFamily, Md3FontRegistry};
use bevy_ui_material::core::interaction::{Md3InteractionState, Md3MouseCursor, Md3ScrolledUnder};
use bevy_ui_material::foundations::elevation::ThemeElevation;
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::foundations::text_theme::{PartialTypeStyle, ThemeTypographyPatch};
use bevy_ui_material::foundations::theme::{ThemeBackgroundColor, ThemeMode};
use bevy_ui_material::foundations::theme_transition::Md3TransitionalTheme;
use bevy_ui_material::foundations::typography::{
    Md3AppliedTextColor, Md3TextColorExplicit, ThemeTypography, TypeScaleToken,
};
use bevy_ui_material::{
    Md3AppBarThemeData, Md3TextTheme, SemanticToken, ThemeScope, sync_theme_typography_system,
};

fn text_node(app: &mut App) -> bevy::ecs::entity::Entity {
    app.world_mut()
        .spawn((
            TextFont {
                font_size: FontSize::Px(1.0),
                ..Default::default()
            },
            LetterSpacing::default(),
            LineHeight::RelativeToFont(1.0),
            TextColor(Color::WHITE),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id()
}

#[test]
fn theme_font_family_overrides_default_aggregate_in_sync() {
    // WP-30-1/MAT-23: with `typography: None` the synthesized default
    // aggregate carries the platform family (Roboto); ThemeData.fontFamily
    // must override it before the host merge so the sync never prefers
    // Roboto over the host's registered family.
    let mut fonts = Assets::<Font>::default();
    let roboto = fonts.add(Font::from_bytes(Vec::new()));
    let noto = fonts.add(Font::from_bytes(Vec::new()));
    let inter = fonts.add(Font::from_bytes(Vec::new()));
    let roboto_family = Md3FontFamily::new()
        .with_family_name("Roboto")
        .with_regular(roboto.clone());
    let registry = Md3FontRegistry::new()
        .with_plain(roboto_family.clone())
        .with_brand(roboto_family)
        .with_named_family(
            Md3FontFamily::new()
                .with_family_name("Noto Sans")
                .with_regular(noto.clone()),
        )
        .with_named_family(
            Md3FontFamily::new()
                .with_family_name("Inter")
                .with_regular(inter.clone()),
        );
    let theme = Md3Theme::default()
        .with_mode(ThemeMode::Light)
        .with_font_family("Inter")
        .with_font_family_fallback(vec!["Noto Sans".to_owned()]);

    let effective = theme.effective_text_theme().unwrap_or_default();
    let body = effective
        .slot(TypeScaleToken::BodyMedium)
        .cloned()
        .unwrap_or_default();
    assert_eq!(body.font_family.as_deref(), Some("Inter"));
    assert_eq!(body.font_family_fallback, vec!["Noto Sans".to_owned()]);

    let primary = theme.effective_primary_text_theme().unwrap_or_default();
    let primary_body = primary
        .slot(TypeScaleToken::BodyMedium)
        .cloned()
        .unwrap_or_default();
    assert_eq!(primary_body.font_family.as_deref(), Some("Inter"));
    assert_eq!(
        primary_body.font_family_fallback,
        vec!["Noto Sans".to_owned()]
    );

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(theme);
    app.insert_resource(registry);
    app.add_systems(Update, sync_theme_typography_system);
    let node = text_node(&mut app);
    let host_family_patch = app
        .world_mut()
        .spawn((
            ThemeTypographyPatch::new(PartialTypeStyle::new().with_font_family("Noto Sans")),
            TextFont::default(),
            LetterSpacing::default(),
            LineHeight::RelativeToFont(1.0),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id();
    app.update();

    assert_eq!(
        app.world()
            .get::<TextFont>(node)
            .map(|font| font.font.clone()),
        Some(FontSource::Handle(inter)),
        "theme fontFamily resolves before the platform Roboto family"
    );
    assert_ne!(
        app.world()
            .get::<TextFont>(node)
            .map(|font| font.font.clone()),
        Some(FontSource::Handle(roboto))
    );
    assert_eq!(
        app.world()
            .get::<TextFont>(host_family_patch)
            .map(|font| font.font.clone()),
        Some(FontSource::Handle(noto)),
        "explicit host slot/host patch family still wins over ThemeData.fontFamily"
    );
}

#[test]
fn text_color_follows_theme_changes_with_sync_ownership() {
    // WP-30-1/MAT-24: the typography sync writes the slot colour once and
    // records ownership; a later Light -> Dark switch (global theme,
    // ThemeScope, transitional theme) must rewrite `TextColor`.
    let light = Md3Theme::default().with_mode(ThemeMode::Light);
    let dark = Md3Theme::default().with_mode(ThemeMode::Dark);
    let light_on_surface = light.color_scheme().on_surface;
    let dark_on_surface = dark.color_scheme().on_surface;
    assert_ne!(light_on_surface, dark_on_surface);

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(light.clone());
    app.add_systems(Update, sync_theme_typography_system);
    let node = text_node(&mut app);
    app.update();
    assert_eq!(
        app.world().get::<TextColor>(node).map(|color| color.0),
        Some(light_on_surface)
    );
    assert_eq!(
        app.world().get::<Md3AppliedTextColor>(node).copied(),
        Some(Md3AppliedTextColor(light_on_surface)),
        "first sync marks the written colour as sync-owned"
    );

    app.insert_resource(dark.clone());
    app.update();
    assert_eq!(
        app.world().get::<TextColor>(node).map(|color| color.0),
        Some(dark_on_surface),
        "Light -> Dark rewrites the sync-owned TextColor"
    );
    assert_eq!(
        app.world().get::<Md3AppliedTextColor>(node).copied(),
        Some(Md3AppliedTextColor(dark_on_surface))
    );

    // ThemeScope: a light-scoped subtree follows its own onSurface while
    // the global theme is dark, then follows the scope replacement.
    let scope = app.world_mut().spawn(ThemeScope::new(light.clone())).id();
    let scoped = text_node(&mut app);
    app.world_mut().entity_mut(scoped).insert(ChildOf(scope));
    app.update();
    assert_eq!(
        app.world().get::<TextColor>(scoped).map(|color| color.0),
        Some(light_on_surface),
        "ThemeScope behaviour overrides the global dark slot colour"
    );
    app.world_mut()
        .entity_mut(scope)
        .insert(ThemeScope::new(dark));
    app.update();
    assert_eq!(
        app.world().get::<TextColor>(scoped).map(|color| color.0),
        Some(dark_on_surface)
    );

    // Transitional theme (AnimatedTheme blend) outranks the global theme
    // and clearing it restores the global one.
    app.world_mut().entity_mut(scoped).remove::<ChildOf>();
    app.world_mut().entity_mut(scope).remove::<ThemeScope>();
    app.insert_resource(Md3TransitionalTheme::new(light));
    app.update();
    assert_eq!(
        app.world().get::<TextColor>(node).map(|color| color.0),
        Some(light_on_surface),
        "transitional theme colour reaches the synced TextColor"
    );
    app.world_mut()
        .resource_mut::<Md3TransitionalTheme>()
        .clear();
    app.update();
    assert_eq!(
        app.world().get::<TextColor>(node).map(|color| color.0),
        Some(dark_on_surface)
    );

    // Explicit non-white host colours stay protected; a deliberately
    // white host colour is protected by the explicit marker.
    let explicit_red = Color::srgb(0.9, 0.1, 0.1);
    let explicit_node = app
        .world_mut()
        .spawn((
            TextFont::default(),
            LetterSpacing::default(),
            LineHeight::RelativeToFont(1.0),
            TextColor(explicit_red),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id();
    let explicit_white = app
        .world_mut()
        .spawn((
            TextFont::default(),
            LetterSpacing::default(),
            LineHeight::RelativeToFont(1.0),
            TextColor(Color::WHITE),
            Md3TextColorExplicit,
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id();
    app.update();
    assert_eq!(
        app.world()
            .get::<TextColor>(explicit_node)
            .map(|color| color.0),
        Some(explicit_red),
        "explicit widget tints are not overwritten"
    );
    assert!(
        app.world()
            .get::<Md3AppliedTextColor>(explicit_node)
            .is_none(),
        "protected host colour does not receive a sync marker"
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(explicit_white)
            .map(|color| color.0),
        Some(Color::WHITE),
        "Md3TextColorExplicit protects a deliberately white host colour"
    );

    // A host edit after a sync write is adopted as explicit ownership.
    let edited = text_node(&mut app);
    app.update();
    let edited_color = Color::srgb(0.2, 0.7, 0.3);
    app.world_mut().get_mut::<TextColor>(edited).unwrap().0 = edited_color;
    app.update();
    assert_eq!(
        app.world().get::<TextColor>(edited).map(|color| color.0),
        Some(edited_color)
    );
    assert!(app.world().get::<Md3TextColorExplicit>(edited).is_some());
    assert!(app.world().get::<Md3AppliedTextColor>(edited).is_none());
    app.update();
    assert_eq!(
        app.world().get::<TextColor>(edited).map(|color| color.0),
        Some(edited_color),
        "later frames keep the host-adopted colour"
    );

    // A slot colour of white is written and tracked, so the next theme
    // change updates it again.
    let white_theme = Md3Theme::default()
        .with_mode(ThemeMode::Light)
        .with_text_theme(
            Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_color(Color::WHITE)),
        );
    app.insert_resource(white_theme);
    let white_slot = text_node(&mut app);
    app.update();
    assert_eq!(
        app.world().get::<Md3AppliedTextColor>(white_slot).copied(),
        Some(Md3AppliedTextColor(Color::WHITE)),
        "white slot colours are sync-owned too"
    );
    let black_theme = Md3Theme::default()
        .with_mode(ThemeMode::Light)
        .with_text_theme(
            Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_color(Color::BLACK)),
        );
    app.insert_resource(black_theme);
    app.update();
    assert_eq!(
        app.world()
            .get::<TextColor>(white_slot)
            .map(|color| color.0),
        Some(Color::BLACK),
        "a later slot colour replaces the sync-written white"
    );
}

#[test]
fn dark_primary_text_theme_selects_white_slots() {
    // WP-30-1/MAT-04-Rest: dark M3 primarySurfaceColor is
    // colorScheme.surface (dark), so primaryIsDark -> typography.white
    // (onSurface glyphs), not black with the dark surface colour.
    let dark = Md3Theme::default().with_mode(ThemeMode::Dark);
    let scheme = dark.color_scheme();
    let primary = dark.effective_primary_text_theme().unwrap_or_default();
    assert_eq!(
        primary.resolved_color(TypeScaleToken::BodyMedium),
        Some(scheme.on_surface)
    );
    assert_ne!(scheme.on_surface, scheme.surface);
}

#[test]
fn mouse_cursor_handles_disabled_state_flips_and_ancestor_components() {
    // WP-30-1/MAT-25: disabled custom cursors resolve (blocked hover no
    // longer clears the cursor), state flips on a resting hover
    // re-resolve, and a cursor attached to an ancestor updates while the
    // pointer stays on the same child.
    let mut app = test_app();
    let window = app.world_mut().spawn(Window::default()).id();
    let cursor_of = |app: &App| {
        app.world()
            .get::<CursorIcon>(window)
            .expect("window cursor")
            .clone()
    };
    app.update();

    let disabled = app
        .world_mut()
        .spawn((
            PickingInteraction::Hovered,
            InteractionDisabled,
            Md3InteractionState::new(),
            Md3MouseCursor::new(
                Md3StateProperty::constant(MouseCursor::System(SystemCursorIcon::Grab))
                    .with_disabled(MouseCursor::System(SystemCursorIcon::NotAllowed)),
            ),
        ))
        .id();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::NotAllowed),
        "InteractionDisabled resolves the disabled cursor slot"
    );
    app.world_mut()
        .entity_mut(disabled)
        .insert((PickingInteraction::None, Md3InteractionState::new()));
    app.world_mut()
        .entity_mut(disabled)
        .remove::<InteractionDisabled>();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::default()),
        "leaving the disabled entity restores the default cursor"
    );

    // Disabled via Md3InteractionState.disabled, without the marker.
    let state_disabled = app
        .world_mut()
        .spawn((
            PickingInteraction::Hovered,
            Md3InteractionState {
                disabled: true,
                ..Md3InteractionState::new()
            },
            Md3MouseCursor::new(
                Md3StateProperty::constant(MouseCursor::System(SystemCursorIcon::Help))
                    .with_disabled(MouseCursor::System(SystemCursorIcon::NotAllowed)),
            ),
        ))
        .id();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::NotAllowed),
        "Md3InteractionState.disabled resolves the disabled cursor slot"
    );
    app.world_mut()
        .entity_mut(state_disabled)
        .insert(PickingInteraction::None);
    app.update();

    // A disabled button without an explicit cursor property falls back to
    // the basic arrow (WidgetStateMouseCursor.clickable disabled slot).
    let disabled_button = app
        .world_mut()
        .spawn((
            PickingInteraction::Hovered,
            InteractionDisabled,
            bevy::ui_widgets::Button,
        ))
        .id();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::default()),
        "disabled marker widgets resolve the basic arrow"
    );
    app.world_mut()
        .entity_mut(disabled_button)
        .insert(PickingInteraction::None);
    app.update();

    // State flips on an unchanged hovered entity.
    let stateful = app
        .world_mut()
        .spawn((
            PickingInteraction::Hovered,
            Md3InteractionState::new(),
            Md3MouseCursor::new(
                Md3StateProperty::constant(MouseCursor::System(SystemCursorIcon::Help))
                    .with_focused(MouseCursor::System(SystemCursorIcon::Crosshair))
                    .with_selected(MouseCursor::System(SystemCursorIcon::Move))
                    .with_scrolled_under(MouseCursor::System(SystemCursorIcon::Copy)),
            ),
        ))
        .id();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Help),
        "resting hover resolves the default slot"
    );
    app.world_mut()
        .get_mut::<Md3InteractionState>(stateful)
        .unwrap()
        .focused = true;
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Crosshair),
        "focused flip re-resolves while hovering"
    );
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3InteractionState>(stateful)
            .unwrap();
        state.focused = false;
        state.selected = true;
    }
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Move),
        "selected flip re-resolves while hovering"
    );
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3InteractionState>(stateful)
            .unwrap();
        state.selected = false;
        state.scrolled_under = true;
    }
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Copy),
        "scrolledUnder flip re-resolves while hovering"
    );
    app.world_mut()
        .entity_mut(stateful)
        .insert(PickingInteraction::None);
    app.update();

    // Ancestor cursor insert + ancestor state flip + disabled propagation.
    let parent = app.world_mut().spawn(Node::default()).id();
    let child = app
        .world_mut()
        .spawn((
            PickingInteraction::Hovered,
            Md3InteractionState::new(),
            ChildOf(parent),
        ))
        .id();
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::default())
    );
    app.world_mut()
        .entity_mut(parent)
        .insert(Md3MouseCursor::new(
            Md3StateProperty::constant(MouseCursor::System(SystemCursorIcon::Help))
                .with_hovered(MouseCursor::System(SystemCursorIcon::Grab)),
        ));
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Grab),
        "ancestor Md3MouseCursor insert resolves with propagated hover"
    );
    app.world_mut()
        .entity_mut(parent)
        .insert(Md3MouseCursor::new(
            Md3StateProperty::constant(MouseCursor::System(SystemCursorIcon::Help))
                .with_focused(MouseCursor::System(SystemCursorIcon::Crosshair))
                .with_disabled(MouseCursor::System(SystemCursorIcon::NotAllowed)),
        ));
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Help),
        "resting hover without a hovered slot resolves the ancestor default"
    );
    app.world_mut()
        .entity_mut(parent)
        .insert(Md3InteractionState {
            focused: true,
            ..Md3InteractionState::new()
        });
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Crosshair),
        "ancestor state flip re-resolves while the child stays hovered"
    );
    app.world_mut()
        .entity_mut(child)
        .insert(InteractionDisabled);
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::NotAllowed),
        "ancestor cursor sees the child's disabled state propagated"
    );
    app.world_mut()
        .entity_mut(child)
        .insert(PickingInteraction::None);
    app.update();
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::default())
    );
}

#[test]
fn app_bar_scrolled_under_writer_feeds_state_property_fill_and_elevation() {
    // WP-30-1/MAT-26: the sliver-linked app bar writes the production
    // Md3ScrolledUnder marker and interaction flag, and the theme
    // background state property resolves its scrolledUnder slot.
    let mut app = test_app();
    let scroll = app
        .world_mut()
        .spawn((Node::default(), ScrollPosition(Vec2::ZERO)))
        .id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Scrolled")
            .variant(Md3AppBarVariant::Small)
            .theme_data(Md3AppBarThemeData {
                background_color: Some(
                    Md3StateProperty::constant(SemanticToken::Surface)
                        .with_scrolled_under(SemanticToken::SurfaceContainerHigh),
                ),
                scrolled_under_elevation_dp: Some(6.0),
                ..Md3AppBarThemeData::default()
            })
            .sliver_link(scroll, Md3SliverLinkOptions::default().pinned(true))
            .spawn(parent, theme)
    });
    app.update();
    assert!(app.world().get::<Md3ScrolledUnder>(bar).is_none());
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(bar)
            .expect("theme fill binding")
            .0,
        SemanticToken::Surface
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(bar)
            .expect("elevation")
            .dp(),
        0.0
    );

    app.world_mut()
        .get_mut::<ScrollPosition>(scroll)
        .expect("scroll position")
        .0 = Vec2::new(0.0, 56.0);
    app.update();
    app.update();
    assert!(
        app.world().get::<Md3ScrolledUnder>(bar).is_some(),
        "scrolled sliver link writes the production marker"
    );
    assert!(
        app.world()
            .get::<Md3InteractionState>(bar)
            .is_some_and(|state| state.scrolled_under),
        "scrolled state reaches Md3InteractionState::scrolled_under"
    );
    // The state property resolves its scrolled_under slot as the fill;
    // at the themed 6 dp elevation the scheme tint composites over it
    // (Flutter's `Material` surfaceTint fallback), so the snapshot
    // replaces the binding while scrolled.
    assert!(
        app.world().get::<ThemeBackgroundColor>(bar).is_none(),
        "the tinted snapshot replaces the binding while scrolled"
    );
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(bar)
            .expect("scrolled snapshot fill")
            .0,
        bevy_ui_material::foundations::elevation::apply_surface_tint(
            scheme.color(SemanticToken::SurfaceContainerHigh),
            Some(scheme.surface_tint()),
            6.0
        ),
        "background state property resolves its scrolled_under slot, tinted at 6 dp"
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(bar)
            .expect("elevation")
            .dp(),
        6.0
    );
    let state = *app
        .world()
        .get::<Md3AppBarState>(bar)
        .expect("app bar state");
    assert!(state.scrolled);
    assert_eq!(
        Md3StateProperty::constant(SemanticToken::Surface)
            .with_scrolled_under(SemanticToken::SurfaceContainerHigh)
            .resolve(Md3InteractionState {
                scrolled_under: true,
                ..Md3InteractionState::new()
            }),
        Some(&SemanticToken::SurfaceContainerHigh),
        "WidgetState.scrolledUnder resolves through Md3StateProperty"
    );

    app.world_mut()
        .get_mut::<ScrollPosition>(scroll)
        .expect("scroll position")
        .0 = Vec2::ZERO;
    app.update();
    app.update();
    assert!(app.world().get::<Md3ScrolledUnder>(bar).is_none());
    assert!(
        app.world()
            .get::<Md3InteractionState>(bar)
            .is_some_and(|state| !state.scrolled_under)
    );
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(bar)
            .expect("theme fill binding")
            .0,
        SemanticToken::Surface
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(bar)
            .expect("elevation")
            .dp(),
        0.0
    );

    // A host-driven state replacement on a non-linked bar also
    // writes/clears the marker and interaction flag.
    let manual = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Manual").spawn(parent, theme)
    });
    app.update();
    assert!(app.world().get::<Md3ScrolledUnder>(manual).is_none());
    app.world_mut()
        .entity_mut(manual)
        .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(true));
    app.world_mut().flush();
    app.update();
    assert!(app.world().get::<Md3ScrolledUnder>(manual).is_some());
    assert!(
        app.world()
            .get::<Md3InteractionState>(manual)
            .is_some_and(|state| state.scrolled_under)
    );
    app.world_mut()
        .entity_mut(manual)
        .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(false));
    app.world_mut().flush();
    app.update();
    assert!(app.world().get::<Md3ScrolledUnder>(manual).is_none());
    assert!(
        app.world()
            .get::<Md3InteractionState>(manual)
            .is_some_and(|state| !state.scrolled_under)
    );

    // Builder `.scrolled(true)` starts with the marker and flag.
    let spawned_scrolled = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Spawned")
            .scrolled(true)
            .spawn(parent, theme)
    });
    assert!(
        app.world()
            .get::<Md3ScrolledUnder>(spawned_scrolled)
            .is_some(),
        "spawn-time scrolled state stamps the marker immediately"
    );
    app.update();
    assert!(
        app.world()
            .get::<Md3InteractionState>(spawned_scrolled)
            .is_some_and(|state| state.scrolled_under)
    );
}

#[test]
fn partial_style_line_height_scales_with_size_override() {
    // WP-30-1/MAT-27: a host patch that changes only size_sp inherits
    // Flutter's height multiplier (bodyMedium 20/14 = 1.42857), so 30sp
    // renders 42.86sp lines and the sync writes the same ratio.
    let theme = Md3Theme::default()
        .with_mode(ThemeMode::Light)
        .with_text_theme(
            Md3TextTheme::new().with_body_medium(PartialTypeStyle::new().with_size_sp(30.0)),
        );
    let style = theme.resolved_text_style(TypeScaleToken::BodyMedium);
    assert!((style.size_sp - 30.0).abs() < 1.0e-4);
    let expected_line = 30.0_f32 / 14.0 * 20.0;
    assert!(
        (style.line_height_sp - expected_line).abs() < 1.0e-4,
        "expected 42.857sp, got {}",
        style.line_height_sp
    );

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(theme);
    app.add_systems(Update, sync_theme_typography_system);
    let node = text_node(&mut app);
    app.update();
    let line_height = app
        .world()
        .get::<LineHeight>(node)
        .copied()
        .expect("line height");
    match line_height {
        LineHeight::RelativeToFont(ratio) => {
            assert!(
                (ratio - 20.0 / 14.0).abs() < 1.0e-4,
                "expected inherited multiplier 1.42857, got {ratio}"
            );
        }
        LineHeight::Px(px) => panic!("expected RelativeToFont, got Px({px})"),
    }
}
