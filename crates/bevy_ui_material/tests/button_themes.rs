//! Button style/theme tests (WP-24-6 / B01+B02).
//!
//! Split out of `component_themes.rs` (1000-line limit): the
//! `Md3ButtonStyle` per-state fields and the button component
//! themes (common/icon/FAB/segmented/toggle) resolving
//! `widget > builder theme > Md3Theme field > M3 default` and
//! lerping through `Md3Theme::lerp`, against Flutter reference
//! values (`button_style.dart`, the per-variant `*_theme.dart`
//! files, `floating_action_button_theme.dart`,
//! `toggle_buttons.dart`).

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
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
use common::{children_of, painted_of, spawn_widget, test_app};

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, Val};

use bevy_ui_material::Md3BaseElevation;
use bevy_ui_material::components::actions::{
    Fab, Md3ButtonVariant, Md3CommonButton, Md3Fab, Md3IconButton, Md3SegmentItem,
    Md3SegmentedButton, Md3SegmentedButtonState, Md3ToggleButtons, SegmentedButton,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::effects::Md3StateLayerFade;
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeShadowColor};
use bevy_ui_material::foundations::state_property::Md3StateProperty as StateProperty;
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy_ui_material::foundations::visual_density::Md3VisualDensity;
use bevy_ui_material::{
    Md3ButtonStyle, Md3ElevatedButtonThemeData, Md3FilledButtonThemeData,
    Md3FloatingActionButtonThemeData, Md3IconButtonThemeData, Md3OutlinedButtonThemeData,
    Md3SegmentedButtonThemeData, Md3TextButtonThemeData, Md3Theme, Md3ToggleButtonsThemeData,
};

/// Reads the painted `BackgroundColor` of an action root.
fn painted_bg(app: &App, root_entity: Entity) -> Color {
    let painted = painted_of(app, root_entity);
    app.world()
        .entity(painted)
        .get::<BackgroundColor>()
        .expect("painted background")
        .0
}

