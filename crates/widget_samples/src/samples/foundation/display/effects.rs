//! Visual effect samples: Opacity, ClipRect, ClipRRect, ClipOval,
//! UiBackdropFilter, TransformBox, FractionalTranslation.

use bevy::ecs::observer::On;
use bevy::math::Rot2;
use bevy::prelude::*;
use bevy::ui::Val2;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{GestureActivated, IDENTITY_COLOR_MATRIX, UiBackdropFilter, UiOpacity};

use crate::runtime::SampleContext;
use crate::ui::Fluid;
use crate::ui::foundation_page;

use super::common::*;

// ---------------------------------------------------------------------------
// FND-D11: Opacity
// ---------------------------------------------------------------------------

const OPACITY_OUTER: [f32; 4] = [1.0, 0.75, 0.5, 0.25];
const OPACITY_INNER: [f32; 3] = [1.0, 0.6, 0.35];

/// Indices into the outer and inner opacity tables for the `Opacity` sample.
#[derive(Component, Clone, Copy)]
struct OpacityState {
    outer: usize,
    inner: usize,
}

/// Formats the effective opacity of the nested layers as outer times inner.
fn opacity_summary(state: OpacityState) -> String {
    let outer = OPACITY_OUTER[state.outer];
    let inner = OPACITY_INNER[state.inner];
    format!(
        "outer {outer:.2} × inner {inner:.2} = effective {:.2}",
        outer * inner
    )
}

