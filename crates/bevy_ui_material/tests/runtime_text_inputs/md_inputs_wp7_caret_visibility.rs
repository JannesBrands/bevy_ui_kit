//! md-inputs WP-7 acceptance tests (`plans/md-inputs.md` WP-7,
//! T09 Stufe 1: caret visibility in single-line text fields).
//!
//! Flutter references: `widgets/editable_text.dart:1751-1763`
//! (`scrollPadding = EdgeInsets.all(20.0)`), `:4644-4690`
//! (`showCaretOnScreen` inflates the caret rect by `scrollPadding`
//! and minimally reveals it; with animation the duration is
//! 100 ms `fastOutSlowIn` — Stufe 1 jumps instantly instead, the
//! documented simplification), `material/text_field.dart:279-282`
//! (single-line fields scroll horizontally, never wrap).
//!
//! The reveal runs through the driver that owns the painted
//! glyph shift per mode: headless the Md3 scroll-view
//! `ScrollPosition` (with the native `EditableText` viewport
//! pinned to zero so Bevy's layout reveal cannot double-shift),
//! native Bevy's own viewport reveal with its margin fraction
//! harmonised to the same absolute 20 px.

use super::common::{field_state, settle, spawn_ui, test_app, test_app_with_ui};
use super::md_inputs_wp1_native_sync::native_app;
use super::{find_marked, focus, with_field_state};

use bevy::app::App;
use bevy::camera::visibility::Visibility;
use bevy::color::Alpha as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input_focus::FocusCause;
use bevy::math::Vec2;
use bevy::text::{ComputedTextBlock, EditableText, TextFont, TextLayoutInfo};
use bevy::ui::{
    BackgroundColor, ComputedNode, ComputedStackIndex, Node, RelativeCursorPosition,
    ScrollPosition, UiGlobalTransform, Val,
};
use bevy_ui_foundation::{
    IntoUiElement, ScrollView, ScrollViewState, SelectionHandle, SelectionHandleSide, TextAffinity,
    TextLayoutMetrics,
};

use bevy_ui_material::components::text_inputs::{
    Md3NativeTextInput, Md3Search, Md3SearchState, Md3TextField, Md3TextFieldCaret,
    Md3TextFieldSelectionBlock, Md3TextFieldState, Md3TextFieldValueScrollView,
    Md3TextFieldValueText,
};

const LONG_VALUE: &str = "alpha beta gamma delta epsilon zeta eta theta";
/// Flutter `scrollPadding` default (`editable_text.dart:1751-1763`).
const SCROLL_PADDING_DP: f32 = 20.0;
/// Caret width used by the reveal (`cursorWidth` default 2.0,
/// `text_field.dart:291-293`).
const CARET_WIDTH_DP: f32 = 2.0;
const EPS: f32 = 0.75;

/// Spawns a shaped field (real `UiPlugin`, Roboto fixture font) in
/// a 200 px parent, mirroring `visual_navigation::shaped_field`.
fn shaped_field(app: &mut App, max_lines: usize, value: &str, obscure: bool) -> Entity {
    let font = roboto(app);
    let theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(200.0),
                ..Node::default()
            })
            .id();
        let mut spawned = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|child| {
            spawned = Md3TextField::new("Notes")
                .value(value)
                .obscure_text(obscure)
                .max_lines(max_lines)
                .selection_handles(true)
                .spawn(child, &theme);
        });
        spawned
    };
    app.world_mut().flush();
    app.world_mut()
        .entity_mut(field)
        .get_mut::<Node>()
        .expect("field node")
        .width = Val::Px(200.0);
    let value_entity = marked::<Md3TextFieldValueText>(app, field);
    use_font(app, value_entity, font);
    field
}

fn roboto(app: &mut App) -> bevy::asset::Handle<bevy::text::Font> {
    app.world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ))
}

fn use_font(app: &mut App, value_entity: Entity, font: bevy::asset::Handle<bevy::text::Font>) {
    let mut text_font = app
        .world()
        .get::<TextFont>(value_entity)
        .expect("value font")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(value_entity).insert(text_font);
    settle(app);
    settle(app);
}

fn marked<M: bevy::ecs::component::Component>(app: &App, field: Entity) -> Entity {
    find_marked::<M>(app, field).expect("marked descendant")
}