/// WP-24-6/B01: the new `Md3ButtonStyle` per-state fields resolve at
/// spawn onto the same slots the variant defaults use (Flutter
/// `ButtonStyle` fields, `button_style.dart:426-464`).
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one spawn asserted per style field plus the disabled repaint"
)]
fn button_style_per_state_fields_resolve_at_spawn() {
    let style_fill = Color::srgb_u8(0xAA, 0x10, 0x10);
    let style_ink = Color::srgb_u8(0x10, 0x10, 0xBB);
    let shadow = Color::srgb_u8(0x20, 0x20, 0x20);
    let pressed_tint = Color::srgb_u8(0x30, 0x30, 0x30);
    let style = Md3ButtonStyle::empty()
        .background_color(style_fill)
        .foreground_color(style_ink)
        .shadow_color(shadow)
        .pressed_overlay_color(pressed_tint)
        .pressed_elevation(ElevationLevel::Level4)
        .padding_dp([20.0, 4.0, 20.0, 4.0])
        .text_style(TypeScaleToken::TitleMedium)
        .icon_size_dp(30.0);

    let mut app = test_app();
    let button = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("Go")
            .icon(Md3IconId::Add)
            .style(style)
            .spawn(commands, parent, theme)
    });
    let painted = painted_of(&app, button);
    assert_eq!(
        painted_bg(&app, button),
        style_fill,
        "style background paints directly"
    );
    let painted_node = app.world().entity(painted).get::<Node>().expect("node");
    assert_eq!(
        painted_node.padding.left,
        Val::Px(20.0),
        "style padding start"
    );
    assert_eq!(painted_node.padding.top, Val::Px(4.0), "style padding top");
    assert_eq!(
        app.world()
            .entity(painted)
            .get::<ThemeShadowColor>()
            .expect("shadow channel")
            .0,
        shadow,
        "style shadow colour rides ThemeShadowColor"
    );
    assert_eq!(
        app.world()
            .entity(button)
            .get::<ThemeTypography>()
            .expect("root typography")
            .0,
        TypeScaleToken::TitleMedium,
        "style text style drives the label token"
    );
    assert_eq!(
        app.world()
            .entity(button)
            .get::<Md3StateLayerFade>()
            .expect("fade")
            .pressed_tint,
        Some(pressed_tint),
        "per-state pressed overlay tint reaches the fade"
    );
    assert_eq!(
        app.world()
            .entity(button)
            .get::<Md3BaseElevation>()
            .expect("base elevation")
            .pressed,
        Some(ElevationLevel::Level4),
        "per-state pressed elevation builds the base binding"
    );
    // Icon child: the glyph node takes the style icon size (30 dp,
    // hard-coded expectation from the style above — Flutter
    // `ButtonStyle.iconSize`).
    let icon_widths: Vec<Val> = children_of(&app, painted)
        .iter()
        .filter_map(|child| app.world().entity(*child).get::<Node>())
        .map(|node| node.width)
        .collect();
    assert!(
        icon_widths.contains(&Val::Px(30.0)),
        "style icon size paints the glyph node, got {icon_widths:?}"
    );
    // Root content colour is the style foreground (direct paint).
    assert_eq!(
        app.world()
            .entity(button)
            .get::<bevy::text::TextColor>()
            .expect("root text colour")
            .0,
        style_ink
    );

    // Disabled: the per-state disabled slots paint instead.
    let off_fill = Color::srgb_u8(0x40, 0x40, 0x40);
    let off_ink = Color::srgb_u8(0x80, 0x80, 0x80);
    let disabled_style = Md3ButtonStyle {
        background_color: Some(StateProperty::constant(style_fill).with_disabled(off_fill)),
        foreground_color: Some(StateProperty::constant(style_ink).with_disabled(off_ink)),
        ..Md3ButtonStyle::empty()
    };
    let disabled_button = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("No")
            .disabled(true)
            .style(disabled_style)
            .spawn(commands, parent, theme)
    });
    assert_eq!(painted_bg(&app, disabled_button), off_fill);
    let painted = painted_of(&app, disabled_button);
    let label_color = children_of(&app, painted)
        .iter()
        .find_map(|child| {
            app.world()
                .entity(*child)
                .get::<bevy::text::TextColor>()
                .map(|text| text.0)
        })
        .expect("label colour");
    assert_eq!(label_color, off_ink, "disabled foreground slot paints");
}

