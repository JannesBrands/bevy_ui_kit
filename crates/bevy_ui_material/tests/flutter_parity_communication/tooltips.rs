use super::common::{
    a11y_meta, assert_px, background_token, children_of, current_theme, node, spawn_widget_frame,
    test_app_with_communication, text_content, text_token, tooltip_state,
};

use super::elevation_level;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::prelude::{Text, Val};

use bevy::ui::{BackgroundColor, BorderRadius};
use bevy_ui_material::components::communication::{
    DEFAULT_TOOLTIP_HOVER_DELAY_SECS, DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS, Md3Tooltip,
    Md3TooltipState,
};

use bevy_ui_material::core::a11y::Md3A11yRole;

use bevy_ui_material::foundations::elevation::ElevationLevel;

use bevy_ui_material::{ContrastLevel, Md3ColorScheme, SchemeVariant, SemanticToken};
/// Counts every `Text` node in the subtree rooted at `root`.
fn descendant_text_count(app: &App, root: Entity) -> usize {
    let mut total = 0;
    let mut stack = children_of(app, root);
    while let Some(entity) = stack.pop() {
        if app.world().get::<Text>(entity).is_some() {
            total += 1;
        }
        stack.extend(children_of(app, entity));
    }
    total
}

/// Ports `test/tooltip_test.dart` › `Material3 - Does tooltip end up with the
/// right default size, shape, and color` (surface roles and timer defaults).
#[test]
fn plain_tooltip_defaults_match_flutter() {
    let tip = Md3Tooltip::plain("Save").build();
    assert!(!tip.is_rich());
    assert!(tip.title().is_none());
    assert_eq!(tip.supporting_text(), "Save");
    assert!(tip.actions().is_empty());
    assert!(!tip.is_visible());
    assert!((tip.hover_delay_secs - DEFAULT_TOOLTIP_HOVER_DELAY_SECS).abs() < 1e-3);
    assert!((tip.long_press_delay_secs - DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS).abs() < 1e-3);

    let app = test_app_with_communication();
    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        Md3TooltipState::surface_token(),
        SemanticToken::SurfaceContainer
    );
    assert_eq!(Md3TooltipState::text_token(), SemanticToken::OnSurface);
    assert_eq!(
        Md3TooltipState::supporting_text_token(),
        SemanticToken::OnSurfaceVariant
    );
    assert_eq!(Md3TooltipState::action_token(), SemanticToken::Primary);
    // Changed pin (old: `scheme.inverse_surface` opaque). Flutter's own
    // Material3 tooltip test expects the painted rrect colour
    // `Color(0xe6616161)` — grey 700 at 0.9 alpha — in both brightnesses'
    // default decoration (`material/tooltip.dart:496-512`).
    assert_eq!(
        Md3TooltipState::surface_color(&scheme),
        Color::srgba_u8(0x61, 0x61, 0x61, 0xE6)
    );
    let dark_scheme = Md3ColorScheme::from_seed(
        Color::srgba_u8(0x67, 0x50, 0xA4, 0xFF),
        true,
        ContrastLevel::Standard,
        SchemeVariant::TonalSpot,
    );
    assert_eq!(
        Md3TooltipState::surface_color(&dark_scheme),
        Color::srgba_u8(0xFF, 0xFF, 0xFF, 0xE6),
        "dark-mode plain tooltip is white at 0.9 alpha"
    );
    assert_eq!(
        Md3TooltipState::supporting_text_color(&scheme),
        scheme.on_surface_variant
    );
}

/// Ports the hover and long-press timing used by
/// `test/tooltip_test.dart` › `Tooltip does not rebuild for fade in / fade out
/// animation`.
#[test]
fn plain_tooltip_waits_for_hover_delay() {
    let mut tip = Md3Tooltip::plain("Save").with_hover_delay(0.3).build();
    assert!(!tip.advance_hover(0.2));
    assert!(!tip.is_visible());
    assert!(tip.advance_hover(0.2));
    assert!(tip.is_visible());

    tip.show();
    assert!(tip.is_visible());
    tip.hide();
    assert!(!tip.is_visible());
    assert!(tip.hover_elapsed_secs.abs() < 1e-3);

    let mut touch = Md3Tooltip::plain("Save").with_long_press_delay(0.3).build();
    assert!(!touch.advance_long_press(0.2));
    assert!(touch.advance_long_press(0.2));
    // Flutter `_handlePressUp` (`widgets/raw_tooltip.dart:762-767`) does not
    // hide on release: it schedules the dismiss with `touchDelay`
    // (`showDuration`, default 1500 ms). The tooltip stays visible through
    // the hold and hides only once the delay elapses.
    touch.end_long_press();
    assert!(touch.is_visible(), "release holds for the touch delay");
    assert!(touch.touch_hold);
    assert!(
        touch.advance_touch_hold(1.4),
        "still held at 1.4 s of 1.5 s"
    );
    assert!(
        !touch.advance_touch_hold(0.2),
        "touch delay elapsed at 1.6 s: hidden"
    );
    assert!(!touch.is_visible());
    assert!(!touch.touch_hold);
}

