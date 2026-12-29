//! WP-14 (C57-C60, C63) text-input tests, split from `text_fields` to
//! stay under the 1,000-line limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use bevy::app::App;
use bevy::asset::AssetId;
use bevy::color::Alpha;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{Rect, Vec2};
use bevy::prelude::Node;
use bevy::text::{
    GlyphAtlasInfo, PositionedGlyph, TextColor, TextFont, TextLayout, TextLayoutInfo,
};
use bevy::ui::{BackgroundColor, ComputedNode, Display, Val};
use bevy::ui_widgets::Activate;
use bevy_ui_cupertino::components::text_inputs::{
    CLEAR_BUTTON_COLOR, CupertinoOverlayVisibilityMode, CupertinoSearchSuffixTapBehavior,
    CupertinoSearchTextField, CupertinoSearchTextFieldIcon, CupertinoTextAlign, CupertinoTextField,
    CupertinoTextFieldCaret, CupertinoTextFieldClearButton, CupertinoTextFieldPrefixText,
    CupertinoTextFieldState, CupertinoTextFieldSuffixText, CupertinoTextFieldValueText,
    CupertinoTextSelectionActionKind, CupertinoTextSelectionToolbar,
    CupertinoTextSelectionToolbarButton, CupertinoTextSelectionToolbarButtonState,
    CupertinoTextSelectionToolbarDivider, TEXT_FIELD_BACKGROUND_COLOR,
    TEXT_SELECTION_TOOLBAR_PRESSED_COLOR,
};
use bevy_ui_cupertino::foundation::TextScaler;
use bevy_ui_cupertino::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};
use bevy_ui_cupertino::foundations::theme::{
    CupertinoTextDirection, CupertinoTextStyle, CupertinoThemeData,
};

use super::common::{
    component_of, entities, node as node_of, single, spawn_widget, text_content,
    text_inputs_test_app, theme as current_theme, tick,
};
use super::{Captured, capture_events, keyboard, toolbar_button, write_key};

/// Clones the background colour of `entity`.
fn background_of(app: &App, entity: Entity) -> Color {
    component_of::<BackgroundColor>(app, entity).0
}
// ── WP-14 (C57-C60, C63) ────────────────────────────────────────────────

/// Icon entity inside the clear button of `app`.
fn clear_icon(app: &mut App) -> Entity {
    let button = single::<CupertinoTextFieldClearButton>(app);
    app.world()
        .get::<bevy::ecs::hierarchy::Children>(button)
        .expect("clear button children")
        .iter()
        .next()
        .copied()
        .expect("clear icon child")
}

#[test]
fn clear_button_paints_the_f36e_circled_x_in_the_clear_colour() {
    // Flutter `text_field.dart:1317-1319`: `CupertinoIcons.clear_thick_circled`
    // (U+F36E) in `_kClearButtonColor` (0x33…), not the plain f404 cross in
    // `secondaryLabel`.
    let mut app = text_inputs_test_app();
    let _root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("x")
            .clear_button_mode(CupertinoOverlayVisibilityMode::Always)
            .spawn(commands, parent, theme)
    });
    app.update();
    let icon = clear_icon(&mut app);
    assert_eq!(
        component_of::<CupertinoIconGlyph>(&app, icon).0,
        CupertinoIcon::ClearThickCircled
    );
    assert_eq!(
        text_content(&app, icon).expect("icon text"),
        "\u{f36e}",
        "circled-x codepoint from icons.dart:787-791"
    );
    // The translucent clear glyph is exact-solved against the
    // field surface at spawn (white), landing on Flutter's sRGB
    // blend there.
    let theme = current_theme(&app);
    let solved_clear = CLEAR_BUTTON_COLOR
        .solved_against_backdrop(&TEXT_FIELD_BACKGROUND_COLOR, |fg, bg, _brightness| {
            bevy_ui_cupertino::foundation::srgb_exact_color(fg, bg, fg.alpha())
        });
    assert_eq!(
        component_of::<TextColor>(&app, icon).0,
        theme.resolved_color(&solved_clear)
    );
}