/// Builds the `Opacity` sample: nested fading layers with controls for each layer and reset.
pub(super) fn opacity(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "Opacity",
        "Opacity fades a whole subtree as a unit; nested Opacity layers multiply.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Nested opacity layers");
    let preview = wrap_row(cx, card);
    let outer = Opacity::new(OPACITY_OUTER[1])
        .padding(14.0)
        .rounded(12.0)
        .bg(Color::srgb(0.16, 0.22, 0.34))
        .border(2.0, ACCENT)
        .spawn_into(cx.commands, Some(preview));
    let content = Column::new()
        .fluid_w(380.0)
        .main_axis_size(MainAxisSize::Min)
        .spacing(8.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(outer));
    UiText::new("Outer Opacity subtree")
        .size(16.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(content));
    Container::new()
        .size_px(120.0, 34.0)
        .rounded(8.0)
        .bg(ACCENT2)
        .spawn_into(cx.commands, Some(content));
    UiText::new("Background, border, text, and color boxes fade together.")
        .size(13.0)
        .color(MUTED)
        .fluid_w(360.0)
        .spawn_into(cx.commands, Some(content));
    let inner = Opacity::new(OPACITY_INNER[1])
        .padding(10.0)
        .rounded(8.0)
        .bg(Color::srgb(0.22, 0.30, 0.46))
        .child(
            Column::new()
                .main_axis_size(MainAxisSize::Min)
                .spacing(4.0)
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .child(UiText::new("Nested inner Opacity").size(14.0).color(TEXT))
                .child(
                    UiText::new("Its alpha multiplies with the outer layer.")
                        .size(12.0)
                        .color(MUTED)
                        .fluid_w(320.0),
                ),
        )
        .spawn_into(cx.commands, Some(content));

    let controls = wrap_row(cx, card);
    let state = OpacityState { outer: 1, inner: 1 };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, opacity_summary(state));

    let outer_btn = button(cx, controls, "Outer opacity");
    cx.commands.entity(outer_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut OpacityState>,
              mut opacities: Query<&mut UiOpacity>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.outer = (state.outer + 1) % OPACITY_OUTER.len();
            if let Ok(mut layer) = opacities.get_mut(outer) {
                layer.0 = OPACITY_OUTER[state.outer];
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = opacity_summary(*state);
            }
        },
    );

    let inner_btn = button(cx, controls, "Inner opacity");
    cx.commands.entity(inner_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut OpacityState>,
              mut opacities: Query<&mut UiOpacity>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.inner = (state.inner + 1) % OPACITY_INNER.len();
            if let Ok(mut layer) = opacities.get_mut(inner) {
                layer.0 = OPACITY_INNER[state.inner];
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = opacity_summary(*state);
            }
        },
    );

    let reset_btn = button(cx, controls, "Reset");
    cx.commands.entity(reset_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut OpacityState>,
              mut opacities: Query<&mut UiOpacity>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.outer = 0;
            state.inner = 0;
            if let Ok(mut layer) = opacities.get_mut(outer) {
                layer.0 = 1.0;
            }
            if let Ok(mut layer) = opacities.get_mut(inner) {
                layer.0 = 1.0;
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = opacity_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D12: ClipRect
// ---------------------------------------------------------------------------

const CLIP_RECT_WIDTHS: [f32; 3] = [180.0, 240.0, 320.0];

/// Clip behaviour and clip width indices for the `ClipRect` sample.
#[derive(Component, Clone, Copy)]
struct ClipRectState {
    clip: bool,
    width: usize,
}

/// Formats the clip behaviour, clip width and how much of the 360 px strip is hidden.
fn clip_rect_summary(state: ClipRectState) -> String {
    let width = CLIP_RECT_WIDTHS[state.width];
    let hidden = (360.0 - width).max(0.0);
    format!(
        "{} · width {:.0} px · 360 px strip · {:.0} px clipped",
        if state.clip { "HardEdge" } else { "None" },
        width,
        if state.clip { hidden } else { 0.0 }
    )
}

/// Builds the `ClipRect` sample: a fixed strip inside a resizable rectangular clip box.
pub(super) fn cliprect(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "ClipRect",
        "Axis-aligned rectangular clipping: toggle HardEdge/None and resize the clip box.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Overflowing tile strip");
    let stage = Column::new()
        .w_full()
        .h_px(88.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .spawn_into(cx.commands, Some(card));
    let clip = ClipRect::new()
        .clip_behavior(UiClipBehavior::HardEdge)
        .fluid_w(240.0)
        .h_px(56.0)
        .rounded(8.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(stage));
    let mut strip = Row::new().w_px(360.0).h_px(56.0).spacing(0.0);
    strip.style_mut().flex_shrink = 0.0;
    let strip = strip.spawn_into(cx.commands, Some(clip));
    for (index, color) in [ACCENT, ACCENT2, ACCENT3, ACCENT4].into_iter().enumerate() {
        Container::new()
            .size_px(90.0, 56.0)
            .bg(color)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(
                UiText::new(format!("{}", index + 1))
                    .size(13.0)
                    .color(Color::WHITE),
            )
            .spawn_into(cx.commands, Some(strip));
    }

    let controls = wrap_row(cx, card);
    let state = ClipRectState {
        clip: true,
        width: 1,
    };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, clip_rect_summary(state));

    let clip_btn = button(cx, controls, "Clip behavior");
    cx.commands.entity(clip_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ClipRectState>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.clip = !state.clip;
            if let Ok(mut node) = nodes.get_mut(clip) {
                node.overflow = if state.clip {
                    Overflow::clip()
                } else {
                    Overflow::DEFAULT
                };
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = clip_rect_summary(*state);
            }
        },
    );

    let width_btn = button(cx, controls, "Width");
    cx.commands.entity(width_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ClipRectState>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.width = (state.width + 1) % CLIP_RECT_WIDTHS.len();
            if let Ok(mut node) = nodes.get_mut(clip) {
                node.width = Val::Px(CLIP_RECT_WIDTHS[state.width]);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = clip_rect_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D13: ClipRRect
// ---------------------------------------------------------------------------

const CLIP_RRECT_RADII: [f32; 3] = [8.0, 16.0, 28.0];

/// Clip behaviour, corner radius and backdrop indices plus the current preview entity.
#[derive(Component, Clone, Copy)]
struct ClipRRectState {
    clip: bool,
    radius: usize,
    backdrop: bool,
    preview: Entity,
}

/// Formats the rounded-clip behaviour, radius and backdrop state.
fn clip_rrect_summary(state: ClipRRectState) -> String {
    format!(
        "{} · radius {:.0} px · backdrop {}",
        if state.clip { "HardEdge" } else { "None" },
        CLIP_RRECT_RADII[state.radius],
        if state.backdrop { "on" } else { "off" }
    )
}

/// Builds a rounded clip container with an oversized child for the current state.
fn clip_rrect_element(state: ClipRRectState) -> ClipRRect {
    let behavior = if state.clip {
        UiClipBehavior::HardEdge
    } else {
        UiClipBehavior::None
    };
    let mut clip = ClipRRect::new(CLIP_RRECT_RADII[state.radius])
        .clip_behavior(behavior)
        .size_px(200.0, 120.0)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center);
    if state.clip && state.backdrop {
        clip = clip.backdrop_color(PANEL_LIGHT);
    }
    clip.child(
        Container::new()
            .size_px(260.0, 160.0)
            .bg(ACCENT)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(
                UiText::new("Rounded clip content")
                    .size(14.0)
                    .color(Color::WHITE),
            ),
    )
}

/// The setting changed by one `ClipRRect` control button.
#[derive(Clone, Copy)]
enum ClipRRectOp {
    Clip,
    Radius,
    Backdrop,
}

/// Attaches an observer to `button_entity` that applies `op` and rebuilds the preview.
fn observe_clip_rrect_op(
    cx: &mut SampleContext<'_, '_, '_>,
    button_entity: Entity,
    card: Entity,
    slot: Entity,
    label: Entity,
    op: ClipRRectOp,
) {
    cx.commands.entity(button_entity).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ClipRRectState>,
              mut texts: Query<&mut Text>,
              mut commands: Commands| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            match op {
                ClipRRectOp::Clip => state.clip = !state.clip,
                ClipRRectOp::Radius => {
                    state.radius = (state.radius + 1) % CLIP_RRECT_RADII.len();
                }
                ClipRRectOp::Backdrop => state.backdrop = !state.backdrop,
            }
            let old = state.preview;
            commands.entity(old).despawn();
            let preview = clip_rrect_element(*state).spawn_into(&mut commands, Some(slot));
            state.preview = preview;
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = clip_rrect_summary(*state);
            }
        },
    );
}