/// Ports `test/tooltip_test.dart` › `Material2 - Tooltip default size, shape,
/// and color test for Desktop` (24 dp minimum height, 8 × 4 padding, radius 4).
#[test]
fn plain_tooltip_spawns_flutter_desktop_surface() {
    let mut app = test_app_with_communication();
    let tip = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save").spawn(commands, parent, active_theme)
    });
    let layout = node(&app, tip);
    assert_px(layout.min_height, 24.0);
    assert_px(layout.padding.left, 8.0);
    assert_px(layout.padding.top, 4.0);
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(4.0)));
    // Changed pin (old: `Some(SemanticToken::InverseSurface)`): the plain
    // spawn paints Flutter's grey-700 @ 0.9 decoration directly and carries
    // no theme background binding for theme sync to overwrite.
    assert_eq!(background_token(&app, tip), None);
    // The authored paint is grey 700 at 0xE6 alpha; after a frame the
    // painted fill is that colour scaled by the (still zero) enter fade.
    let authored = app
        .world()
        .entity(tip)
        .get::<bevy_ui_material::foundation::display::BaseBackgroundColor>()
        .map(|base| base.0);
    assert_eq!(authored, Some(Color::srgba_u8(0x61, 0x61, 0x61, 0xE6)));
    let fill = app
        .world()
        .entity(tip)
        .get::<BackgroundColor>()
        .expect("plain tooltip fill")
        .0
        .to_srgba();
    assert!((fill.red - 0x61 as f32 / 255.0).abs() < 1e-3);
    assert!((fill.green - 0x61 as f32 / 255.0).abs() < 1e-3);
    assert!((fill.blue - 0x61 as f32 / 255.0).abs() < 1e-3);

    let access = a11y_meta(&app, tip);
    assert_eq!(access.role, Md3A11yRole::Tooltip);
    assert_eq!(access.label.as_deref(), Some("Save"));
    let label = children_of(&app, tip)
        .into_iter()
        .next()
        .expect("tooltip label");
    assert_eq!(
        text_token(&app, label),
        None,
        "no token override: Flutter's plain default is white/black text,          not a scheme role (material/tooltip.dart TooltipState.build)"
    );
}

/// Ports `test/tooltip_test.dart` › `Tooltip text displays with richMessage`
/// plus the Expressive rich-tooltip structure (title, body, at most two
/// actions).
#[test]
fn rich_tooltip_structures_title_body_and_actions() {
    let tip = Md3Tooltip::rich("Title", "Body")
        .add_action("One")
        .add_action("Two")
        .add_action("Three")
        .build();
    assert!(tip.is_rich());
    assert_eq!(tip.title(), Some("Title"));
    assert_eq!(tip.supporting_text(), "Body");
    assert_eq!(tip.actions().len(), 3);

    let upgraded = Md3Tooltip::plain("Body").with_title("Title").build();
    assert!(upgraded.is_rich());
    assert_eq!(upgraded.title(), Some("Title"));

    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::rich("Title", "Body")
            .add_action("One")
            .add_action("Two")
            .add_action("Three")
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    assert_px(layout.padding.left, 16.0);
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(12.0)));
    assert_eq!(
        background_token(&app, entity),
        Some(SemanticToken::SurfaceContainer)
    );
    assert_eq!(elevation_level(&app, entity), ElevationLevel::Level2);

    // The title and the supporting text are direct text children; each action
    // label is nested inside its focusable button. Flutter clamps a rich
    // tooltip to at most two actions.
    let direct_texts = children_of(&app, entity)
        .into_iter()
        .filter(|child| app.world().get::<Text>(*child).is_some())
        .count();
    assert_eq!(direct_texts, 2, "title and supporting text");
    assert_eq!(
        descendant_text_count(&app, entity),
        4,
        "title, supporting text, and two of the three requested actions"
    );
}