/// WP-24-6/B02: button component themes chain
/// `widget style > builder theme > Md3Theme field > M3 default`,
/// per variant (Flutter per-variant `*ThemeData.style`).
#[test]
fn button_themes_resolve_widget_builder_mdtheme_chain() {
    let md_fill = Color::srgb_u8(0xC0, 0xC0, 0x10);
    let builder_fill = Color::srgb_u8(0x10, 0xC0, 0x10);
    let widget_fill = Color::srgb_u8(0x10, 0x10, 0xC0);
    let builder_ink = Color::srgb_u8(0x77, 0x77, 0x77);

    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .filled_button_theme = Some(Md3FilledButtonThemeData {
        style: Some(Md3ButtonStyle::empty().background_color(md_fill)),
    });
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .elevated_button_theme = Some(Md3ElevatedButtonThemeData {
        style: Some(Md3ButtonStyle::empty().background_color(Color::srgb_u8(0xE0, 0x10, 0x10))),
    });
    let outlined_fill = Color::srgb_u8(0xE0, 0xE0, 0x10);
    let text_fill = Color::srgb_u8(0x10, 0xE0, 0xE0);
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .outlined_button_theme = Some(Md3OutlinedButtonThemeData {
        style: Some(Md3ButtonStyle::empty().background_color(outlined_fill)),
    });
    app.world_mut().resource_mut::<Md3Theme>().text_button_theme = Some(Md3TextButtonThemeData {
        style: Some(Md3ButtonStyle::empty().background_color(text_fill)),
    });

    // `Md3Theme` field alone (no builder clone).
    let themed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("A").spawn(commands, parent, theme)
    });
    assert_eq!(painted_bg(&app, themed), md_fill);

    // Builder theme wins over the theme field.
    let builder_themed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("B")
            .filled_theme_data(Md3FilledButtonThemeData {
                style: Some(Md3ButtonStyle::empty().background_color(builder_fill)),
            })
            .spawn(commands, parent, theme)
    });
    assert_eq!(painted_bg(&app, builder_themed), builder_fill);

    // Per-field fill: builder foreground + theme-field background.
    let filled = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("C")
            .filled_theme_data(Md3FilledButtonThemeData {
                style: Some(Md3ButtonStyle::empty().foreground_color(builder_ink)),
            })
            .spawn(commands, parent, theme)
    });
    assert_eq!(painted_bg(&app, filled), md_fill, "theme bg fills the gap");
    assert_eq!(
        app.world()
            .entity(filled)
            .get::<bevy::text::TextColor>()
            .expect("root text colour")
            .0,
        builder_ink,
        "builder foreground wins its field"
    );

    // Widget style wins over builder theme and theme field.
    let widget = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("D")
            .filled_theme_data(Md3FilledButtonThemeData {
                style: Some(Md3ButtonStyle::empty().background_color(builder_fill)),
            })
            .style(Md3ButtonStyle::empty().background_color(widget_fill))
            .spawn(commands, parent, theme)
    });
    assert_eq!(painted_bg(&app, widget), widget_fill);

    // Variants read their own theme field (elevated ≠ filled).
    let elevated = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("E")
            .variant(Md3ButtonVariant::Elevated)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        painted_bg(&app, elevated),
        Color::srgb_u8(0xE0, 0x10, 0x10),
        "elevated variant reads elevated_button_theme, not filled"
    );

    // Outlined and text variants read their own theme fields too.
    let outlined = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("F")
            .variant(Md3ButtonVariant::Outlined)
            .spawn(commands, parent, theme)
    });
    assert_eq!(painted_bg(&app, outlined), outlined_fill);
    let text_button = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("G")
            .variant(Md3ButtonVariant::Text)
            .spawn(commands, parent, theme)
    });
    assert_eq!(painted_bg(&app, text_button), text_fill);
}

/// WP-24-6/B01+B02 (icon): the icon-button theme and an explicit
/// style density drive the painted size (M3 icon defaults pin
/// `VisualDensity.standard`, `icon_button.dart:1152` — only an
/// explicit style density applies its delta).
#[test]
fn icon_button_theme_and_explicit_density_resolve() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().icon_button_theme = Some(Md3IconButtonThemeData {
        style: Some(
            Md3ButtonStyle::empty()
                .icon_size_dp(32.0)
                .visual_density(Md3VisualDensity::COMPACT),
        ),
    });

    let themed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3IconButton::new(Md3IconId::Add).spawn(commands, parent, theme)
    });
    let painted = painted_of(&app, themed);
    let painted_node = app.world().entity(painted).get::<Node>().expect("node");
    // Compact density delta is -8 dp on the 40 dp tier surface
    // (`VisualDensity.compact` -2 * 4 dp, `theme_data.dart:3225`).
    assert_eq!(painted_node.min_height, Val::Px(32.0));
    let glyph_width = children_of(&app, painted)
        .iter()
        .filter_map(|child| app.world().entity(*child).get::<Node>())
        .map(|node| node.width)
        .find(|width| *width == Val::Px(32.0))
        .expect("32 dp glyph from the theme style");
    assert_eq!(glyph_width, Val::Px(32.0));

    // Builder theme wins the icon-size field over the theme field.
    let builder_themed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3IconButton::new(Md3IconId::Add)
            .theme_data(Md3IconButtonThemeData {
                style: Some(Md3ButtonStyle::empty().icon_size_dp(20.0)),
            })
            .spawn(commands, parent, theme)
    });
    let painted = painted_of(&app, builder_themed);
    let widths: Vec<Val> = children_of(&app, painted)
        .iter()
        .filter_map(|child| app.world().entity(*child).get::<Node>())
        .map(|node| node.width)
        .collect();
    assert!(
        widths.contains(&Val::Px(20.0)),
        "builder icon size wins, got {widths:?}"
    );
}

