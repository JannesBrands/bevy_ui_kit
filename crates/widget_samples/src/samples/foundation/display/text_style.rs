//! Text style samples: TextScaler, DefaultTextStyle, and Text Layout Metrics.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::text::ComputedTextBlock;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{GestureActivated, TextScaler};

use crate::runtime::SampleContext;
use crate::ui::Fluid;
use crate::ui::foundation_page;

use super::common::*;

// ---------------------------------------------------------------------------
// FND-D05: TextScaler
// ---------------------------------------------------------------------------

const SCALER_FACTORS: [f32; 4] = [0.75, 1.0, 1.4, 2.0];

/// Index of the currently selected scale factor.
#[derive(Component, Clone, Copy)]
struct ScalerState {
    index: usize,
}

/// Builds the status line that compares the raw scale factor with the
/// clamped and fixed scalers.
fn scaler_summary(raw: f32) -> String {
    format!(
        "raw {raw:.2}× · linear {raw:.2}× · clamped {:.2}× · no-scaling 1.00× · override 1.00×",
        raw.clamp(0.8, 1.25)
    )
}

/// Spawns a titled specimen card and returns the inner column that holds the
/// scaled text.
fn scaled_card(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, title: &str) -> Entity {
    let card = Column::new()
        .w_px(226.0)
        .main_axis_size(MainAxisSize::Min)
        .padding(10.0)
        .spacing(6.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(parent));
    caption(cx, card, title);
    Column::new()
        .w_full()
        .main_axis_size(MainAxisSize::Min)
        .spacing(4.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(card))
}