#[test]
fn search_suffix_paints_the_xmark_circle_fill_glyph() {
    // Flutter `search_field.dart:132`: the suffix icon defaults to
    // `CupertinoIcons.xmark_circle_fill` (also U+F36E).
    let mut app = text_inputs_test_app();
    let _root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new()
            .query("do")
            .spawn(commands, parent, theme)
    });
    app.update();
    let icon = clear_icon(&mut app);
    assert_eq!(
        component_of::<CupertinoIconGlyph>(&app, icon).0,
        CupertinoIcon::XmarkCircleFill
    );
    assert_eq!(text_content(&app, icon).expect("icon text"), "\u{f36e}");
}

#[test]
fn prefix_suffix_modes_and_the_suffix_or_clear_fallback() {
    use CupertinoOverlayVisibilityMode::{Always, Never, WhileEditing};
    // Flutter `text_field.dart:1383-1391`: a visible suffix wins; the
    // clear button is only the fallback when no suffix shows.
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("x")
            .prefix("P")
            .prefix_mode(WhileEditing)
            .suffix("S")
            .suffix_mode(Always)
            .clear_button_mode(WhileEditing)
            .spawn(commands, parent, theme)
    });
    let prefix = single::<CupertinoTextFieldPrefixText>(&mut app);
    let suffix = single::<CupertinoTextFieldSuffixText>(&mut app);
    let clear = single::<CupertinoTextFieldClearButton>(&mut app);
    app.update();
    assert_eq!(
        node_of(&app, prefix).display,
        Display::Flex,
        "has text: editing prefix shows"
    );
    assert_eq!(node_of(&app, suffix).display, Display::Flex);
    assert_eq!(
        node_of(&app, clear).display,
        Display::None,
        "visible suffix suppresses the clear fallback"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .suffix_mode = Never;
    app.update();
    assert_eq!(node_of(&app, suffix).display, Display::None);
    assert_eq!(
        node_of(&app, clear).display,
        Display::Flex,
        "hidden suffix falls back to the clear button"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .set_value("");
    app.update();
    assert_eq!(
        node_of(&app, prefix).display,
        Display::None,
        "empty text hides a while-editing prefix"
    );
}

#[test]
fn autofocus_claims_focus_once_at_spawn() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .autofocus(true)
            .spawn(commands, parent, theme)
    });
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(root));
    assert!(component_of::<CupertinoTextFieldState>(&app, root).focused);

    // The request is one-shot: moving focus away is not stolen back.
    let other = app.world_mut().spawn(Node::default()).id();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(other, FocusCause::Navigated);
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(other));

    // A disabled autofocus field never focuses.
    let mut app = text_inputs_test_app();
    let _root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .disabled(true)
            .autofocus(true)
            .spawn(commands, parent, theme)
    });
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), None);
}

#[test]
fn multiline_enter_inserts_a_newline_and_single_line_enter_submits() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let multi = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("a")
            .max_lines(None)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(multi, FocusCause::Navigated);
    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, multi).value,
        "a\n",
        "multiline Enter inserts the newline (C59)"
    );
    assert!(
        app.world().resource::<Captured>().submitted.is_empty(),
        "multiline Enter never submits"
    );

    let single_line = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(single_line, FocusCause::Navigated);
    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();
    assert_eq!(
        app.world().resource::<Captured>().submitted,
        vec![single_line],
        "single-line Enter still submits"
    );
}

#[test]
fn value_font_follows_the_theme_text_style() {
    // C60: the body size comes from `theme.text_theme.text`, not the
    // hard-coded 17.
    let mut app = text_inputs_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_theme
        .text = CupertinoTextStyle::new(21.0, 400, -0.41);
    let _root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("hi")
            .spawn(commands, parent, theme)
    });
    let value = single::<CupertinoTextFieldValueText>(&mut app);
    app.update();
    assert_eq!(
        component_of::<TextFont>(&app, value).font_size,
        bevy::text::FontSize::Px(21.0)
    );
}