/// WP-24-6/B02 (FAB): the completed FAB theme fields (focused
/// elevation, focus/hover/splash colours, icon size) resolve under
/// the widget's own fields from the `Md3Theme` field alone.
#[test]
fn fab_theme_completed_fields_resolve() {
    let focus = Color::srgb_u8(0xF0, 0x10, 0x10);
    let hover = Color::srgb_u8(0x10, 0xF0, 0x10);
    let splash = Color::srgb_u8(0x10, 0x10, 0xF0);
    let widget_splash = Color::srgb_u8(0x33, 0x33, 0x33);

    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
            focused_elevation: Some(ElevationLevel::Level5),
            focus_color: Some(focus),
            hover_color: Some(hover),
            splash_color: Some(splash),
            icon_size_dp: Some(34.0),
            ..Md3FloatingActionButtonThemeData::default()
        });
    }

    let themed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Fab::new(Md3IconId::Add).spawn(commands, parent, theme)
    });
    let spec = app
        .world()
        .entity(themed)
        .get::<Fab>()
        .expect("fab spec")
        .clone();
    assert_eq!(spec.focused_elevation, Some(ElevationLevel::Level5));
    assert_eq!(spec.focus_color, Some(focus));
    assert_eq!(spec.hover_color, Some(hover));
    assert_eq!(spec.splash_color, Some(splash));
    assert_eq!(
        app.world()
            .entity(themed)
            .get::<Md3BaseElevation>()
            .expect("base elevation")
            .focused,
        Some(ElevationLevel::Level5),
        "theme focused elevation binds through Md3BaseElevation"
    );
    let painted = painted_of(&app, themed);
    let widths: Vec<Val> = children_of(&app, painted)
        .iter()
        .filter_map(|child| app.world().entity(*child).get::<Node>())
        .map(|node| node.width)
        .collect();
    assert!(
        widths.contains(&Val::Px(34.0)),
        "theme iconSize paints the glyph, got {widths:?}"
    );

    // Widget splash colour wins over the theme field.
    let widget = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Fab::new(Md3IconId::Add)
            .splash_color(widget_splash)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world()
            .entity(widget)
            .get::<Fab>()
            .expect("fab spec")
            .splash_color,
        Some(widget_splash)
    );
}

/// WP-24-6/B02 (segmented): the segmented theme's style fills the
/// flat segment style slots per selection state, and its icon size
/// drives the leading slot.
#[test]
fn segmented_theme_fills_style_slots() {
    let fill = Color::srgb_u8(0xAA, 0xAA, 0x10);
    let fg = Color::srgb_u8(0x10, 0xAA, 0xAA);
    let widget_fill = Color::srgb_u8(0x55, 0x55, 0x55);

    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.segmented_button_theme = Some(Md3SegmentedButtonThemeData {
            style: Some(
                Md3ButtonStyle::empty()
                    .background_color(fill)
                    .foreground_color(fg)
                    .icon_size_dp(26.0),
            ),
            ..Md3SegmentedButtonThemeData::default()
        });
    }

    let group = spawn_widget(&mut app, |commands, parent, theme| {
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment_with_icon(Md3IconId::Schedule, "Week")
            .selected([0])
            .spawn(commands, parent, theme)
    });
    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("segmented spec")
        .items
        .clone();
    let surfaces: Vec<Color> = items
        .iter()
        .map(|item| {
            let surface = app
                .world()
                .entity(*item)
                .get::<Md3SegmentItem>()
                .expect("segment item")
                .surface;
            app.world()
                .entity(surface)
                .get::<BackgroundColor>()
                .expect("surface fill")
                .0
        })
        .collect();
    assert_eq!(
        surfaces,
        vec![fill, fill],
        "a constant background property paints selected and unselected \
         segments alike (Flutter merged-resolver semantics)"
    );
    // Leading slot of the icon segment takes the theme icon size.
    let icon_item = items[1];
    let slot = app
        .world()
        .entity(icon_item)
        .get::<Md3SegmentItem>()
        .expect("segment item")
        .icon_entity
        .expect("icon slot");
    assert_eq!(
        app.world()
            .entity(slot)
            .get::<Node>()
            .expect("slot node")
            .width,
        Val::Px(26.0)
    );

    // Widget style field wins over the theme field.
    let widget_group = spawn_widget(&mut app, |commands, parent, theme| {
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .selected_container_color(widget_fill)
            .segment("Day")
            .selected([0])
            .spawn(commands, parent, theme)
    });
    let first = app
        .world()
        .entity(widget_group)
        .get::<SegmentedButton>()
        .expect("segmented spec")
        .items[0];
    let surface = app
        .world()
        .entity(first)
        .get::<Md3SegmentItem>()
        .expect("segment item")
        .surface;
    assert_eq!(
        app.world()
            .entity(surface)
            .get::<BackgroundColor>()
            .expect("surface fill")
            .0,
        widget_fill
    );
}

