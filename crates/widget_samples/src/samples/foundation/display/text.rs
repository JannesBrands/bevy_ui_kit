//! Text samples: UiText, rich spans, selectable text, and limits.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::text::{
    FontSize, FontStyle, FontWeight, LineBreak, Strikethrough, TextBackgroundColor, TextColor,
    TextFont, TextLayout, Underline,
};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{GestureActivated, SelectableTextState};

use crate::runtime::SampleContext;
use crate::ui::Fluid;
use crate::ui::foundation_page;

use super::common::*;

// ---------------------------------------------------------------------------
// FND-D01: UiText
// ---------------------------------------------------------------------------

const UI_TEXT_SIZES: [f32; 4] = [18.0, 22.0, 28.0, 34.0];
const UI_TEXT_COLORS: [Color; 4] = [TEXT, ACCENT, ACCENT2, ACCENT3];
const UI_TEXT_WEIGHTS: [FontWeight; 4] = [
    FontWeight::NORMAL,
    FontWeight::MEDIUM,
    FontWeight::SEMIBOLD,
    FontWeight::BOLD,
];
const UI_TEXT_ALIGNS: [UiTextAlign; 4] = [
    UiTextAlign::Left,
    UiTextAlign::Center,
    UiTextAlign::Right,
    UiTextAlign::Justify,
];
const UI_TEXT_WEIGHT_NAMES: [&str; 4] = ["400", "500", "600", "700"];
const UI_TEXT_COLOR_NAMES: [&str; 4] = ["white", "blue", "orange", "green"];
const UI_TEXT_ALIGN_NAMES: [&str; 4] = ["left", "center", "right", "justify"];
const UI_TEXT_DECORS: [&str; 4] = ["none", "underline", "strikethrough", "both"];

/// Indices of the currently selected `UiText` style options.
///
/// Each field indexes one of the option tables used by the sample controls:
/// size, weight, color, alignment, and decoration.
#[derive(Component, Clone, Copy)]
struct UiTextState {
    size: usize,
    weight: usize,
    color: usize,
    align: usize,
    decor: usize,
}

/// Builds the status line that describes the current `UiText` style options.
fn ui_text_summary(state: UiTextState) -> String {
    format!(
        "{} px · weight {} · {} · align {} · {}",
        UI_TEXT_SIZES[state.size],
        UI_TEXT_WEIGHT_NAMES[state.weight],
        UI_TEXT_COLOR_NAMES[state.color],
        UI_TEXT_ALIGN_NAMES[state.align],
        UI_TEXT_DECORS[state.decor]
    )
}