#[test]
fn value_font_holds_under_no_scaling_and_follows_on_removal() {
    // WP-3 rollout: a subtree `noScaling` scaler
    // (`painting/text_scaler.dart:32`) holds the value (and span)
    // font at its authored size against theme scale 2.0; removing
    // the scaler re-scales on the next frame (removal drain dues
    // the owner repaint).
    let mut app = text_inputs_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    let theme = current_theme(&app);
    let held = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((TextScaler::no_scaling(), Node::default()))
            .id()
    };
    let _root = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new()
            .value("hi")
            .spawn(&mut commands, held, &theme)
    };
    app.world_mut().flush();
    let value = single::<CupertinoTextFieldValueText>(&mut app);
    app.update();
    assert_eq!(
        component_of::<TextFont>(&app, value).font_size,
        bevy::text::FontSize::Px(17.0),
        "noScaling holds the authored size at theme scale 2.0"
    );

    app.world_mut().entity_mut(held).remove::<TextScaler>();
    app.update();
    assert_eq!(
        component_of::<TextFont>(&app, value).font_size,
        bevy::text::FontSize::Px(34.0),
        "scaler removal re-scales to the ambient factor"
    );
}

#[test]
fn text_align_and_direction_resolve_the_justification() {
    // C59: logical Start flips to the physical right in RTL.
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("hi")
            .text_direction(CupertinoTextDirection::Rtl)
            .spawn(commands, parent, theme)
    });
    let value = single::<CupertinoTextFieldValueText>(&mut app);
    app.update();
    assert_eq!(
        component_of::<TextLayout>(&app, value).justify,
        bevy::text::Justify::Right,
        "RTL start aligns right"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .text_align = CupertinoTextAlign::End;
    app.update();
    assert_eq!(
        component_of::<TextLayout>(&app, value).justify,
        bevy::text::Justify::Left,
        "RTL end aligns left"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .text_align = CupertinoTextAlign::Center;
    app.update();
    assert_eq!(
        component_of::<TextLayout>(&app, value).justify,
        bevy::text::Justify::Center
    );
}

#[test]
fn search_prefix_icon_shrinks_at_scaled_30_while_focused() {
    // Flutter `search_field.dart:521,536-538`: a scaled item size >= 30
    // hides the prefix icon while focused (`_kMaxPrefixIconSize`).
    // WP-14/C50: the hide is a size-0 shrink (Flutter sets the icon
    // theme size to 0.0), not `Display::None` — the 6 dp start inset
    // stays reserved.
    let mut app = text_inputs_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new().spawn(commands, parent, theme)
    });
    let icons = entities::<CupertinoSearchTextFieldIcon>(&mut app);
    assert_eq!(icons.len(), 2, "prefix and suffix icons are marked");
    let prefix = icons
        .into_iter()
        .find(|entity| component_of::<CupertinoSearchTextFieldIcon>(&app, *entity).prefix)
        .expect("prefix icon");
    app.update();
    assert_eq!(
        component_of::<TextFont>(&app, prefix).font_size,
        bevy::text::FontSize::Px(40.0),
        "20 dp item at text scale 2.0"
    );
    assert_eq!(
        node_of(&app, prefix).display,
        Display::Flex,
        "unfocused shows"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    app.update();
    assert_eq!(
        node_of(&app, prefix).display,
        Display::Flex,
        "focused at scaled 40 >= 30 stays in layout on the size-0 shrink path"
    );
    assert_eq!(
        node_of(&app, prefix).width,
        Val::Px(0.0),
        "the prefix icon shrinks to zero width (Flutter icon size 0.0)"
    );
    assert_eq!(
        component_of::<TextFont>(&app, prefix).font_size,
        bevy::text::FontSize::Px(0.0),
        "and to a zero glyph size"
    );
}