/// `(offset_x, ScrollPosition.x, viewport_x, content_x)` of the
/// field's single-line scroll wrapper.
fn scroll_geometry(app: &App, field: Entity) -> (f32, f32, f32, f32) {
    let scroll = marked::<Md3TextFieldValueScrollView>(app, field);
    let world = app.world();
    let state = world.get::<ScrollViewState>(scroll).expect("scroll state");
    let position = world.get::<ScrollPosition>(scroll).expect("scroll pos");
    (
        state.offset.x,
        position.0.x,
        state.viewport_extent.x,
        state.content_extent.x,
    )
}

/// Laid-out viewport width of the scroll wrapper (logical px).
fn viewport_width(app: &App, field: Entity) -> f32 {
    let scroll = marked::<Md3TextFieldValueScrollView>(app, field);
    let computed = app
        .world()
        .get::<ComputedNode>(scroll)
        .expect("scroll computed");
    computed.size().x * computed.inverse_scale_factor
}

/// `(metrics_width, caret_x)` for `grapheme` over the value's
/// shaped block, in logical px (test layouts run at scale 1).
fn metrics_caret(app: &App, field: Entity, grapheme: usize) -> (f32, f32) {
    let value_entity = marked::<Md3TextFieldValueText>(app, field);
    let world = app.world();
    let block = world
        .entity(value_entity)
        .get::<ComputedTextBlock>()
        .expect("shaped value block");
    let display = field_state(app, field).display_text();
    let metrics =
        TextLayoutMetrics::from_computed_text_block(block, &display).expect("value metrics");
    let caret = metrics
        .caret_position(grapheme, TextAffinity::Downstream)
        .expect("caret position");
    (metrics.width(), caret.x)
}

fn set_cursor(app: &mut App, field: Entity, byte: usize) {
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_cursor(byte);
}

/// X of the value scroll view within the content row the caret node
/// is inset from: Flutter's `inputGap` row padding (4 dp past the
/// 12 dp container padding) shifts the scroll view, and caret insets
/// are measured from the row's padding box, so metrics-relative
/// caret positions gain this origin.
fn caret_row_origin_x(app: &App, field: Entity) -> f32 {
    let scroll = marked::<Md3TextFieldValueScrollView>(app, field);
    let caret = marked::<Md3TextFieldCaret>(app, field);
    let row = app
        .world()
        .get::<ChildOf>(caret)
        .expect("caret parent")
        .parent();
    let left_edge = |app: &App, entity: Entity| {
        let node = app.world().get::<ComputedNode>(entity).expect("node");
        let transform = app
            .world()
            .get::<UiGlobalTransform>(entity)
            .expect("transform");
        let inverse = node.inverse_scale_factor;
        (node.size().x * 0.5).mul_add(-inverse, transform.translation.x * inverse)
    };
    left_edge(app, scroll) - left_edge(app, row)
}

fn native_editable(app: &App, field: Entity) -> (Vec2, Vec2, Vec2) {
    let value_entity = marked::<Md3TextFieldValueText>(app, field);
    let editable = app
        .world()
        .get::<EditableText>(value_entity)
        .expect("editable text");
    (
        editable.viewport.offset,
        editable.viewport.size,
        editable.cursor_margin,
    )
}

fn assert_close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() <= EPS,
        "{what}: expected {expected} +/- {EPS}, got {actual}"
    );
}