/// Ports the default equip of `test/tooltip_test.dart`; Flutter's implicit
/// tooltip wait duration defaults to zero (`_defaultWaitDuration`,
/// material/tooltip.dart) — the gallery demo's 500 ms is an explicit
/// `waitDuration` in its construction, not the framework default.
#[test]
fn tooltip_default_hover_delay_is_zero() {
    let delay = DEFAULT_TOOLTIP_HOVER_DELAY_SECS;
    assert!(delay.abs() < 1e-3);
}

/// Ports `test/tooltip_test.dart` › `Tooltip should not be shown with empty
/// message (with child)`.
#[test]
fn tooltip_empty_message_renders_no_overlay() {
    let mut app = test_app_with_communication();
    let tip = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("").spawn(commands, parent, active_theme)
    });
    assert!(children_of(&app, tip).is_empty());
}

/// Ports `test/tooltip_test.dart` › `Material3 - Does tooltip end up with the
/// right default size, shape, and color`: the surface colour accessor and the
/// spawned plain surface must agree.
#[test]
fn tooltip_plain_surface_color_matches_spawn() {
    let app = test_app_with_communication();
    let scheme = current_theme(&app).color_scheme();
    // Changed pin (old: `scheme.inverse_surface` opaque): Flutter's painted
    // default is grey 700 at 0.9 alpha (`0xe6616161`) in light mode.
    assert_eq!(
        Md3TooltipState::surface_color(&scheme),
        Color::srgba_u8(0x61, 0x61, 0x61, 0xE6)
    );
    assert_eq!(
        Md3TooltipState::text_color(&scheme),
        Color::WHITE,
        "light plain tooltip text is Colors.white, not a scheme role"
    );
    let mut dark_scheme = scheme;
    dark_scheme.is_dark = true;
    assert_eq!(
        Md3TooltipState::text_color(&dark_scheme),
        Color::BLACK,
        "dark plain tooltip text is Colors.black"
    );
}

/// Ports `test/tooltip_test.dart` › Material2/3 tooltip defaults for mobile:
/// Flutter's `_getDefaultTooltipHeight` / `_getDefaultPadding` /
/// `_getDefaultFontSize` (`material/tooltip.dart:421-445`) paint `32 dp`
/// minimum height, `16 dp` horizontal padding and `14 sp` text on
/// Android/iOS, against `24 dp` / `8 dp` / `12 sp` on desktop. The crate
/// resolves the profile from the theme's effective target platform
/// (Flutter's `ThemeData.platform`), with explicit opt-in/out winning.
#[test]
fn plain_tooltip_touch_profile_matches_flutter_mobile_defaults() {
    use bevy::text::{FontSize, TextFont};

    let mut app = test_app_with_communication();
    let tip = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save")
            .touch_profile(true)
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(tooltip_state(&app, tip).touch_profile, Some(true));
    let layout = node(&app, tip);
    assert_px(layout.min_height, 32.0);
    assert_px(layout.padding.left, 16.0);
    assert_px(layout.padding.right, 16.0);
    assert_px(layout.padding.top, 4.0);

    let label = children_of(&app, tip)
        .into_iter()
        .next()
        .expect("tooltip label");
    let font_size = app
        .world()
        .entity(label)
        .get::<TextFont>()
        .map(|font| font.font_size)
        .expect("tooltip label font");
    assert!(
        matches!(font_size, FontSize::Px(value) if (value - 14.0).abs() < 1e-3),
        "touch profile font is Flutter's mobile 14 sp, got {font_size:?}"
    );
    assert_eq!(
        text_token(&app, label),
        None,
        "no token override: Flutter's plain default is white/black text,          not a scheme role (material/tooltip.dart TooltipState.build)"
    );

    // Desktop stays the default profile: no explicit choice (`None`) and
    // no theme hint resolve to desktop.
    let desktop = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save").spawn(commands, parent, active_theme)
    });
    assert_eq!(tooltip_state(&app, desktop).touch_profile, None);
    assert!(!tooltip_state(&app, desktop).effective_touch_profile(None));
    assert_px(node(&app, desktop).min_height, 24.0);
}