#[test]
fn search_custom_suffix_tap_emits_instead_of_clearing() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new()
            .query("do")
            .on_suffix_tap(CupertinoSearchSuffixTapBehavior::Custom)
            .spawn(commands, parent, theme)
    });
    app.update();
    let clear = single::<CupertinoTextFieldClearButton>(&mut app);
    app.world_mut().trigger(Activate { entity: clear });
    app.update();
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "do",
        "custom suffix tap leaves the text alone"
    );
    assert_eq!(app.world().resource::<Captured>().suffix_tapped, vec![root]);
    assert_eq!(
        app.world().resource::<Captured>().changed,
        Vec::<(Entity, String)>::new(),
        "custom suffix tap emits no change event"
    );
}

#[test]
fn toolbar_height_derives_from_the_button_padding() {
    // C63: Flutter pads toolbar buttons by 18 dp vertically; the height
    // follows the padding instead of a fixed 44.
    let anchor = Rect::from_corners(Vec2::new(100.0, 200.0), Vec2::new(180.0, 220.0));
    let toolbar = CupertinoTextSelectionToolbar::new(anchor);
    assert_eq!(toolbar.effective_button_height(), 54.0, "2*18 + 15*1.2");
    assert_eq!(
        toolbar.button_padding_y(28.0).effective_button_height(),
        74.0,
        "derived height follows the vertical padding"
    );

    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor).spawn(commands, parent, theme)
    });
    assert_eq!(node_of(&app, root).height, Val::Px(54.0));
    let button = entities::<CupertinoTextSelectionToolbarButton>(&mut app)
        .into_iter()
        .next()
        .expect("toolbar button");
    assert_eq!(
        node_of(&app, button).padding.top,
        Val::Px(18.0),
        "Flutter `_kToolbarButtonPadding` vertical"
    );
}

#[test]
fn toolbar_anchor_clamps_to_the_screen_padding() {
    // C63: `kToolbarScreenPadding` is 8 dp on every edge.
    let anchor = Rect::from_corners(Vec2::new(0.0, 10.0), Vec2::new(10.0, 30.0));
    let toolbar = CupertinoTextSelectionToolbar::new(anchor).screen_size(Vec2::new(200.0, 200.0));
    assert_eq!(
        toolbar.anchor_point().x,
        8.0,
        "centre 5 clamps to the 8 dp edge"
    );
    assert_eq!(
        toolbar.anchor_origin().y,
        8.0,
        "above-anchor origin above the screen clamps to 8 dp"
    );
}