/// WP-24-6/B02 (toggle): the toggle-buttons theme resolves content,
/// fill, border, and text style under the widget defaults.
#[test]
fn toggle_buttons_theme_resolves() {
    let unselected = Color::srgb_u8(0x11, 0x11, 0x11);
    let selected = Color::srgb_u8(0x22, 0x22, 0x22);
    let fill = Color::srgb_u8(0x33, 0x33, 0x33);

    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.toggle_buttons_theme = Some(Md3ToggleButtonsThemeData {
            color: Some(unselected),
            selected_color: Some(selected),
            fill_color: Some(fill),
            border_width_dp: Some(3.0),
            text_style: Some(TypeScaleToken::TitleSmall),
            ..Md3ToggleButtonsThemeData::default()
        });
    }

    let group = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ToggleButtons::new()
            .item("A")
            .item_selected(true)
            .item("B")
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world()
            .entity(group)
            .get::<Node>()
            .expect("root node")
            .border
            .left,
        Val::Px(3.0),
        "theme borderWidth paints the frame"
    );
    let cells = children_of(&app, group);
    let contents: Vec<Color> = cells
        .iter()
        .map(|cell| {
            let label = app
                .world()
                .entity(*cell)
                .get::<bevy_ui_material::Md3ToggleButtonCell>()
                .expect("toggle cell")
                .label_entity
                .expect("label entity");
            app.world()
                .entity(label)
                .get::<bevy::text::TextColor>()
                .expect("label colour")
                .0
        })
        .collect();
    assert_eq!(contents, vec![selected, unselected]);
    let fills: Vec<Color> = cells
        .iter()
        .map(|cell| {
            let surface = app
                .world()
                .entity(*cell)
                .get::<bevy_ui_material::Md3ToggleButtonCell>()
                .expect("toggle cell")
                .surface;
            app.world()
                .entity(surface)
                .get::<BackgroundColor>()
                .expect("surface fill")
                .0
        })
        .collect();
    assert_eq!(fills, vec![fill, Color::NONE]);
    // Theme text style drives the label token (Flutter
    // `toggleButtonsTheme.textStyle`, `toggle_buttons.dart:758-759`;
    // the default here is bodyMedium, the theme pins titleSmall).
    let label = app
        .world()
        .entity(cells[0])
        .get::<bevy_ui_material::Md3ToggleButtonCell>()
        .expect("toggle cell")
        .label_entity
        .expect("label entity");
    assert_eq!(
        app.world()
            .entity(label)
            .get::<ThemeTypography>()
            .expect("label typography")
            .0,
        TypeScaleToken::TitleSmall
    );
}