/// Ports the platform-auto profile (`material/tooltip.dart:426-448`):
/// Flutter reads `ThemeData.platform`; the kit resolves explicit choice,
/// then the host hint (`Md3Theme::preferred_touch_profile`), then the
/// theme's effective target platform.
#[test]
fn plain_tooltip_profile_resolves_explicit_over_theme_hint_over_desktop() {
    use bevy_ui_material::Md3Theme;
    use bevy_ui_material::components::communication::resolve_touch_profile;

    // Pure resolution matrix: explicit > theme hint > desktop.
    assert!(resolve_touch_profile(Some(true), Some(false)));
    assert!(!resolve_touch_profile(Some(false), Some(true)));
    assert!(resolve_touch_profile(None, Some(true)));
    assert!(!resolve_touch_profile(None, Some(false)));
    assert!(!resolve_touch_profile(None, None));

    let mut app = test_app_with_communication();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_preferred_touch_profile(Some(true));

    // No explicit choice: the touch hint drives the 32/16/14 surface while
    // the state stays tri-state (`None`).
    let hinted = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save").spawn(commands, parent, active_theme)
    });
    let state = tooltip_state(&app, hinted);
    assert_eq!(state.touch_profile, None);
    assert!(state.effective_touch_profile(Some(true)));
    assert_px(node(&app, hinted).min_height, 32.0);
    assert_px(node(&app, hinted).padding.left, 16.0);

    // An explicit desktop choice beats the touch hint.
    let explicit = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save")
            .touch_profile(false)
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(tooltip_state(&app, explicit).touch_profile, Some(false));
    assert_px(node(&app, explicit).min_height, 24.0);
    assert_px(node(&app, explicit).padding.left, 8.0);
}

/// With no explicit choice and no theme hint, the effective target
/// platform decides the profile, exactly like Flutter's
/// `ThemeData.platform` switch (`material/tooltip.dart:426-448`): an
/// Android theme paints the touch surface, a desktop platform the
/// desktop surface, and both a hint and an explicit choice still win.
#[test]
fn plain_tooltip_profile_falls_back_to_the_effective_platform() {
    use bevy_ui_material::{Md3TargetPlatform, Md3Theme};

    let mut app = test_app_with_communication();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_platform(Some(Md3TargetPlatform::Android));

    let mobile = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save").spawn(commands, parent, active_theme)
    });
    assert_eq!(
        tooltip_state(&app, mobile).touch_profile,
        None,
        "the state stays tri-state; resolution happens at spawn"
    );
    assert_px(node(&app, mobile).min_height, 32.0);
    assert_px(node(&app, mobile).padding.left, 16.0);

    // An explicit desktop choice still beats the Android platform.
    let explicit = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save")
            .touch_profile(false)
            .spawn(commands, parent, active_theme)
    });
    assert_px(node(&app, explicit).min_height, 24.0);
    assert_px(node(&app, explicit).padding.left, 8.0);

    // A desktop platform paints the desktop profile with no hint at all.
    let mut app = test_app_with_communication();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_platform(Some(Md3TargetPlatform::Linux));
    let desktop = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save").spawn(commands, parent, active_theme)
    });
    assert_px(node(&app, desktop).min_height, 24.0);
    assert_px(node(&app, desktop).padding.left, 8.0);
}

/// Ports `Tooltip.constraints` / `Tooltip.margin`
/// (`material/tooltip.dart:165-194`): constraints land on the spawned
/// surface `Node`; a positive margin replaces the `positionDependentBox`
/// viewport margin on the flip marker.
#[test]
fn plain_tooltip_constraints_and_margin_land_on_surface() {
    use bevy_ui_foundation::input::OverlayFlipToFit;

    let mut app = test_app_with_communication();
    let tip = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save")
            .min_width_dp(120.0)
            .max_width_dp(240.0)
            .max_height_dp(96.0)
            .margin_dp(24.0)
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, tip);
    assert_px(layout.min_width, 120.0);
    assert_px(layout.max_width, 240.0);
    assert_px(layout.max_height, 96.0);
    // The profile minimum height is untouched by width/margin overrides.
    assert_px(layout.min_height, 24.0);
    let flip = app
        .world()
        .entity(tip)
        .get::<OverlayFlipToFit>()
        .copied()
        .expect("tooltip flips to fit by default");
    assert_eq!(flip.margin, 24.0, "margin replaces the 10 dp flip margin");

    // A min-height constraint overrides the profile height.
    let constrained = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save")
            .min_height_dp(40.0)
            .spawn(commands, parent, active_theme)
    });
    assert_px(node(&app, constrained).min_height, 40.0);
    let state = tooltip_state(&app, constrained);
    assert_eq!(state.plain_min_height_dp(), 40.0);
    assert_eq!(state.min_height_dp, Some(40.0));
}