/// Builds the `ClipRRect` sample: a rounded clip preview with behaviour, radius and backdrop
/// controls.
pub(super) fn cliprrect(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "ClipRRect",
        "Rounded clipping with optional backdrop corner-cutout occluders.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Rounded clip preview");
    let slot = Column::new()
        .fluid_w(360.0)
        .h_px(220.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(card));
    let mut state = ClipRRectState {
        clip: true,
        radius: 1,
        backdrop: true,
        preview: Entity::PLACEHOLDER,
    };
    let preview = clip_rrect_element(state).spawn_into(cx.commands, Some(slot));
    state.preview = preview;
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, clip_rrect_summary(state));
    let controls = wrap_row(cx, card);
    for (text, op) in [
        ("Clip behavior", ClipRRectOp::Clip),
        ("Radius", ClipRRectOp::Radius),
        ("Backdrop", ClipRRectOp::Backdrop),
    ] {
        let button_entity = button(cx, controls, text);
        observe_clip_rrect_op(cx, button_entity, card, slot, label, op);
    }
}

// ---------------------------------------------------------------------------
// FND-D14: ClipOval
// ---------------------------------------------------------------------------

const CLIP_OVAL_SHAPES: [(f32, f32); 2] = [(140.0, 140.0), (200.0, 130.0)];
const CLIP_OVAL_COLORS: [Color; 3] = [ACCENT, ACCENT2, ACCENT3];
const CLIP_OVAL_COLOR_NAMES: [&str; 3] = ["blue", "orange", "green"];

/// Clip behaviour, shape and child palette indices for the `ClipOval` sample.
#[derive(Component, Clone, Copy)]
struct ClipOvalState {
    clip: bool,
    ellipse: bool,
    palette: usize,
}

/// Formats the oval clip behaviour, shape dimensions and child color name.
fn clip_oval_summary(state: ClipOvalState) -> String {
    let (width, height) = CLIP_OVAL_SHAPES[usize::from(state.ellipse)];
    format!(
        "{} · {} ({width:.0}×{height:.0}) · child {}",
        if state.clip { "HardEdge" } else { "None" },
        if state.ellipse { "ellipse" } else { "circle" },
        CLIP_OVAL_COLOR_NAMES[state.palette]
    )
}