/// Renders the `TextScaler` sample with linear, clamped, and no-scaling
/// subtrees.
pub(super) fn textscaler(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "TextScaler",
        "Compare linear, clamped, and no-scaling subtree scalers; the nearest scaler replaces.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Scale factor controls");
    let label = status(cx, card, scaler_summary(SCALER_FACTORS[2]));
    let controls = wrap_row(cx, card);
    let cycle_btn = button(cx, controls, "Cycle factor");

    let row = wrap_row(cx, card);
    // The specimen cards share a height-independent top edge rather than
    // being vertically centred against each other.
    cx.commands.queue(move |world: &mut World| {
        if let Some(mut node) = world.get_mut::<Node>(row) {
            node.align_items = AlignItems::FlexStart;
        }
    });
    let linear_sample = scaled_card(cx, row, "Linear subtree");
    let clamped_sample = scaled_card(cx, row, "Clamped 0.8–1.25");
    let no_scaling_sample = scaled_card(cx, row, "NoScaling");

    let raw = SCALER_FACTORS[2];
    cx.commands
        .entity(linear_sample)
        .insert(TextScaler::linear(raw));
    UiText::new("Scaled by the shared linear factor.")
        .size(16.0)
        .color(TEXT)
        .w_px(200.0)
        .spawn_into(cx.commands, Some(linear_sample));
    UiText::new("Local NoScaling override stays 12\u{a0}px.")
        .size(12.0)
        .color(ACCENT2)
        .text_scaler(TextScaler::no_scaling())
        .w_px(200.0)
        .spawn_into(cx.commands, Some(linear_sample));

    cx.commands
        .entity(clamped_sample)
        .insert(TextScaler::clamped(0.8, 1.25, TextScaler::linear(raw)));
    UiText::new("Clamped between 0.8× and 1.25×.")
        .size(16.0)
        .color(TEXT)
        .w_px(200.0)
        .spawn_into(cx.commands, Some(clamped_sample));

    cx.commands
        .entity(no_scaling_sample)
        .insert(TextScaler::no_scaling());
    UiText::new("Always 1.0× regardless of ambient factor.")
        .size(16.0)
        .color(TEXT)
        .w_px(200.0)
        .spawn_into(cx.commands, Some(no_scaling_sample));

    cx.commands.entity(card).insert(ScalerState { index: 2 });

    cx.commands.entity(cycle_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ScalerState>,
              mut scalers: Query<&mut TextScaler>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.index = (state.index + 1) % SCALER_FACTORS.len();
            let raw = SCALER_FACTORS[state.index];
            if let Ok(mut scaler) = scalers.get_mut(linear_sample) {
                *scaler = TextScaler::linear(raw);
            }
            if let Ok(mut scaler) = scalers.get_mut(clamped_sample) {
                *scaler = TextScaler::clamped(0.8, 1.25, TextScaler::linear(raw));
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = scaler_summary(raw);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D06: DefaultTextStyle
// ---------------------------------------------------------------------------

const STYLE_COLORS: [Color; 4] = [ACCENT, ACCENT2, ACCENT3, ACCENT4];
const STYLE_SIZES: [f32; 4] = [14.0, 18.0, 22.0, 26.0];
const STYLE_ALIGNS: [UiTextAlign; 4] = [
    UiTextAlign::Left,
    UiTextAlign::Center,
    UiTextAlign::Right,
    UiTextAlign::Justify,
];
const STYLE_COLOR_NAMES: [&str; 4] = ["blue", "orange", "green", "purple"];
const STYLE_ALIGN_NAMES: [&str; 4] = ["left", "center", "right", "justify"];

/// Indices of the currently selected `DefaultTextStyle` options for the outer
/// and nested defaults.
#[derive(Component, Clone, Copy)]
struct DefaultStyleState {
    outer_color: usize,
    outer_size: usize,
    align: usize,
    nested_color: usize,
}

/// Builds the status line that describes the current default text style
/// options.
fn default_style_summary(state: DefaultStyleState) -> String {
    format!(
        "outer {} · {} px · align {} · nested {}",
        STYLE_COLOR_NAMES[state.outer_color],
        STYLE_SIZES[state.outer_size],
        STYLE_ALIGN_NAMES[state.align],
        STYLE_COLOR_NAMES[state.nested_color]
    )
}

/// Renders the `DefaultTextStyle` sample showing cascading, nested, explicit,
/// and non-inheriting text.
pub(super) fn defaulttextstyle(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "DefaultTextStyle",
        "Outer defaults cascade per property; nested defaults override and explicit values win.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Controls");
    let controls = wrap_row(cx, card);
    let state = DefaultStyleState {
        outer_color: 0,
        outer_size: 1,
        align: 0,
        nested_color: 2,
    };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, default_style_summary(state));

    let outer = DefaultTextStyle::new(
        UiDefaultTextStyle::new()
            .color(STYLE_COLORS[0])
            .font_size(STYLE_SIZES[1])
            .font_weight(FontWeight::SEMIBOLD)
            .align(STYLE_ALIGNS[0]),
    )
    .fluid_w(760.0)
    .padding(14.0)
    .rounded(12.0)
    .bg(PANEL)
    .border(1.0, BORDER)
    .spawn_into(cx.commands, Some(page));
    let content = Column::new()
        .w_full()
        .main_axis_size(MainAxisSize::Min)
        .spacing(8.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(outer));

    UiText::new(
        "This paragraph inherits color, size, weight, and alignment from the outer DefaultTextStyle.",
    )
    .w_full()
    .spawn_into(cx.commands, Some(content));

    let nested = DefaultTextStyle::new(
        UiDefaultTextStyle::new()
            .color(STYLE_COLORS[2])
            .font_size(14.0)
            .font_weight(FontWeight::BOLD),
    )
    .w_full()
    .child(
        UiText::new("Nested default overrides color, size, and weight; alignment still cascades.")
            .w_full(),
    )
    .spawn_into(cx.commands, Some(content));

    UiText::new("An explicit builder color and size win over every ancestor default.")
        .color(ACCENT2)
        .size(16.0)
        .w_full()
        .spawn_into(cx.commands, Some(content));

    UiText::new("inherit(false) skips ancestor styles and falls back to UiText defaults.")
        .inherit(false)
        .w_full()
        .spawn_into(cx.commands, Some(content));

    let outer_color_btn = button(cx, controls, "Outer color");
    cx.commands.entity(outer_color_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut DefaultStyleState>,
              mut styles: Query<&mut UiDefaultTextStyle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.outer_color = (state.outer_color + 1) % STYLE_COLORS.len();
            if let Ok(mut style) = styles.get_mut(outer) {
                style.color = Some(STYLE_COLORS[state.outer_color]);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = default_style_summary(*state);
            }
        },
    );

    let outer_size_btn = button(cx, controls, "Outer size");
    cx.commands.entity(outer_size_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut DefaultStyleState>,
              mut styles: Query<&mut UiDefaultTextStyle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.outer_size = (state.outer_size + 1) % STYLE_SIZES.len();
            if let Ok(mut style) = styles.get_mut(outer) {
                style.font_size = Some(STYLE_SIZES[state.outer_size]);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = default_style_summary(*state);
            }
        },
    );

    let align_btn = button(cx, controls, "Align");
    cx.commands.entity(align_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut DefaultStyleState>,
              mut styles: Query<&mut UiDefaultTextStyle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.align = (state.align + 1) % STYLE_ALIGNS.len();
            if let Ok(mut style) = styles.get_mut(outer) {
                style.align = Some(STYLE_ALIGNS[state.align]);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = default_style_summary(*state);
            }
        },
    );

    let nested_color_btn = button(cx, controls, "Nested color");
    cx.commands.entity(nested_color_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut DefaultStyleState>,
              mut styles: Query<&mut UiDefaultTextStyle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.nested_color = (state.nested_color + 1) % STYLE_COLORS.len();
            if let Ok(mut style) = styles.get_mut(nested) {
                style.color = Some(STYLE_COLORS[state.nested_color]);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = default_style_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D18: Text Layout Metrics
// ---------------------------------------------------------------------------

const METRICS_TEXT: &str = "Layout metrics snapshot the shaped lines of this wrapped paragraph. Move the caret with the buttons to see line indices, affinity, caret geometry, selection rectangles, and the longest word advance update from the real text layout.";

/// Caret position, affinity, and optional selection anchor for the
/// layout-metrics sample.
#[derive(Component, Clone, Copy)]
struct MetricsState {
    caret: usize,
    affinity: TextAffinity,
    anchor: Option<usize>,
}

/// Caret movement requested by one of the layout-metrics buttons.
#[derive(Clone, Copy)]
enum CaretOp {
    Next,
    Prev,
    Down,
    Up,
    Home,
    End,
    SelectLine,
}

/// Attaches an observer to `button_entity` that applies `op` to the caret state
/// and refreshes the metrics readout.
fn observe_caret_op(
    cx: &mut SampleContext<'_, '_, '_>,
    button_entity: Entity,
    card: Entity,
    target: Entity,
    caret: Entity,
    label: Entity,
    op: CaretOp,
) {
    cx.commands.entity(button_entity).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut MetricsState>,
              blocks: Query<&ComputedTextBlock>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            let Ok(block) = blocks.get(target) else {
                return;
            };
            let Some(metrics) = TextLayoutMetrics::from_computed_text_block(block, METRICS_TEXT)
            else {
                return;
            };
            let len = metrics.grapheme_len();
            match op {
                CaretOp::Next => {
                    state.caret = (state.caret + 1).min(len);
                    state.affinity = TextAffinity::Downstream;
                    state.anchor = None;
                }
                CaretOp::Prev => {
                    state.caret = state.caret.saturating_sub(1);
                    state.affinity = TextAffinity::Downstream;
                    state.anchor = None;
                }
                CaretOp::Down => {
                    let (grapheme, affinity) = metrics.grapheme_below(state.caret, state.affinity);
                    state.caret = grapheme;
                    state.affinity = affinity;
                    state.anchor = None;
                }
                CaretOp::Up => {
                    let (grapheme, affinity) = metrics.grapheme_above(state.caret, state.affinity);
                    state.caret = grapheme;
                    state.affinity = affinity;
                    state.anchor = None;
                }
                CaretOp::Home => {
                    let (grapheme, affinity) =
                        metrics.visual_line_start(state.caret, state.affinity);
                    state.caret = grapheme;
                    state.affinity = affinity;
                    state.anchor = None;
                }
                CaretOp::End => {
                    let (grapheme, affinity) =
                        metrics.visual_line_end(state.caret, state.affinity);
                    state.caret = grapheme;
                    state.affinity = affinity;
                    state.anchor = None;
                }
                CaretOp::SelectLine => {
                    let (start, _) = metrics.visual_line_start(state.caret, state.affinity);
                    let (end, affinity) = metrics.visual_line_end(state.caret, state.affinity);
                    state.anchor = Some(start);
                    state.caret = end;
                    state.affinity = affinity;
                }
            }
            let line_index = metrics.line_at_grapheme(state.caret, state.affinity);
            let caret_position = metrics.caret_position(state.caret, state.affinity);
            if let (Some(position), Ok(mut node)) = (caret_position, nodes.get_mut(caret)) {
                node.left = Val::Px(position.x);
                node.top = Val::Px(position.y);
                node.height = Val::Px(position.height);
            }
            let affinity = match state.affinity {
                TextAffinity::Upstream => "upstream",
                _ => "downstream",
            };
            let mut summary = format!(
                "line {}/{} · grapheme {} · affinity {} · caret ({:.1}, {:.1}) · longest word {:.1} px",
                line_index + 1,
                metrics.line_count(),
                state.caret,
                affinity,
                caret_position.map_or(0.0, |position| position.x),
                caret_position.map_or(0.0, |position| position.y),
                metrics.longest_word_advance()
            );
            if let Some(anchor) = state.anchor {
                let (start, end) = if anchor <= state.caret {
                    (anchor, state.caret)
                } else {
                    (state.caret, anchor)
                };
                let rects = metrics.selection_rects(start, end);
                summary.push_str(&format!(
                    " · selection {start}..{end} ({} rects)",
                    rects.len()
                ));
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = summary;
            }
        },
    );
}