/// T09 headless: a long single-line value reveals the caret with
/// the 20 px padding (mid-field exact, end clamped to the legal
/// range), returns to zero at the start, and the native viewport
/// offset stays pinned at zero so the rendered glyphs are shifted
/// exactly once (by the Md3 `ScrollPosition`).
#[test]
fn headless_single_line_reveal_pads_caret_by_twenty_and_returns_home() {
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 1, LONG_VALUE, false);
    focus(&mut app, field, FocusCause::Navigated);

    // The headless pin itself: a manually seeded native viewport
    // offset must be consumed by the PostUpdate pin (proves the
    // system runs and is not probe-gated in this harness).
    {
        let value_entity = marked::<Md3TextFieldValueText>(&app, field);
        app.world_mut()
            .get_mut::<EditableText>(value_entity)
            .expect("editable text")
            .viewport
            .offset = Vec2::new(5.0, 0.0);
        settle(&mut app);
        assert_eq!(
            native_editable(&app, field).0,
            Vec2::ZERO,
            "seeded native offset pinned by the WP-7 PostUpdate system"
        );
    }

    // Mid-field grapheme 20 (byte 20, all-ASCII value): the reveal
    // rests the inflated caret rect exactly 20 px off the left
    // viewport edge.
    set_cursor(&mut app, field, 20);
    settle(&mut app);
    settle(&mut app);
    let (width, caret_x) = metrics_caret(&app, field, 20);
    let viewport = viewport_width(&app, field);
    let (offset, position, _, content) = scroll_geometry(&app, field);
    assert!(width > viewport, "fixture overflows the viewport");
    assert_close(content, width, "published content extent");
    assert!(offset > 0.0, "mid-field caret scrolls, offset {offset}");
    let caret_screen = caret_x - offset;
    assert!(
        caret_screen >= SCROLL_PADDING_DP - EPS
            && caret_screen + CARET_WIDTH_DP <= viewport - SCROLL_PADDING_DP + EPS,
        "caret inflated by 20px inside the viewport (screen {caret_screen}, viewport {viewport})"
    );
    assert_close(position, offset, "ScrollPosition mirrors the state offset");
    assert_eq!(
        native_editable(&app, field).0,
        Vec2::ZERO,
        "native viewport pinned to zero (no double shift)"
    );

    // End: the legal clamp wins (content - viewport), caret fully
    // inside the laid-out viewport.
    set_cursor(&mut app, field, LONG_VALUE.len());
    settle(&mut app);
    settle(&mut app);
    let (width, caret_x) = metrics_caret(&app, field, LONG_VALUE.len());
    let (offset, position, _, _) = scroll_geometry(&app, field);
    assert!(offset > 0.0, "caret at the end scrolls, offset {offset}");
    assert_close(
        offset,
        width - viewport,
        "end offset clamps to content - viewport",
    );
    assert_eq!(position, offset);
    assert!(
        caret_x - offset >= 0.0 && caret_x - offset <= viewport + EPS,
        "end caret boundary inside the viewport (2px width extends past the clamp)"
    );
    assert_eq!(native_editable(&app, field).0, Vec2::ZERO);

    // Home: everything returns to zero.
    set_cursor(&mut app, field, 0);
    settle(&mut app);
    settle(&mut app);
    let (offset, position, _, _) = scroll_geometry(&app, field);
    assert_eq!(offset, 0.0, "caret at the start unscrolled");
    assert_eq!(position, 0.0);
    assert_eq!(native_editable(&app, field).0, Vec2::ZERO);
}

/// T09 headless obscured: the reveal measures the *masked* display
/// text (one bullet per grapheme), never the raw value geometry.
#[test]
fn headless_obscured_single_line_reveal_uses_masked_metrics() {
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 1, LONG_VALUE, true);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    settle(&mut app);

    let display = field_state(&app, field).display_text();
    assert!(!display.contains("alpha"), "display is masked: {display}");
    let (width, caret_x) = metrics_caret(&app, field, LONG_VALUE.len());
    let viewport = viewport_width(&app, field);
    let (offset, _, _, content) = scroll_geometry(&app, field);
    assert!(offset > 0.0, "masked end caret scrolls, offset {offset}");
    assert_close(content, width, "masked content extent");
    assert_close(offset, width - viewport, "masked end offset clamps");
    assert!(
        caret_x - offset <= viewport + EPS,
        "masked end caret boundary inside the viewport"
    );
    assert_eq!(native_editable(&app, field).0, Vec2::ZERO);

    set_cursor(&mut app, field, 0);
    settle(&mut app);
    settle(&mut app);
    assert_eq!(
        scroll_geometry(&app, field).0,
        0.0,
        "masked home unscrolled"
    );
}