/// Builds the `ClipOval` sample: an oval clip with controls for behaviour, shape and child color.
pub(super) fn clipoval(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "ClipOval",
        "Oval and circular clip containers; toggle clip behavior, shape, and overflowing child color.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Oval clipping");
    caption(
        cx,
        card,
        "Note: the rectangular scissor clips this oval to a rectangle, so the corners remain square (documented Bevy limitation).",
    );
    let slot = Column::new()
        .fluid_w(360.0)
        .h_px(230.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(card));
    let oval = ClipOval::new()
        .clip_behavior(UiClipBehavior::HardEdge)
        .size_px(CLIP_OVAL_SHAPES[1].0, CLIP_OVAL_SHAPES[1].1)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .bg(Color::srgb(0.10, 0.12, 0.17))
        .spawn_into(cx.commands, Some(slot));
    let child = Container::new()
        .size_px(260.0, 180.0)
        .bg(CLIP_OVAL_COLORS[0])
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Overflowing child")
                .size(14.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(oval));

    let controls = wrap_row(cx, card);
    let state = ClipOvalState {
        clip: true,
        ellipse: true,
        palette: 0,
    };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, clip_oval_summary(state));

    let clip_btn = button(cx, controls, "Clip behavior");
    cx.commands.entity(clip_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ClipOvalState>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.clip = !state.clip;
            if let Ok(mut node) = nodes.get_mut(oval) {
                node.overflow = if state.clip {
                    Overflow::clip()
                } else {
                    Overflow::DEFAULT
                };
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = clip_oval_summary(*state);
            }
        },
    );

    let shape_btn = button(cx, controls, "Shape");
    cx.commands.entity(shape_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ClipOvalState>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.ellipse = !state.ellipse;
            let (width, height) = CLIP_OVAL_SHAPES[usize::from(state.ellipse)];
            if let Ok(mut node) = nodes.get_mut(oval) {
                node.width = Val::Px(width);
                node.height = Val::Px(height);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = clip_oval_summary(*state);
            }
        },
    );

    let color_btn = button(cx, controls, "Child color");
    cx.commands.entity(color_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ClipOvalState>,
              mut colors: Query<&mut BackgroundColor>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.palette = (state.palette + 1) % CLIP_OVAL_COLORS.len();
            if let Ok(mut color) = colors.get_mut(child) {
                color.0 = CLIP_OVAL_COLORS[state.palette];
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = clip_oval_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D15: UiBackdropFilter
// ---------------------------------------------------------------------------

const BACKDROP_SIGMAS: [f32; 4] = [0.0, 6.0, 12.0, 24.0];
const BACKDROP_GRAYSCALE: [f32; 20] = [
    0.2126, 0.7152, 0.0722, 0.0, 0.0, 0.2126, 0.7152, 0.0722, 0.0, 0.0, 0.2126, 0.7152, 0.0722,
    0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
];

/// Blur sigma, enabled flag and color-matrix indices for the `UiBackdropFilter` sample.
#[derive(Component, Clone, Copy)]
struct BackdropState {
    blur: usize,
    enabled: bool,
    matrix: usize,
}

/// Builds a `UiBackdropFilter` from the current blur, matrix and enabled state.
fn build_backdrop_filter(state: BackdropState) -> UiBackdropFilter {
    let matrix = if state.matrix == 0 {
        IDENTITY_COLOR_MATRIX
    } else {
        BACKDROP_GRAYSCALE
    };
    UiBackdropFilter::new(BACKDROP_SIGMAS[state.blur], matrix, state.enabled)
}

/// Formats the filter specification and whether a host backdrop pass would paint.
fn backdrop_summary(state: BackdropState, filter: &UiBackdropFilter) -> String {
    format!(
        "sigma {:.1} dp · enabled {} · matrix {} · paints() {}",
        filter.sigma_dp,
        filter.enabled,
        if state.matrix == 0 {
            "identity"
        } else {
            "grayscale"
        },
        filter.paints()
    )
}

/// Builds the `UiBackdropFilter` sample: a translucent surface over stripes with filter controls.
pub(super) fn backdrop_filter(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "UiBackdropFilter",
        "The component records a pending blur/color-matrix specification; stock bevy_ui keeps the translucent fill fallback.",
    );
    let card = panel(cx, page, 800.0);
    heading(cx, card, "Filter specification surface");
    let stage = Stack::new()
        .fluid_w(720.0)
        .h_px(190.0)
        .rounded(14.0)
        .clip(true)
        .bg(PANEL)
        .spawn_into(cx.commands, Some(card));
    let stripes = Row::new()
        .size_full()
        .spacing(0.0)
        .spawn_into(cx.commands, Some(stage));
    for (index, color) in [
        ACCENT,
        ACCENT2,
        ACCENT3,
        ACCENT4,
        Color::srgb(0.82, 0.36, 0.65),
    ]
    .into_iter()
    .enumerate()
    {
        let mut stripe = Container::new()
            .width(Val::Percent(20.0))
            .h_full()
            .flex_grow(1.0)
            .bg(color);
        // Only the outer corners honour the stage rounding (14 px).
        if index == 0 {
            stripe.style_mut().border_radius.top_left = Val::Px(14.0).into();
            stripe.style_mut().border_radius.bottom_left = Val::Px(14.0).into();
        }
        if index == 4 {
            stripe.style_mut().border_radius.top_right = Val::Px(14.0).into();
            stripe.style_mut().border_radius.bottom_right = Val::Px(14.0).into();
        }
        stripe.spawn_into(cx.commands, Some(stripes));
    }
    let surface = Positioned::new()
        .left(Val::Percent(20.0))
        .right(Val::Percent(20.0))
        .top(Val::Percent(24.0))
        .h_px(100.0)
        .rounded(18.0)
        .bg(Color::srgba(0.12, 0.14, 0.20, 0.82))
        .border(1.0, Color::srgba(1.0, 1.0, 1.0, 0.25))
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("UiBackdropFilter surface (translucent fallback)")
                .size(15.0)
                .color(TEXT)
                .align(UiTextAlign::Center),
        )
        .spawn_into(cx.commands, Some(stage));
    let state = BackdropState {
        blur: 2,
        enabled: true,
        matrix: 0,
    };
    let initial = build_backdrop_filter(state);
    cx.commands.entity(surface).insert(initial);
    let controls = wrap_row(cx, card);
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, backdrop_summary(state, &initial));

    let blur_btn = button(cx, controls, "Blur");
    cx.commands.entity(blur_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut BackdropState>,
              mut filters: Query<&mut UiBackdropFilter>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.blur = (state.blur + 1) % BACKDROP_SIGMAS.len();
            let filter = build_backdrop_filter(*state);
            if let Ok(mut current) = filters.get_mut(surface) {
                *current = filter;
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = backdrop_summary(*state, &filter);
            }
        },
    );

    let enabled_btn = button(cx, controls, "Enabled");
    cx.commands.entity(enabled_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut BackdropState>,
              mut filters: Query<&mut UiBackdropFilter>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.enabled = !state.enabled;
            let filter = build_backdrop_filter(*state);
            if let Ok(mut current) = filters.get_mut(surface) {
                *current = filter;
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = backdrop_summary(*state, &filter);
            }
        },
    );

    let matrix_btn = button(cx, controls, "Color matrix");
    cx.commands.entity(matrix_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut BackdropState>,
              mut filters: Query<&mut UiBackdropFilter>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.matrix = (state.matrix + 1) % 2;
            let filter = build_backdrop_filter(*state);
            if let Ok(mut current) = filters.get_mut(surface) {
                *current = filter;
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = backdrop_summary(*state, &filter);
            }
        },
    );
    caption(
        cx,
        card,
        "No CPU blur is faked: paints() reports whether a host backdrop pass would do work.",
    );
}