/// Renders the text layout metrics sample: a wrapped paragraph with a movable
/// caret and controls that exercise the layout queries.
pub(super) fn text_layout_metrics(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "Text Layout Metrics",
        "Move a caret through a shaped, wrapped paragraph and inspect live layout metrics.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Wrapped paragraph with live caret");
    let frame = Column::new()
        .fluid_w(720.0)
        .main_axis_size(MainAxisSize::Min)
        .padding(12.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(card));
    let wrapper = Column::new()
        .fluid_w(680.0)
        .main_axis_size(MainAxisSize::Min)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(frame));
    let target = UiText::new(METRICS_TEXT)
        .size(17.0)
        .color(TEXT)
        .line_height(1.4)
        .fluid_w(680.0)
        .spawn_into(cx.commands, Some(wrapper));
    let caret = cx
        .commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(2.0),
                height: Val::Px(24.0),
                ..default()
            },
            BackgroundColor(ACCENT2),
            ChildOf(wrapper),
        ))
        .id();
    let label = status(
        cx,
        card,
        "Caret at grapheme 0 · use the controls to measure the shaped layout.",
    );
    let controls = wrap_row(cx, card);
    cx.commands.entity(card).insert(MetricsState {
        caret: 0,
        affinity: TextAffinity::Downstream,
        anchor: None,
    });

    for (text, op) in [
        ("Next", CaretOp::Next),
        ("Prev", CaretOp::Prev),
        ("Down", CaretOp::Down),
        ("Up", CaretOp::Up),
        ("Home", CaretOp::Home),
        ("End", CaretOp::End),
        ("Select line", CaretOp::SelectLine),
    ] {
        let button_entity = button(cx, controls, text);
        observe_caret_op(cx, button_entity, card, target, caret, label, op);
    }
}