/// T09 native: with `TextInputPlugin` installed, Bevy's viewport
/// reveal owns the glyph shift; the Md3 pass harmonises its
/// margin fraction to the same absolute 20 px and must not also
/// drive `ScrollPosition` (double shift, broken click mapping).
#[test]
fn native_single_line_reveal_uses_twenty_px_margin_via_native_viewport() {
    let mut app = native_app();
    let field = shaped_field(&mut app, 1, LONG_VALUE, false);
    let value_entity = marked::<Md3TextFieldValueText>(&app, field);
    focus(&mut app, value_entity, FocusCause::Navigated);
    settle(&mut app);
    settle(&mut app);
    settle(&mut app);

    let viewport = viewport_width(&app, field);
    let (native_offset, native_size, margin) = native_editable(&app, field);
    assert!(viewport > 0.0, "scroll wrapper laid out");
    assert_close(
        margin.x,
        (SCROLL_PADDING_DP / viewport).clamp(0.0, 0.5),
        "native margin fraction for 20px at this viewport",
    );
    assert!(
        native_offset.x > 0.0,
        "native reveal at the end, {native_offset:?}"
    );
    assert_close(
        native_size.x,
        viewport,
        "native viewport tracks the wrapper width",
    );
    let (_, caret_x) = metrics_caret(&app, field, LONG_VALUE.len());
    assert!(
        caret_x - native_offset.x + CARET_WIDTH_DP <= native_size.x + EPS,
        "native end caret inside its viewport"
    );
    let (offset, position, _, _) = scroll_geometry(&app, field);
    assert_eq!(offset, 0.0, "Md3 wrapper stays out of the native reveal");
    assert_eq!(position, 0.0, "ScrollPosition untouched in native mode");

    // Mid-field: caret rests 20px off the right edge (reveal
    // region inset), home: native offset back to zero.
    set_cursor(&mut app, field, 20);
    settle(&mut app);
    settle(&mut app);
    settle(&mut app);
    let (native_offset, native_size, _) = native_editable(&app, field);
    let (_, caret_x) = metrics_caret(&app, field, 20);
    let screen = caret_x - native_offset.x;
    assert!(
        screen >= -EPS && screen + CARET_WIDTH_DP <= native_size.x - SCROLL_PADDING_DP + EPS,
        "native mid caret inside the 20px-inset region (screen {screen})"
    );

    set_cursor(&mut app, field, 0);
    settle(&mut app);
    settle(&mut app);
    settle(&mut app);
    assert_eq!(
        native_editable(&app, field).0.x,
        0.0,
        "native home unscrolled"
    );
}

/// T09 native obscured: the long masked value reveals through the
/// native buffer (masks only) with the caret inside the viewport.
#[test]
fn native_obscured_long_value_reveals_through_masked_buffer() {
    let mut app = native_app();
    let field = shaped_field(&mut app, 1, LONG_VALUE, true);
    let value_entity = marked::<Md3TextFieldValueText>(&app, field);
    focus(&mut app, value_entity, FocusCause::Navigated);
    settle(&mut app);
    settle(&mut app);
    settle(&mut app);

    let editable = app
        .world()
        .get::<EditableText>(value_entity)
        .expect("editable text");
    let buffer = editable.value().to_string();
    assert!(
        !buffer.contains("alpha"),
        "native buffer masked only: {buffer}"
    );
    assert_eq!(
        bevy_ui_foundation::text::grapheme_count(&buffer),
        LONG_VALUE.len(),
        "one mask grapheme per value grapheme"
    );
    let (native_offset, native_size, _) = native_editable(&app, field);
    assert!(
        native_offset.x > 0.0,
        "masked native reveal, {native_offset:?}"
    );
    let (_, caret_x) = metrics_caret(&app, field, LONG_VALUE.len());
    assert!(
        caret_x - native_offset.x + CARET_WIDTH_DP <= native_size.x + EPS,
        "masked native caret inside its viewport"
    );
}

/// T09: without shaped layout info (no `UiPlugin`) the reveal is
/// a no-op — offset and extents stay at their zero spawn values.
#[test]
fn without_layout_info_reveal_is_a_noop() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Notes")
            .value(LONG_VALUE)
            .max_lines(1)
            .spawn(parent, theme)
    });
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    settle(&mut app);

    let scroll = marked::<Md3TextFieldValueScrollView>(&app, field);
    let world = app.world();
    let state = world.get::<ScrollViewState>(scroll).expect("scroll state");
    let position = world.get::<ScrollPosition>(scroll).expect("scroll pos");
    assert_eq!(state.offset, Vec2::ZERO, "no layout, no reveal");
    assert_eq!(state.viewport_extent, Vec2::ZERO);
    assert_eq!(state.content_extent, Vec2::ZERO);
    assert_eq!(position.0, Vec2::ZERO);
}

/// T09: the single-line wrapper never swallows wheel input —
/// `NeverScrollable` physics forwards the notch to the outer
/// scroll view (Flutter `shouldAcceptUserOffset`, one line notch
/// = 53 px, `scrollable.dart:968`).
#[test]
fn wheel_over_single_line_field_scrolls_the_outer_view() {
    let mut app = test_app();
    app.add_message::<MouseWheel>();
    let outer = {
        let mut commands = app.world_mut().commands();
        ScrollView::horizontal()
            .extents(Vec2::new(200.0, 20.0), Vec2::new(600.0, 20.0))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    app.world_mut()
        .entity_mut(outer)
        .insert(RelativeCursorPosition {
            cursor_over: true,
            normalized: Some(Vec2::ZERO),
        });
    let theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let mut spawned = Entity::PLACEHOLDER;
        commands.entity(outer).with_children(|child| {
            spawned = Md3TextField::new("Notes")
                .value(LONG_VALUE)
                .spawn(child, &theme);
        });
        spawned
    };
    app.world_mut().flush();
    app.update();

    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 1.0,
        y: 0.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
    app.update();

    let outer_offset = app
        .world()
        .get::<ScrollViewState>(outer)
        .expect("outer state")
        .offset
        .x;
    assert_close(outer_offset, 53.0, "one notch moves the outer view by 53px");
    let scroll = marked::<Md3TextFieldValueScrollView>(&app, field);
    let world = app.world();
    assert_eq!(
        world
            .get::<ScrollViewState>(scroll)
            .expect("field state")
            .offset,
        Vec2::ZERO,
        "the field wrapper consumes nothing"
    );
    assert_eq!(
        world.get::<ScrollPosition>(scroll).expect("field pos").0,
        Vec2::ZERO
    );
}