#[test]
fn toolbar_buttons_paint_pressed_and_disabled_states() {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerPress, PointerRelease};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};

    let mut app = text_inputs_test_app();
    let field = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("secret")
            .secure(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    let anchor = Rect::from_corners(Vec2::new(100.0, 200.0), Vec2::new(180.0, 220.0));
    let _toolbar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor).spawn(commands, parent, theme)
    });
    app.update();
    // WP-5/A-07: the bundled foundation opacity propagation dims the
    // toolbar subtree by its entry opacity; settle the entry
    // animation before reading painted colours.
    for _ in 0..25 {
        tick(&mut app, Duration::from_millis(100));
    }

    // Secure fields disable Copy/Cut: the button state and its label
    // (inactive grey, Flutter toolbar-button disabled painting) agree.
    let copy = toolbar_button(&mut app, CupertinoTextSelectionActionKind::Copy);
    let copy_state = component_of::<CupertinoTextSelectionToolbarButtonState>(&app, copy);
    assert!(copy_state.disabled, "secure Copy is disabled");
    let copy_label = app
        .world()
        .get::<bevy::ecs::hierarchy::Children>(copy)
        .expect("copy label child")
        .iter()
        .next()
        .copied()
        .expect("copy label");
    assert_eq!(
        component_of::<TextColor>(&app, copy_label).0,
        current_theme(&app).resolved_color(&CupertinoColors::INACTIVE_GRAY)
    );

    // Paste stays enabled on a secure field and paints the pressed colour
    // (`_kToolbarPressedColor`, 0x10 alpha) while held.
    let paste = toolbar_button(&mut app, CupertinoTextSelectionActionKind::Paste);
    assert!(!component_of::<CupertinoTextSelectionToolbarButtonState>(&app, paste).disabled);
    let pointer = Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(120.0, 210.0),
        },
    );
    let hit = HitData::new(paste, 0.0, None, None);
    app.world_mut().trigger(PointerPress {
        entity: paste,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit.clone(),
        count: 1,
    });
    app.update();
    assert_eq!(
        background_of(&app, paste),
        current_theme(&app).resolved_color(&TEXT_SELECTION_TOOLBAR_PRESSED_COLOR)
    );
    app.world_mut().trigger(PointerRelease {
        entity: paste,
        pointer,
        button: PointerButton::Primary,
        hit,
    });
    app.update();
    assert_eq!(
        background_of(&app, paste),
        Color::NONE,
        "release clears the paint"
    );

    // Divider width follows the C50 hairline from the computed inverse
    // scale factor (0.5 at UI scale 2).
    let divider = entities::<CupertinoTextSelectionToolbarDivider>(&mut app)
        .into_iter()
        .next()
        .expect("toolbar divider");
    app.world_mut().entity_mut(divider).insert(ComputedNode {
        inverse_scale_factor: 0.5,
        ..ComputedNode::default()
    });
    app.update();
    assert_eq!(node_of(&app, divider).width, Val::Px(0.5));
}

#[test]
fn caret_height_follows_the_laid_out_line_and_cursor_paint_state() {
    // C58: `cursorHeight` null sizes the caret to the text line height;
    // colour and radius come from the state fields.
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("hi")
            .spawn(commands, parent, theme)
    });
    let caret = single::<CupertinoTextFieldCaret>(&mut app);
    let value = single::<CupertinoTextFieldValueText>(&mut app);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);

    let layout = TextLayoutInfo {
        scale_factor: 1.0,
        glyphs: (0..2_u16)
            .map(|index| PositionedGlyph {
                position: Vec2::new(10.0_f32.mul_add(f32::from(index), 5.0), 15.0),
                atlas_info: GlyphAtlasInfo {
                    texture: AssetId::default(),
                    rect: Rect::new(0.0, 0.0, 10.0, 30.0),
                    offset: Vec2::ZERO,
                    is_alpha_mask: false,
                },
                section_index: 0,
                line_index: 0,
            })
            .collect(),
        size: Vec2::new(110.0, 30.0),
        ..TextLayoutInfo::default()
    };
    let computed = ComputedNode {
        size: Vec2::new(110.0, 30.0),
        content_size: Vec2::new(110.0, 30.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    };
    app.world_mut().entity_mut(value).insert((layout, computed));
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        node_of(&app, caret).height,
        Val::Px(32.0),
        "caret height is the 30 dp laid-out line plus the 2 dp iOS bonus"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .cursor_height_dp = Some(12.0);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        node_of(&app, caret).height,
        Val::Px(14.0),
        "explicit height wins, plus the 2 dp iOS bonus"
    );

    let mut state = component_of::<CupertinoTextFieldState>(&app, root);
    state.cursor_color = Some(CupertinoDynamicColor::new(Color::srgb(1.0, 0.0, 0.0)));
    state.cursor_radius_dp = 5.0;
    *app.world_mut()
        .get_mut::<CupertinoTextFieldState>(root)
        .expect("field state") = state;
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        background_of(&app, caret),
        current_theme(&app).resolved_color(&CupertinoDynamicColor::new(Color::srgb(1.0, 0.0, 0.0)))
    );
    assert_eq!(
        node_of(&app, caret).border_radius.top_left.x,
        Val::Px(5.0),
        "cursorRadius paints on the caret node"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .show_cursor = Some(false);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        node_of(&app, caret).display,
        Display::None,
        "showCursor=false hides the caret even while focused"
    );
}