// ---------------------------------------------------------------------------
// FND-D16: TransformBox
// ---------------------------------------------------------------------------

const TRANSFORM_TRANSLATIONS: [(f32, f32); 4] =
    [(0.0, 0.0), (24.0, -16.0), (-32.0, 18.0), (48.0, 28.0)];
const TRANSFORM_SCALES: [(f32, f32); 4] = [(1.0, 1.0), (1.25, 0.8), (0.75, 1.25), (1.4, 1.4)];
const TRANSFORM_ROTATIONS: [f32; 4] = [0.0, 0.25, -0.35, 0.7];

/// Translation, scale and rotation indices for the `TransformBox` sample.
#[derive(Component, Clone, Copy)]
struct TransformState {
    translate: usize,
    scale: usize,
    rotate: usize,
}

/// Formats the current translation, scale and rotation in both radians and degrees.
fn transform_summary(state: TransformState) -> String {
    let translation = TRANSFORM_TRANSLATIONS[state.translate];
    let scale = TRANSFORM_SCALES[state.scale];
    let rotation = TRANSFORM_ROTATIONS[state.rotate];
    format!(
        "translate ({:+.0}, {:+.0}) px · scale ({:.2}, {:.2}) · rotate {:.2} rad ({:.0}°)",
        translation.0,
        translation.1,
        scale.0,
        scale.1,
        rotation,
        rotation.to_degrees()
    )
}