/// T09/MAT-11 boundary (Stufe 1): flipping a spawned single-line
/// field to multiline at runtime resets the wrapper offset so the
/// wrapped text is not shifted out of view. (The reverse flip —
/// spawning the wrapper for a field born multiline — stays
/// spawn-shaped, as documented in `text_field.rs`.)
#[test]
fn runtime_flip_to_multiline_resets_the_scrolled_offset() {
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 1, LONG_VALUE, false);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    settle(&mut app);
    assert!(
        scroll_geometry(&app, field).0 > 0.0,
        "precondition: scrolled"
    );

    with_field_state(&mut app, field, |state| state.max_lines = 3);
    settle(&mut app);
    settle(&mut app);
    assert_eq!(field_state(&app, field).max_lines, 3, "flip precondition");

    let (offset, position, _, _) = scroll_geometry(&app, field);
    assert_eq!(offset, 0.0, "multiline flip resets the wrapper offset");
    assert_eq!(position, 0.0);
}

/// T09: a spawned multiline field gets no caret scroll wrapper
/// (vertical scrolling/`expands` are Stufe 2).
#[test]
fn multiline_spawn_has_a_vertical_caret_scroll_wrapper() {
    // WP-28-1/TXT-04 rest: multiline fields now carry a vertical
    // internal viewport capped to `max_lines` (previously they kept
    // the value in flow and macOS Home/End/Page were no-ops).
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 4, LONG_VALUE, false);
    let scroll = find_marked::<Md3TextFieldValueScrollView>(&app, field)
        .expect("multiline fields carry an internal vertical viewport");
    let state = app
        .world()
        .get::<ScrollViewState>(scroll)
        .expect("scroll state");
    assert_eq!(state.axis, bevy_ui_foundation::ScrollAxis::Vertical);
    let node = app.world().get::<Node>(scroll).expect("scroll node");
    assert!(node.max_height != Val::Auto, "viewport caps to max_lines");
}

/// T09 during IME composition (headless): the reveal follows the
/// caret *after* the preedit segment in display-text coordinates
/// instead of freezing until the commit.
#[test]
fn ime_preedit_reveals_the_composing_caret_headless() {
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, 1, LONG_VALUE, false);
    focus(&mut app, field, FocusCause::Navigated);
    set_cursor(&mut app, field, 0);
    settle(&mut app);
    settle(&mut app);
    assert_eq!(scroll_geometry(&app, field).0, 0.0, "precondition: home");

    // Latin preedit: the Roboto fixture has no CJK glyphs, so a
    // kana composition would shape to zero-width glyphs.
    let preedit = "z".repeat(40);
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .ime_preedit = Some(preedit.clone());
    settle(&mut app);
    settle(&mut app);
    settle(&mut app);

    let display = field_state(&app, field).display_text();
    let caret_grapheme = bevy_ui_foundation::text::grapheme_count(&preedit);
    let (_, caret_x) = metrics_caret(&app, field, caret_grapheme);
    assert_eq!(
        bevy_ui_foundation::text::grapheme_count(&display),
        caret_grapheme + LONG_VALUE.len(),
        "display splices the preedit at the caret"
    );
    let viewport = viewport_width(&app, field);
    let (offset, _, _, _) = scroll_geometry(&app, field);
    assert!(offset > 0.0, "composing caret is revealed, offset {offset}");
    let screen = caret_x - offset;
    assert!(
        screen >= SCROLL_PADDING_DP - EPS
            && screen + CARET_WIDTH_DP <= viewport - SCROLL_PADDING_DP + EPS,
        "composing caret inside the 20px-inset viewport (screen {screen}, viewport {viewport})"
    );
    // The painted Md3 caret node sits on the same display-space
    // boundary (proportional fallback would leave it near zero).
    let caret_entity = marked::<Md3TextFieldCaret>(&app, field);
    let node = app.world().get::<Node>(caret_entity).expect("caret node");
    assert_eq!(
        node.left,
        Val::Px(caret_row_origin_x(&app, field) + screen),
        "caret node follows the preedit end"
    );
    assert_eq!(native_editable(&app, field).0, Vec2::ZERO);
}