/// Renders the `UiText` sample with live controls for size, weight, color,
/// alignment, and decoration.
pub(super) fn uitext(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "UiText",
        "Style the text primitive live: size, weight, color, alignment, and decorations.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Styled text preview");
    let target = UiText::new(
        "The quick brown fox jumps over the lazy dog. Styled text re-renders live as you change these controls.",
    )
    .size(UI_TEXT_SIZES[1])
    .color(TEXT)
    .weight(FontWeight::MEDIUM)
    .align(UiTextAlign::Left)
    .line_height(1.35)
    .fluid_w(680.0)
    .spawn_into(cx.commands, Some(card));
    let controls = wrap_row(cx, card);
    let state = UiTextState {
        size: 1,
        weight: 1,
        color: 0,
        align: 0,
        decor: 0,
    };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, ui_text_summary(state));

    let size_btn = button(cx, controls, "Size");
    cx.commands.entity(size_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut UiTextState>,
              mut fonts: Query<&mut TextFont>,
              mut bases: Query<&mut UiTextBaseFontSize>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.size = (state.size + 1) % UI_TEXT_SIZES.len();
            let size = UI_TEXT_SIZES[state.size];
            if let Ok(mut font) = fonts.get_mut(target) {
                font.font_size = FontSize::Px(size);
            }
            if let Ok(mut base) = bases.get_mut(target) {
                base.font_size = size;
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = ui_text_summary(*state);
            }
        },
    );

    let weight_btn = button(cx, controls, "Weight");
    cx.commands.entity(weight_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut UiTextState>,
              mut fonts: Query<&mut TextFont>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.weight = (state.weight + 1) % UI_TEXT_WEIGHTS.len();
            if let Ok(mut font) = fonts.get_mut(target) {
                font.weight = UI_TEXT_WEIGHTS[state.weight];
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = ui_text_summary(*state);
            }
        },
    );

    let color_btn = button(cx, controls, "Color");
    cx.commands.entity(color_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut UiTextState>,
              mut colors: Query<&mut TextColor>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.color = (state.color + 1) % UI_TEXT_COLORS.len();
            if let Ok(mut color) = colors.get_mut(target) {
                color.0 = UI_TEXT_COLORS[state.color];
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = ui_text_summary(*state);
            }
        },
    );

    let align_btn = button(cx, controls, "Align");
    cx.commands.entity(align_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut UiTextState>,
              mut layouts: Query<&mut TextLayout>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.align = (state.align + 1) % UI_TEXT_ALIGNS.len();
            if let Ok(mut layout) = layouts.get_mut(target) {
                layout.justify = UI_TEXT_ALIGNS[state.align].to_justify();
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = ui_text_summary(*state);
            }
        },
    );

    let decor_btn = button(cx, controls, "Decoration");
    cx.commands.entity(decor_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut UiTextState>,
              mut texts: Query<&mut Text>,
              mut commands: Commands| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.decor = (state.decor + 1) % UI_TEXT_DECORS.len();
            let mut entity = commands.entity(target);
            match state.decor {
                0 => {
                    entity.remove::<Underline>();
                    entity.remove::<Strikethrough>();
                }
                1 => {
                    entity.insert(Underline);
                    entity.remove::<Strikethrough>();
                }
                2 => {
                    entity.remove::<Underline>();
                    entity.insert(Strikethrough);
                }
                _ => {
                    entity.insert((Underline, Strikethrough));
                }
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = ui_text_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D02: UiTextSpan (RichText)
// ---------------------------------------------------------------------------

/// Toggle state for the rich-text sample.
///
/// The `bold` and `highlight` flags choose between authored per-span styles
/// and uniform overrides, while `palette` and `narrow` drive the color and
/// width controls.
#[derive(Component, Clone, Copy)]
struct RichTextState {
    /// `true` = authored per-span weights are in effect, `false` = the
    /// uniform bold override from the "Bold spans" toggle is in effect.
    bold: bool,
    /// `true` = authored per-span backgrounds are in effect, `false` =
    /// the uniform highlight override is in effect.
    highlight: bool,
    palette: usize,
    narrow: bool,
}

/// Authored per-span styles captured right after spawn, so the toggles
/// can restore them exactly instead of flattening every span to one
/// global override.
#[derive(Component, Clone)]
struct RichAuthoredStyles {
    entries: Vec<(Entity, FontWeight, Color, Option<Color>)>,
}

/// Builds the status line for the rich-text toggles.
fn rich_summary(state: RichTextState) -> String {
    format!(
        "bold spans: {} · highlight: {} · palette {} · width: {} px",
        if state.bold { "authored" } else { "on" },
        if state.highlight { "authored" } else { "on" },
        state.palette + 1,
        if state.narrow { 280.0 } else { 560.0 }
    )
}

/// Collects every descendant entity of `root` by walking `Children`.
fn span_descendants(root: Entity, children: &Query<&Children>) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Ok(kids) = children.get(entity) {
            for &child in kids {
                out.push(child);
                stack.push(child);
            }
        }
    }
    out
}