/// WP-24-6: `Md3Theme::lerp` folds the button theme fields (Flutter
/// `ThemeData.lerp` per-theme counterparts): style colours blend,
/// dp slots blend, endpoints stay verbatim.
#[test]
fn md_theme_lerp_blends_button_theme_fields() {
    let mut from = Md3Theme::default();
    from.filled_button_theme = Some(Md3FilledButtonThemeData {
        style: Some(
            Md3ButtonStyle::empty()
                .icon_color(Color::srgb(0.0, 0.0, 0.0))
                .corner_radius_dp(4.0),
        ),
    });
    from.toggle_buttons_theme = Some(Md3ToggleButtonsThemeData {
        border_width_dp: Some(2.0),
        ..Md3ToggleButtonsThemeData::default()
    });
    from.floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        focused_elevation: Some(ElevationLevel::Level0),
        ..Md3FloatingActionButtonThemeData::default()
    });
    let mut to = Md3Theme::default();
    to.filled_button_theme = Some(Md3FilledButtonThemeData {
        style: Some(
            Md3ButtonStyle::empty()
                .icon_color(Color::srgb(1.0, 1.0, 1.0))
                .corner_radius_dp(28.0),
        ),
    });
    to.toggle_buttons_theme = Some(Md3ToggleButtonsThemeData {
        border_width_dp: Some(6.0),
        ..Md3ToggleButtonsThemeData::default()
    });
    to.floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        focused_elevation: Some(ElevationLevel::Level4),
        ..Md3FloatingActionButtonThemeData::default()
    });

    assert_eq!(
        from.clone().lerp(to.clone(), 0.0).filled_button_theme,
        from.filled_button_theme
    );
    assert_eq!(
        from.clone().lerp(to.clone(), 1.0).filled_button_theme,
        to.filled_button_theme
    );

    let mid = from.lerp(to, 0.5);
    let style = mid
        .filled_button_theme
        .expect("mid filled theme")
        .style
        .expect("mid style");
    assert_eq!(style.icon_color, Some(Color::srgb(0.5, 0.5, 0.5)));
    assert_eq!(style.corner_radius_dp, Some(16.0));
    assert_eq!(
        mid.toggle_buttons_theme
            .expect("mid toggle theme")
            .border_width_dp,
        Some(4.0),
        "borderWidth blends 2 -> 6 dp linearly"
    );
    assert_eq!(
        mid.floating_action_button_theme
            .expect("mid fab theme")
            .focused_elevation,
        Some(ElevationLevel::Level2),
        "focused elevation 0 -> 8 dp at t = 0.5 is 4 dp: nearest Level2"
    );
}

/// WP-24-6/B01: `enableFeedback` gates the foundation
/// `FeedbackRequested` event at the `Activate` point (Flutter
/// `ButtonStyle.enableFeedback`, `button_style_button.dart:451-452`).
#[test]
fn enable_feedback_gates_the_feedback_request() {
    use bevy::ecs::observer::On;
    use bevy_ui_foundation::FeedbackRequested;
    use bevy_ui_material::core::events::Activate;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let mut app = test_app();
    let requests = Arc::new(AtomicUsize::new(0));

    let enabled = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("On").spawn(commands, parent, theme)
    });
    let sink = Arc::clone(&requests);
    app.world_mut()
        .entity_mut(enabled)
        .observe(move |_: On<FeedbackRequested>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    app.world_mut().trigger(Activate { entity: enabled });
    app.update();
    assert_eq!(requests.load(Ordering::SeqCst), 1);

    let disabled = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("Off")
            .style(Md3ButtonStyle::empty().enable_feedback(false))
            .spawn(commands, parent, theme)
    });
    let sink = Arc::clone(&requests);
    app.world_mut()
        .entity_mut(disabled)
        .observe(move |_: On<FeedbackRequested>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    app.world_mut().trigger(Activate { entity: disabled });
    app.update();
    assert_eq!(
        requests.load(Ordering::SeqCst),
        1,
        "enableFeedback = false suppresses the request"
    );
}