/// WP-30/MAT-33+TXT-30: `EditableText.visible_lines` must keep its
/// custom `ContentSize` after text measurement, including on a later
/// Text change, so a native multiline viewport stays capped to
/// `max_lines` rows instead of growing to the full wrapped text.
#[test]
fn native_multiline_viewport_stays_capped_to_visible_lines_after_text_change() {
    let mut app = native_app();
    let field = shaped_field(&mut app, 2, "one\ntwo\nthree\nfour\nfive", false);
    let value_entity = marked::<Md3TextFieldValueText>(&app, field);
    assert_eq!(
        app.world()
            .get::<EditableText>(value_entity)
            .expect("editable text")
            .visible_lines,
        Some(2.0),
        "the native multiline shell projects max_lines"
    );
    let line_height = {
        let world = app.world();
        let block = world
            .entity(value_entity)
            .get::<ComputedTextBlock>()
            .expect("shaped value block");
        let display = field_state(&app, field).display_text();
        let metrics =
            TextLayoutMetrics::from_computed_text_block(block, &display).expect("value metrics");
        metrics.lines()[0].height
    };
    let expected = 2.0 * line_height;
    assert_close(
        native_editable(&app, field).1.y,
        expected,
        "native multiline viewport capped to max_lines",
    );

    with_field_state(&mut app, field, |state| {
        let _ = state.set_value(field, "one\ntwo\nthree\nfour\nfive\nsix".to_owned());
    });
    settle(&mut app);
    settle(&mut app);
    assert_close(
        native_editable(&app, field).1.y,
        expected,
        "visible_lines cap survives a Text change",
    );
}

fn handles_of(app: &mut App, field: Entity) -> Vec<(Entity, SelectionHandle)> {
    let handles: Vec<_> = app
        .world_mut()
        .query::<(Entity, &SelectionHandle)>()
        .iter(app.world())
        .filter(|(_, handle)| handle.owner == field)
        .map(|(entity, handle)| (entity, *handle))
        .collect();
    assert_eq!(handles.len(), 2);
    handles
}

/// The kit paints the caret and the selection next to the native editor
/// too: Bevy paints its own only for entities with a `TextCursorStyle`.
#[test]
fn native_fields_paint_their_caret_and_selection() {
    for value in ["alpha beta", LONG_VALUE] {
        let mut app = native_app();
        let field = shaped_field(&mut app, 1, value, false);
        let value_entity = marked::<Md3TextFieldValueText>(&app, field);
        let caret = marked::<Md3TextFieldCaret>(&app, field);
        let visibility = |app: &App, entity: Entity| {
            app.world()
                .get::<Visibility>(entity)
                .copied()
                .expect("visibility")
        };
        assert_eq!(visibility(&app, caret), Visibility::Hidden, "not focused");

        focus(&mut app, value_entity, FocusCause::Pressed);
        with_field_state(&mut app, field, |state| {
            state.set_cursor(value.len());
        });
        for _ in 0..3 {
            settle(&mut app);
        }
        assert_eq!(visibility(&app, caret), Visibility::Inherited, "{value}");
        let offset = native_editable(&app, field).0.x;
        assert_eq!(offset > 0.0, value == LONG_VALUE, "{value}: {offset}");
        // The painted caret and the selection end at the text end
        // exclude the trailing letter spacing (0.5 dp at 16 dp)
        // the shaped advances carry after the last glyph.
        let (_, caret_x) = metrics_caret(&app, field, value.len());
        let caret_x = caret_x - 0.5;
        assert_eq!(
            app.world().get::<Node>(caret).expect("node").left,
            Val::Px(caret_row_origin_x(&app, field) + caret_x - offset),
            "{value}: the caret follows the native viewport"
        );

        let selection = marked::<Md3TextFieldSelectionBlock>(&app, field);
        assert_eq!(visibility(&app, selection), Visibility::Hidden, "{value}");
        with_field_state(&mut app, field, |state| {
            state.selection = Some((0, value.len()));
        });
        for _ in 0..3 {
            settle(&mut app);
        }
        assert_eq!(
            visibility(&app, selection),
            Visibility::Inherited,
            "{value}"
        );
        let node = app.world().get::<Node>(selection).expect("node");
        assert_eq!(
            node.left,
            Val::Px(caret_row_origin_x(&app, field)),
            "{value}: clipped to the field"
        );
        let offset = native_editable(&app, field).0.x;
        assert_eq!(
            node.width,
            Val::Px((caret_x - offset).min(viewport_width(&app, field))),
            "{value}: clipped to the field"
        );

        for (entity, handle) in handles_of(&mut app, field) {
            let scrolled_out = handle.side == SelectionHandleSide::Start && offset > 0.0;
            assert_eq!(
                visibility(&app, entity) == Visibility::Hidden,
                scrolled_out,
                "{value}: {:?} at offset {offset}",
                handle.side
            );
        }
        assert_eq!(offset > 0.0, value == LONG_VALUE, "{value}: {offset}");
    }
}