/// Ports `test/tooltip_test.dart` › `Tooltip text displays with richMessage`:
/// even a rich message paints with the plain decoration (grey 700 at 0.9
/// alpha, radius 4, `material/tooltip.dart:486-528`), unlike the M3
/// Expressive rich surface. `plain_rich` is that Flutter surface here; the
/// secondary paragraph wraps onto the following line(s).
#[test]
fn plain_rich_tooltip_paints_plain_decoration_with_secondary_line() {
    let built = Md3Tooltip::plain_rich("Primary")
        .plain_rich_secondary("Secondary detail")
        .build();
    assert!(built.is_plain_rich());
    assert!(!built.is_rich());
    assert_eq!(built.title(), None);
    assert_eq!(built.supporting_text(), "Primary");
    assert_eq!(built.secondary_text(), Some("Secondary detail"));

    let upgraded = Md3Tooltip::plain("Body")
        .plain_rich_secondary("More detail")
        .build();
    assert!(upgraded.is_plain_rich(), "plain upgrades to plain-rich");
    assert_eq!(upgraded.supporting_text(), "Body");
    assert_eq!(upgraded.secondary_text(), Some("More detail"));

    let mut app = test_app_with_communication();
    let tip = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain_rich("Primary")
            .plain_rich_secondary("Secondary detail")
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, tip);
    assert_px(layout.min_height, 24.0);
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(4.0)));
    assert_eq!(
        background_token(&app, tip),
        None,
        "plain-rich paints the plain decoration, not a surface token"
    );
    let authored = app
        .world()
        .entity(tip)
        .get::<bevy_ui_material::foundation::display::BaseBackgroundColor>()
        .map(|base| base.0);
    assert_eq!(
        authored,
        Some(Color::srgba_u8(0x61, 0x61, 0x61, 0xE6)),
        "plain-rich fill is grey 700 at 0.9 alpha like Flutter richMessage"
    );
    let label = children_of(&app, tip)
        .into_iter()
        .next()
        .expect("plain-rich label");
    assert_eq!(
        text_content(&app, label).as_deref(),
        Some("Primary\nSecondary detail")
    );
}

/// Ports the `Tooltip` builder overrides Flutter exposes (`padding`,
/// `decoration`, `textStyle` in `material/tooltip.dart:135-400`): horizontal
/// padding, background colour and text token land on the spawned plain
/// surface, with the background override seeded as the opacity base.
#[test]
fn plain_tooltip_overrides_padding_background_and_text_token() {
    let override_color = Color::srgb(0.1, 0.2, 0.3);
    let mut app = test_app_with_communication();
    let tip = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Tooltip::plain("Save")
            .padding_dp(20.0)
            .background_color(override_color)
            .text_token(SemanticToken::PrimaryContainer)
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, tip);
    assert_px(layout.padding.left, 20.0);
    assert_px(layout.padding.right, 20.0);
    assert_px(layout.padding.top, 4.0);

    let authored = app
        .world()
        .entity(tip)
        .get::<bevy_ui_material::foundation::display::BaseBackgroundColor>()
        .map(|base| base.0);
    assert_eq!(
        authored,
        Some(override_color),
        "the override is the seeded opacity base"
    );
    assert_eq!(background_token(&app, tip), None);
    assert_eq!(
        tooltip_state(&app, tip).background_color_override,
        Some(override_color)
    );
    assert_eq!(
        tooltip_state(&app, tip).text_token_override,
        Some(SemanticToken::PrimaryContainer)
    );
    assert_eq!(tooltip_state(&app, tip).plain_horizontal_padding_dp(), 20.0);

    let label = children_of(&app, tip)
        .into_iter()
        .next()
        .expect("tooltip label");
    assert_eq!(
        text_token(&app, label),
        Some(SemanticToken::PrimaryContainer),
        "text token override binds the label"
    );
}