/// Writes the state's translation, scale and rotation onto the entity's `UiTransform`.
fn apply_transform(
    state: TransformState,
    entity: Entity,
    transforms: &mut Query<&mut UiTransform>,
) {
    let translation = TRANSFORM_TRANSLATIONS[state.translate];
    let scale = TRANSFORM_SCALES[state.scale];
    let rotation = TRANSFORM_ROTATIONS[state.rotate];
    if let Ok(mut transform) = transforms.get_mut(entity) {
        transform.translation = Val2::new(Val::Px(translation.0), Val::Px(translation.1));
        transform.scale = Vec2::new(scale.0, scale.1);
        transform.rotation = Rot2::radians(rotation);
    }
}

/// Builds the `TransformBox` sample: a transformed card next to a sibling that stays in place.
pub(super) fn transformbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "TransformBox",
        "Visual transforms move, scale, and rotate the card while the layout box stays reserved.",
    );
    let card = panel(cx, page, 800.0);
    heading(cx, card, "Transform preview");
    let stage = Row::new()
        .fluid_w(740.0)
        .min_height_px(220.0)
        .padding(20.0)
        .spacing(16.0)
        .wrap_row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(card));
    let transform = TransformBox::new(Vec2::ZERO, Vec2::ONE, 0.0)
        .child(
            Container::new()
                .size_px(200.0, 100.0)
                .rounded(12.0)
                .bg(ACCENT)
                .border(2.0, Color::srgb(0.75, 0.85, 1.0))
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(
                    UiText::new("Transformed card")
                        .size(15.0)
                        .color(Color::WHITE),
                ),
        )
        .spawn_into(cx.commands, Some(stage));
    Container::new()
        .size_px(180.0, 96.0)
        .rounded(12.0)
        .bg(PANEL)
        .border(1.0, BORDER)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Sibling stays put").size(13.0).color(TEXT))
        .spawn_into(cx.commands, Some(stage));

    let controls = wrap_row(cx, card);
    let state = TransformState {
        translate: 0,
        scale: 0,
        rotate: 0,
    };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, transform_summary(state));

    let translate_btn = button(cx, controls, "Translate");
    cx.commands.entity(translate_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut TransformState>,
              mut transforms: Query<&mut UiTransform>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.translate = (state.translate + 1) % TRANSFORM_TRANSLATIONS.len();
            apply_transform(*state, transform, &mut transforms);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = transform_summary(*state);
            }
        },
    );

    let scale_btn = button(cx, controls, "Scale");
    cx.commands.entity(scale_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut TransformState>,
              mut transforms: Query<&mut UiTransform>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.scale = (state.scale + 1) % TRANSFORM_SCALES.len();
            apply_transform(*state, transform, &mut transforms);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = transform_summary(*state);
            }
        },
    );

    let rotate_btn = button(cx, controls, "Rotate");
    cx.commands.entity(rotate_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut TransformState>,
              mut transforms: Query<&mut UiTransform>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.rotate = (state.rotate + 1) % TRANSFORM_ROTATIONS.len();
            apply_transform(*state, transform, &mut transforms);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = transform_summary(*state);
            }
        },
    );

    let reset_btn = button(cx, controls, "Reset");
    cx.commands.entity(reset_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut TransformState>,
              mut transforms: Query<&mut UiTransform>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.translate = 0;
            state.scale = 0;
            state.rotate = 0;
            apply_transform(*state, transform, &mut transforms);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = transform_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D17: FractionalTranslation
// ---------------------------------------------------------------------------

const FRACTIONAL_X: [f32; 4] = [-0.25, 0.0, 0.25, 0.5];
const FRACTIONAL_Y: [f32; 4] = [-0.25, 0.0, 0.1, 0.35];

/// Horizontal and vertical offset indices for the `FractionalTranslation` sample.
#[derive(Component, Clone, Copy)]
struct FractionalState {
    x: usize,
    y: usize,
}

/// Formats the offset as a percentage and as pixels of the 120×80 tile.
fn fractional_summary(state: FractionalState) -> String {
    let x = FRACTIONAL_X[state.x];
    let y = FRACTIONAL_Y[state.y];
    format!(
        "offset ({:+.0}%, {:+.0}%) of 120×80 = ({:+.0}, {:+.0}) px",
        x * 100.0,
        y * 100.0,
        x * 120.0,
        y * 80.0
    )
}

/// Writes the state's fractional offset onto the entity's `UiTransform`.
fn apply_fractional(
    state: FractionalState,
    entity: Entity,
    transforms: &mut Query<&mut UiTransform>,
) {
    let x = FRACTIONAL_X[state.x];
    let y = FRACTIONAL_Y[state.y];
    if let Ok(mut transform) = transforms.get_mut(entity) {
        *transform = UiTransform {
            translation: Val2::new(Val::Percent(x * 100.0), Val::Percent(y * 100.0)),
            ..UiTransform::IDENTITY
        };
    }
}

/// Builds the `FractionalTranslation` sample: a tile shifted inside an outlined layout slot.
pub(super) fn fractional_translation(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "FractionalTranslation",
        "Shift a subtree by a fraction of its own size; the outlined layout slot stays empty.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Fractional offset preview");
    let stage = Container::new()
        .fluid_w(700.0)
        .h_px(230.0)
        .padding(30.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(card));
    let slot = Container::new()
        .size_px(120.0, 80.0)
        .border(1.0, MUTED)
        .rounded(10.0)
        .spawn_into(cx.commands, Some(stage));
    let mover = FractionalTranslation::new(Vec2::new(FRACTIONAL_X[2], FRACTIONAL_Y[2]))
        .size_px(120.0, 80.0)
        .child(
            Container::new()
                .size_full()
                .rounded(10.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Slide tile").size(13.0).color(Color::WHITE)),
        )
        .spawn_into(cx.commands, Some(slot));

    let controls = wrap_row(cx, card);
    let state = FractionalState { x: 2, y: 2 };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, fractional_summary(state));

    let x_btn = button(cx, controls, "Offset X");
    cx.commands.entity(x_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut FractionalState>,
              mut transforms: Query<&mut UiTransform>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.x = (state.x + 1) % FRACTIONAL_X.len();
            apply_fractional(*state, mover, &mut transforms);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = fractional_summary(*state);
            }
        },
    );

    let y_btn = button(cx, controls, "Offset Y");
    cx.commands.entity(y_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut FractionalState>,
              mut transforms: Query<&mut UiTransform>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.y = (state.y + 1) % FRACTIONAL_Y.len();
            apply_fractional(*state, mover, &mut transforms);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = fractional_summary(*state);
            }
        },
    );

    let reset_btn = button(cx, controls, "Reset");
    cx.commands.entity(reset_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut FractionalState>,
              mut transforms: Query<&mut UiTransform>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.x = 1;
            state.y = 1;
            apply_fractional(*state, mover, &mut transforms);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = fractional_summary(*state);
            }
        },
    );
}