/// The caret and the selection are placed by the layout of the value, so
/// they are also at the text behind a prefix or in a search bar.
#[test]
fn carets_and_selections_are_at_the_text() {
    #[derive(Debug, Clone, Copy)]
    enum Case {
        Plain,
        Prefix,
        Search,
    }
    for case in [Case::Plain, Case::Prefix, Case::Search] {
        let mut app = native_app();
        let font = roboto(&mut app);
        let leading = app
            .world_mut()
            .spawn(Node {
                width: Val::Px(40.0),
                height: Val::Px(40.0),
                ..Node::default()
            })
            .id();
        let owner = spawn_ui(&mut app, move |parent, theme| {
            let field = Md3TextField::new("Address").value("alpha").min_width(300.0);
            match case {
                Case::Plain => field.spawn(parent, theme),
                Case::Prefix => field.prefix("https://").spawn(parent, theme),
                Case::Search => Md3Search::new()
                    .query("alpha")
                    .leading(Some(leading))
                    .spawn(parent, theme),
            }
        });
        let value = marked::<Md3NativeTextInput>(&app, owner);
        use_font(&mut app, value, font);
        focus(&mut app, value, FocusCause::Pressed);
        for _ in 0..3 {
            settle(&mut app);
        }
        let world = app.world();
        let edges = |entity: Entity| {
            let node = world.get::<ComputedNode>(entity).expect("node");
            let center = world
                .get::<UiGlobalTransform>(entity)
                .expect("transform")
                .translation;
            (center - node.size() * 0.5, center + node.size() * 0.5)
        };
        let block = world.get::<ComputedTextBlock>(value).expect("shaped block");
        let metrics = TextLayoutMetrics::from_computed_text_block(block, "alpha").expect("metrics");
        let end = metrics
            .caret_position(5, TextAffinity::Downstream)
            .expect("laid out")
            .x;
        assert!(end > 20.0, "{case:?}: shaped");
        let caret = marked::<Md3TextFieldCaret>(&app, owner);
        assert_eq!(
            world.get::<Visibility>(caret),
            Some(&Visibility::Inherited),
            "{case:?}"
        );
        let (text, caret) = (edges(value), edges(caret));
        assert_close(caret.0.x, text.0.x + end, &format!("{case:?}: caret x"));
        // The caret is the style's preferred line height (24 dp for
        // bodyLarge, `rendering/editable.dart:1098`) centred on the
        // shaped line, so it can stand proud of the font's natural
        // line box (20 dp for Roboto here) — Flutter's line box is
        // the preferred height itself.
        let caret_height = caret.1.y - caret.0.y;
        assert!(
            (caret_height - 24.0).abs() < EPS,
            "{case:?}: caret height {caret_height} is the preferred line height"
        );
        assert_close(
            f32::midpoint(caret.0.y, caret.1.y),
            f32::midpoint(text.0.y, text.1.y),
            &format!("{case:?}: caret centred on the line"),
        );

        if let Some(mut state) = app.world_mut().get_mut::<Md3SearchState>(owner) {
            state.selection = Some((0, 5));
        } else {
            with_field_state(&mut app, owner, |state| state.selection = Some((0, 5)));
        }
        for _ in 0..3 {
            settle(&mut app);
        }
        let selection = marked::<Md3TextFieldSelectionBlock>(&app, owner);
        let world = app.world();
        assert_eq!(
            world.get::<Visibility>(selection),
            Some(&Visibility::Inherited),
            "{case:?}"
        );
        let node = world.get::<ComputedNode>(selection).expect("node");
        let center = world
            .get::<UiGlobalTransform>(selection)
            .expect("laid out")
            .translation;
        assert_close(
            node.size().x.mul_add(-0.5, center.x),
            text.0.x,
            &format!("{case:?}: selection x"),
        );
        assert_close(node.size().x, end, &format!("{case:?}: selection width"));
        let stack = |entity: Entity| world.get::<ComputedStackIndex>(entity).map(|index| index.0);
        assert!(
            stack(selection) < stack(value),
            "{case:?}: the selection is behind the text"
        );
    }
}