/// Renders the nested `UiTextSpan` rich-text sample with bold, highlight,
/// palette, and width toggles.
pub(super) fn uitextspan_richtext(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "UiTextSpan (RichText)",
        "Nested styled runs inherit properties from their parent span and reflow live.",
    );
    let card = panel(cx, page, 800.0);
    heading(cx, card, "Rich paragraph");
    let target = UiText::new("Read ")
        .size(18.0)
        .color(TEXT)
        .line_height(1.35)
        .max_lines(3)
        .overflow(UiTextOverflow::Ellipsis)
        .fluid_w(560.0)
        .spans([
            UiTextSpan::new("the quick brown fox")
                .color(ACCENT)
                .weight(FontWeight::BOLD)
                .child(UiTextSpan::new(" (updated)").size(13.0).color(ACCENT3)),
            UiTextSpan::new(" jumps over ").color(TEXT),
            UiTextSpan::new("the lazy dog")
                .color(ACCENT2)
                .font_style(FontStyle::Italic)
                .background_color(Color::srgba(0.92, 0.55, 0.30, 0.18)),
            UiTextSpan::new(" while rich spans reflow and truncate as the width changes.")
                .color(MUTED),
        ])
        .spawn_into(cx.commands, Some(card));
    let controls = wrap_row(cx, card);
    let state = RichTextState {
        bold: true,
        highlight: true,
        palette: 0,
        narrow: false,
    };
    cx.commands.entity(card).insert((
        state,
        RichAuthoredStyles {
            entries: Vec::new(),
        },
    ));
    // Capture the authored per-span styles once the spawned spans exist,
    // so toggling back restores them per span.
    cx.commands.queue(move |world: &mut World| {
        let mut descendants = Vec::new();
        let mut stack = vec![target];
        while let Some(entity) = stack.pop() {
            let kids: Vec<Entity> = world
                .get::<Children>(entity)
                .map_or_else(Vec::new, |c| c.iter().collect());
            for kid in kids {
                descendants.push(kid);
                stack.push(kid);
            }
        }
        let entries: Vec<(Entity, FontWeight, Color, Option<Color>)> = descendants
            .into_iter()
            .filter_map(|entity| {
                let weight = world.get::<TextFont>(entity).map(|f| f.weight)?;
                let color = world.get::<TextColor>(entity).map(|c| c.0)?;
                let bg = world.get::<TextBackgroundColor>(entity).map(|b| b.0);
                Some((entity, weight, color, bg))
            })
            .collect();
        if let Some(mut authored) = world.get_mut::<RichAuthoredStyles>(card) {
            authored.entries = entries;
        }
    });
    let label = status(cx, card, rich_summary(state));

    let bold_btn = button(cx, controls, "Bold spans");
    cx.commands.entity(bold_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut RichTextState>,
              authored_styles: Query<&RichAuthoredStyles>,
              children: Query<&Children>,
              mut fonts: Query<&mut TextFont>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.bold = !state.bold;
            if state.bold {
                if let Ok(authored) = authored_styles.get(card) {
                    for (entity, weight, _, _) in &authored.entries {
                        if let Ok(mut font) = fonts.get_mut(*entity) {
                            font.weight = *weight;
                        }
                    }
                }
            } else {
                for entity in span_descendants(target, &children) {
                    if let Ok(mut font) = fonts.get_mut(entity) {
                        font.weight = FontWeight::BOLD;
                    }
                }
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = rich_summary(*state);
            }
        },
    );

    let highlight_btn = button(cx, controls, "Highlight");
    cx.commands.entity(highlight_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut RichTextState>,
              authored_styles: Query<&RichAuthoredStyles>,
              children: Query<&Children>,
              mut texts: Query<&mut Text>,
              mut commands: Commands| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.highlight = !state.highlight;
            if state.highlight {
                if let Ok(authored) = authored_styles.get(card) {
                    for (entity, _, _, bg) in &authored.entries {
                        match bg {
                            Some(color) => {
                                commands.entity(*entity).insert(TextBackgroundColor(*color));
                            }
                            None => {
                                commands.entity(*entity).remove::<TextBackgroundColor>();
                            }
                        }
                    }
                }
            } else {
                for entity in span_descendants(target, &children) {
                    commands
                        .entity(entity)
                        .insert(TextBackgroundColor(Color::srgba(1.0, 0.86, 0.32, 0.24)));
                }
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = rich_summary(*state);
            }
        },
    );

    let palette_btn = button(cx, controls, "Palette");
    cx.commands.entity(palette_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut RichTextState>,
              authored_styles: Query<&RichAuthoredStyles>,
              children: Query<&Children>,
              mut colors: Query<&mut TextColor>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.palette = (state.palette + 1) % 4;
            if state.palette == 0 {
                if let Ok(authored) = authored_styles.get(card) {
                    for (entity, _, color, _) in &authored.entries {
                        if let Ok(mut span_color) = colors.get_mut(*entity) {
                            span_color.0 = *color;
                        }
                    }
                }
            } else {
                let palette = [ACCENT, ACCENT2, ACCENT3, ACCENT4];
                for (index, entity) in span_descendants(target, &children).into_iter().enumerate() {
                    if let Ok(mut color) = colors.get_mut(entity) {
                        color.0 = palette[(index + state.palette) % palette.len()];
                    }
                }
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = rich_summary(*state);
            }
        },
    );

    let width_btn = button(cx, controls, "Width");
    cx.commands.entity(width_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut RichTextState>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.narrow = !state.narrow;
            let width = if state.narrow { 280.0 } else { 560.0 };
            if let Ok(mut node) = nodes.get_mut(target) {
                node.width = Val::Px(width);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = rich_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D03: UiSelectableText + SelectionHandle
// ---------------------------------------------------------------------------

/// Formats a `SelectableTextState` as a status line with the selection range,
/// selected and total lengths, and the handles and toolbar flags.
fn selectable_summary(state: &SelectableTextState) -> String {
    let range = state.selection_range().map_or_else(
        || "none".to_owned(),
        |(start, end)| format!("{start}..{end}"),
    );
    format!(
        "selection {range} · {} of {} graphemes selected · handles {} · toolbar {}",
        state
            .selection_range()
            .map_or(0, |(start, end)| end - start),
        state.grapheme_len(),
        state.handles_enabled(),
        state.toolbar_enabled()
    )
}

/// Renders the `UiSelectableText` sample with an interactive paragraph, a
/// non-interactive variant, and selection controls.
pub(super) fn uiselectabletext(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "UiSelectableText + SelectionHandle",
        "Drag across the paragraph to select; handles and the toolbar follow the selection.",
    );
    let card = panel(cx, page, 800.0);
    heading(cx, card, "Selectable paragraph");
    caption(
        cx,
        card,
        "Variant A: interactive selection, cursor, handles, and toolbar enabled.",
    );
    let main = UiSelectableText::new(
        "Drag across this read-only sentence to select text. Start and end handles track the glyphs, and the toolbar offers Copy and Select all.",
    )
    .size(18.0)
    .color(TEXT)
    .soft_wrap(true)
    .show_cursor(true)
    .cursor_width(2.0)
    .selection_color(Color::srgba(0.36, 0.56, 0.96, 0.40))
    .selection_handles(true)
    .selection_toolbar(true)
    .interactive_selection(true)
    .fluid_w(700.0)
    .spawn_into(cx.commands, Some(card));

    caption(
        cx,
        card,
        "Variant B: non-interactive, no handles or toolbar.",
    );
    UiSelectableText::new(
        "Interaction disabled variant: pointer selection, handles, and toolbar are all off.",
    )
    .size(13.0)
    .color(MUTED)
    .show_cursor(false)
    .selection_handles(false)
    .selection_toolbar(false)
    .interactive_selection(false)
    .fluid_w(700.0)
    .spawn_into(cx.commands, Some(card));

    let controls = wrap_row(cx, card);
    let label = status(
        cx,
        card,
        "Drag in the paragraph, or use the selection controls.",
    );
    // Start with the phrase selection applied so handles and the toolbar
    // are visible in the initial state; the status line reports it.
    cx.commands.queue(move |world: &mut World| {
        let summary = {
            let Some(mut state) = world.get_mut::<SelectableTextState>(main) else {
                return;
            };
            state.set_selection(0, 16);
            selectable_summary(&state)
        };
        if let Some(mut text) = world.get_mut::<Text>(label) {
            text.0 = summary;
        }
    });

    let select_all = button(cx, controls, "Select all");
    cx.commands.entity(select_all).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut SelectableTextState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = states.get_mut(main) {
                state.select_all();
                if let Ok(mut text) = texts.get_mut(label) {
                    text.0 = selectable_summary(&state);
                }
            }
        },
    );

    let select_phrase = button(cx, controls, "Select phrase");
    cx.commands.entity(select_phrase).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut SelectableTextState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = states.get_mut(main) {
                let end = 16.min(state.grapheme_len());
                state.set_selection(0, end);
                if let Ok(mut text) = texts.get_mut(label) {
                    text.0 = selectable_summary(&state);
                }
            }
        },
    );

    let clear_btn = button(cx, controls, "Clear");
    cx.commands.entity(clear_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut SelectableTextState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = states.get_mut(main) {
                state.clear_selection();
                if let Ok(mut text) = texts.get_mut(label) {
                    text.0 = selectable_summary(&state);
                }
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D04: UiTextLimits (Overflow & Truncation)
// ---------------------------------------------------------------------------

const LIMIT_WIDTHS: [f32; 4] = [180.0, 280.0, 380.0, 560.0];
const LIMIT_LINES: [usize; 4] = [1, 2, 3, 4];
const LIMIT_OVERFLOWS: [UiTextOverflow; 4] = [
    UiTextOverflow::Clip,
    UiTextOverflow::Ellipsis,
    UiTextOverflow::Fade,
    UiTextOverflow::Visible,
];
const LIMIT_OVERFLOW_NAMES: [&str; 4] = ["Clip", "Ellipsis", "Fade", "Visible"];

/// Indices of the currently selected text-limit options, plus the soft-wrap
/// flag.
#[derive(Component, Clone, Copy)]
struct LimitsState {
    width: usize,
    lines: usize,
    overflow: usize,
    wrap: bool,
}

/// Builds the status line that describes the current text-limit settings.
fn limits_summary(state: LimitsState) -> String {
    format!(
        "width {} px · max_lines {} · overflow {} · soft wrap {}",
        LIMIT_WIDTHS[state.width],
        LIMIT_LINES[state.lines],
        LIMIT_OVERFLOW_NAMES[state.overflow],
        if state.wrap { "on" } else { "off (NoWrap)" }
    )
}

/// Renders the `UiTextLimits` sample with controls for width, line cap,
/// overflow policy, and soft wrapping.
pub(super) fn uitextlimits(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "UiTextLimits (Overflow & Truncation)",
        "Adjust width, line cap, overflow policy, and wrapping to see truncation and restore.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Clamped passage");
    let target = UiText::new(
        "A long passage that should truncate cleanly at the line limit, then restore in full when the box becomes wide enough again.",
    )
    .size(16.0)
    .color(TEXT)
    .line_height(1.35)
    .max_lines(2)
    .overflow(UiTextOverflow::Ellipsis)
    .fluid_w(280.0)
    .spawn_into(cx.commands, Some(card));
    let controls = wrap_row(cx, card);
    let state = LimitsState {
        width: 1,
        lines: 1,
        overflow: 1,
        wrap: true,
    };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, limits_summary(state));

    let width_btn = button(cx, controls, "Width");
    cx.commands.entity(width_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut LimitsState>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.width = (state.width + 1) % LIMIT_WIDTHS.len();
            if let Ok(mut node) = nodes.get_mut(target) {
                node.width = Val::Px(LIMIT_WIDTHS[state.width]);
                node.max_width = Val::Percent(100.0);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = limits_summary(*state);
            }
        },
    );

    let lines_btn = button(cx, controls, "Max lines");
    cx.commands.entity(lines_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut LimitsState>,
              mut limits: Query<&mut UiTextLimits>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.lines = (state.lines + 1) % LIMIT_LINES.len();
            if let Ok(mut limits) = limits.get_mut(target) {
                limits.max_lines = Some(LIMIT_LINES[state.lines]);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = limits_summary(*state);
            }
        },
    );

    let overflow_btn = button(cx, controls, "Overflow");
    cx.commands.entity(overflow_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut LimitsState>,
              mut limits: Query<&mut UiTextLimits>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.overflow = (state.overflow + 1) % LIMIT_OVERFLOWS.len();
            if let Ok(mut limits) = limits.get_mut(target) {
                limits.overflow = LIMIT_OVERFLOWS[state.overflow];
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = limits_summary(*state);
            }
        },
    );

    let wrap_btn = button(cx, controls, "Soft wrap");
    cx.commands.entity(wrap_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut LimitsState>,
              mut layouts: Query<&mut TextLayout>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.wrap = !state.wrap;
            if let Ok(mut layout) = layouts.get_mut(target) {
                layout.linebreak = if state.wrap {
                    LineBreak::WordBoundary
                } else {
                    LineBreak::NoWrap
                };
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = limits_summary(*state);
            }
        },
    );
}