/// WP-26-11/MAT-01: the M2 `ButtonThemeData` fills the common button
/// below the variant themes — `height`/`minWidth` become the spec
/// minima (36/88 dp defaults are the Flutter constructor values,
/// here explicit), `buttonColor` paints the resting fill via the
/// style's per-state background slot.
#[test]
fn button_theme_fills_common_button_below_variant_themes() {
    use bevy_ui_material::Md3ButtonThemeData;

    let fill = Color::srgb_u8(0xAA, 0x10, 0x10);
    let mut app = test_app();
    let mut theme = Md3Theme::default().with_visual_density(Md3VisualDensity::STANDARD);
    theme.button_theme = Some(Md3ButtonThemeData {
        height_dp: Some(36.0),
        min_width_dp: Some(88.0),
        button_color: Some(fill),
        ..Md3ButtonThemeData::default()
    });
    app.insert_resource(theme);
    let button = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("Go").spawn(commands, parent, theme)
    });
    assert_eq!(painted_bg(&app, button), fill, "buttonColor fill");
    let painted_node = app
        .world()
        .entity(painted_of(&app, button))
        .get::<Node>()
        .expect("node");
    assert_eq!(
        painted_node.min_height,
        Val::Px(36.0),
        "ButtonThemeData.height fills the minimum height (standard density delta 0)"
    );
    assert_eq!(painted_node.min_width, Val::Px(88.0));
}

/// WP-26-11/MAT-03: button repaint follows the transitional blend
/// instead of snapping to the installed target. A running
/// `Md3ThemeTransition` pre-advanced to its raw midpoint (frozen
/// clock, so every frame publishes the same `Md3Theme::lerp`
/// blend) drives the effective theme; the style's zero palette
/// duration makes the repaint settle in-frame. The elevated fill
/// is the blended scheme's `surfaceContainerLow`, distinct from
/// the dark target's.
#[test]
fn button_paint_blends_transitional_theme_instead_of_snapping() {
    use bevy_ui_material::SemanticToken;
    use bevy_ui_material::ThemeMode;
    use bevy_ui_material::foundations::theme_transition::Md3ThemeTransition;

    let mut app = test_app();
    let light = Md3Theme::default()
        .with_mode(ThemeMode::Light)
        .with_seed_color(Color::srgb_u8(0x67, 0x50, 0xA4))
        .with_visual_density(Md3VisualDensity::STANDARD)
        .with_reduced_motion(true);
    let dark = Md3Theme::default()
        .with_mode(ThemeMode::Dark)
        .with_seed_color(Color::srgb_u8(0x00, 0x80, 0x40))
        .with_visual_density(Md3VisualDensity::STANDARD)
        .with_reduced_motion(true);
    // Reduced-motion endpoints make the *blend* carry reduced
    // motion (palette repaints settle in-frame); the explicit
    // 10 s duration keeps the transition running at its midpoint
    // under the frozen clock instead of snapping finished.
    let mut transition = Md3ThemeTransition::between_themes_with_duration(&light, &dark, 0.2)
        .with_duration_secs(10.0);
    transition.advance(5.0);
    let mid = transition
        .current_theme()
        .expect("running transition publishes a blend");
    let expected = mid.color_scheme().color(SemanticToken::SurfaceContainerLow);
    let target_fill = dark
        .color_scheme()
        .color(SemanticToken::SurfaceContainerLow);
    assert_ne!(expected, target_fill, "fixture endpoints must differ");

    app.insert_resource(dark);
    app.insert_resource(transition);
    let mut style = Md3ButtonStyle::empty();
    style.animation_duration_secs = Some(0.0);
    let button = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("Go")
            .variant(Md3ButtonVariant::Elevated)
            .style(style)
            .spawn(commands, parent, theme)
    });
    app.update();
    app.update();
    assert_eq!(
        painted_bg(&app, button),
        expected,
        "elevated fill follows the transitional blend, not the target"
    );
}