/// The highlight follows the scheme, like the caret.
#[test]
fn the_selection_colour_follows_a_theme_change() {
    let mut app = native_app();
    let field = shaped_field(&mut app, 1, "alpha", false);
    let selection = marked::<Md3TextFieldSelectionBlock>(&app, field);
    let colour = |app: &App| {
        app.world()
            .get::<BackgroundColor>(selection)
            .expect("colour")
            .0
    };
    let before = colour(&app);
    let mut dark = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    dark.set_mode(bevy_ui_material::ThemeMode::Dark);
    let expected = dark
        .color_scheme()
        .color(bevy_ui_material::SemanticToken::Primary)
        .with_alpha(0.4);
    app.world_mut().insert_resource(dark);
    settle(&mut app);
    settle(&mut app);
    assert_ne!(before, expected);
    assert_eq!(colour(&app), expected);
}

/// In right-to-left interfaces, the caret and the selection are at the
/// painted text too, whichever direction the text has.
#[test]
fn rtl_carets_and_selections_are_at_the_text() {
    // (value, whether the text starts on the right)
    for (value, prefix, starts_right) in [
        ("alpha", "", false),
        ("alpha", "https://", false),
        ("\u{5e9}\u{5dc}\u{5d5}\u{5dd}", "", true),
        ("", "", true),
    ] {
        let case = format!("{prefix}{value}");
        let mut app = native_app();
        app.world_mut()
            .resource_mut::<bevy_ui_material::Md3Theme>()
            .set_direction(bevy_ui_material::LayoutDirection::Rtl);
        let font = roboto(&mut app);
        let field = spawn_ui(&mut app, |parent, theme| {
            Md3TextField::new("Name")
                .value(value)
                .prefix(prefix)
                .min_width(300.0)
                .spawn(parent, theme)
        });
        let text = marked::<Md3TextFieldValueText>(&app, field);
        use_font(&mut app, text, font);
        focus(&mut app, text, FocusCause::Pressed);
        let caret = marked::<Md3TextFieldCaret>(&app, field);
        let horizontal = |app: &App, entity: Entity| {
            let node = app
                .world()
                .get::<ComputedNode>(entity)
                .expect("computed node");
            let center = app
                .world()
                .get::<UiGlobalTransform>(entity)
                .expect("transform")
                .translation
                .x;
            let half = node.size().x * 0.5;
            (center - half, center + half)
        };
        // Left and right edge of the painted text. The editor scrolls a bit
        // to keep a caret at the right edge visible.
        let painted_text = |app: &App| {
            let right = horizontal(app, text).1
                - app
                    .world()
                    .get::<EditableText>(text)
                    .expect("editor")
                    .viewport
                    .offset
                    .x;
            let layout = app.world().get::<TextLayoutInfo>(text).expect("layout");
            // The layout of an empty text has a width too.
            let width = if value.is_empty() { 0.0 } else { layout.size.x };
            (right - width, right)
        };
        for at_end in [false, true] {
            with_field_state(&mut app, field, |state| {
                state.set_cursor(if at_end { value.len() } else { 0 });
            });
            for _ in 0..3 {
                settle(&mut app);
            }
            let (left, right) = painted_text(&app);
            let expected = if at_end == starts_right { left } else { right };
            assert_close(
                horizontal(&app, caret).0,
                expected,
                &format!("{case}: caret, at the end: {at_end}"),
            );
        }
        if value.is_empty() {
            continue;
        }
        with_field_state(&mut app, field, |state| {
            state.selection = Some((0, value.len()));
        });
        for _ in 0..3 {
            settle(&mut app);
        }
        let selection = marked::<Md3TextFieldSelectionBlock>(&app, field);
        let ((left, right), painted) = (painted_text(&app), horizontal(&app, selection));
        assert!(right - left > 10.0, "{case}: shaped");
        assert_close(painted.0, left, &format!("{case}: selection start"));
        assert_close(painted.1, right, &format!("{case}: selection end"));
    }
}
