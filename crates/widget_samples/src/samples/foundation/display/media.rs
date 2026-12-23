//! Media and decoration samples: UiIcon, UiImage, Placeholder, Divider.

use bevy::asset::Assets;
use bevy::color::Alpha;
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{DividerAxis, GestureActivated, UiIconMarker};

use crate::runtime::SampleContext;
use crate::ui::Fluid;
use crate::ui::foundation_page;

use super::common::*;

// ---------------------------------------------------------------------------
// FND-D07: UiIcon + UiIconRegistry
// ---------------------------------------------------------------------------

const ICON_SIZES: [f32; 4] = [36.0, 52.0, 68.0, 84.0];
const ICON_COLORS: [Color; 4] = [ACCENT, ACCENT2, ACCENT3, ACCENT4];
const ICON_NAMES: [&str; 6] = ["star", "check", "heart", "play", "unknown", "refresh"];
const ICON_COLOR_NAMES: [&str; 4] = ["blue", "orange", "green", "purple"];

/// Size, color, name and star-glyph indices for the `UiIcon` sample.
#[derive(Component, Clone, Copy)]
struct IconState {
    size: usize,
    color: usize,
    name: usize,
    star_glyph: usize,
}

/// Formats the icon name, size, color, registry star glyph and fallback note.
fn icon_summary(state: IconState) -> String {
    let glyph = if state.star_glyph == 0 { "★" } else { "●" };
    format!(
        "{} · {} px · {} · registry star glyph {} · unknown uses fallback •",
        ICON_NAMES[state.name], ICON_SIZES[state.size], ICON_COLOR_NAMES[state.color], glyph
    )
}

/// Registers the demo glyphs in the `UiIconRegistry` and points it at the Inter font.
fn register_icon_glyphs(cx: &mut SampleContext<'_, '_, '_>) {
    cx.commands.queue(|world: &mut World| {
        let font = world
            .get_resource::<AssetServer>()
            .map(|server| server.load::<Font>("fonts/Inter-Variable.ttf"));
        if let Some(mut registry) = world.get_resource_mut::<UiIconRegistry>() {
            if let Some(font) = font {
                registry.set_font(font);
            }
            registry.register_glyph("check", "\u{2713}");
            registry.register_glyph("star", "\u{2605}");
            registry.register_glyph("heart", "\u{2665}");
            registry.register_glyph("arrow", "\u{2192}");
            registry.register_glyph("play", "\u{25b6}");
            registry.register_glyph("sun", "\u{2600}");
            registry.register_glyph("refresh", "\u{21bb}");
            registry.register_glyph("square", "\u{25a0}");
            registry.register_glyph("circle", "\u{25cf}");
        }
    });
}

/// Builds the `UiIcon` sample: a registry gallery plus controls for size, color, name and glyph.
pub(super) fn uiicon(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "UiIcon + UiIconRegistry",
        "Semantic icon names resolve through UiIconRegistry, with fallback and literal overrides.",
    );
    register_icon_glyphs(cx);
    let card = panel(cx, page, 860.0);
    heading(cx, card, "Registered icon gallery");
    let preview_row = wrap_row(cx, card);
    let preview_tile = Column::new()
        .size_px(132.0, 132.0)
        .spacing(4.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(preview_row));
    let preview = UiIcon::new("star")
        .size(ICON_SIZES[1])
        .color(ACCENT)
        .opacity(1.0)
        .spawn_into(cx.commands, Some(preview_tile));
    let info = Column::new()
        .main_axis_size(MainAxisSize::Min)
        .spacing(4.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(preview_row));
    caption(cx, info, "Preview icon (interactive)");
    caption(
        cx,
        info,
        "Registry glyphs: check, star, heart, arrow, play, sun, refresh",
    );
    caption(
        cx,
        info,
        "Unknown names render the fallback glyph; .glyph(...) sets a literal override.",
    );

    let gallery = wrap_row(cx, card);
    for (name, color, literal) in [
        ("check", ACCENT, None),
        ("star", ACCENT2, None),
        ("heart", ACCENT3, None),
        ("play", ACCENT4, None),
        ("sun", TEXT, None),
        ("arrow", ACCENT, None),
        ("refresh", ACCENT2, None),
        ("unknown", MUTED, None),
        ("literal", ACCENT3, Some("\u{2192}")),
    ] {
        let tile = Column::new()
            .size_px(86.0, 82.0)
            .spacing(4.0)
            .main_axis_alignment(MainAxisAlignment::Center)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .rounded(10.0)
            .bg(PANEL_LIGHT)
            .border(1.0, BORDER)
            .spawn_into(cx.commands, Some(gallery));
        let mut icon = UiIcon::new(name).size(26.0).color(color);
        if let Some(glyph) = literal {
            icon = icon.glyph(glyph);
        }
        icon.spawn_into(cx.commands, Some(tile));
        caption(cx, tile, name);
    }

    let controls = wrap_row(cx, card);
    let state = IconState {
        size: 1,
        color: 0,
        name: 0,
        star_glyph: 0,
    };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, icon_summary(state));

    let size_btn = button(cx, controls, "Size");
    cx.commands.entity(size_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut IconState>,
              mut nodes: Query<&mut Node>,
              mut fonts: Query<&mut TextFont>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.size = (state.size + 1) % ICON_SIZES.len();
            let size = ICON_SIZES[state.size];
            if let Ok(mut node) = nodes.get_mut(preview) {
                node.width = Val::Px(size);
                node.height = Val::Px(size);
            }
            if let Ok(mut font) = fonts.get_mut(preview) {
                font.font_size = FontSize::Px(size);
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = icon_summary(*state);
            }
        },
    );

    let color_btn = button(cx, controls, "Color");
    cx.commands.entity(color_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut IconState>,
              mut colors: Query<&mut TextColor>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.color = (state.color + 1) % ICON_COLORS.len();
            if let Ok(mut color) = colors.get_mut(preview) {
                color.0 = ICON_COLORS[state.color];
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = icon_summary(*state);
            }
        },
    );

    let name_btn = button(cx, controls, "Name");
    cx.commands.entity(name_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut IconState>,
              mut markers: Query<&mut UiIconMarker>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.name = (state.name + 1) % ICON_NAMES.len();
            if let Ok(mut marker) = markers.get_mut(preview) {
                marker.name = ICON_NAMES[state.name].to_owned();
            }
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = icon_summary(*state);
            }
        },
    );

    let glyph_btn = button(cx, controls, "Registry glyph");
    cx.commands.entity(glyph_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut IconState>,
              mut registry: ResMut<UiIconRegistry>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.star_glyph = (state.star_glyph + 1) % 2;
            let glyph = if state.star_glyph == 0 { "★" } else { "●" };
            registry.register_glyph("star", glyph);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = icon_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D08: UiImage + UiImageFit
// ---------------------------------------------------------------------------

const IMAGE_SIZES: [(f32, f32); 4] = [
    (240.0, 140.0),
    (140.0, 140.0),
    (300.0, 120.0),
    (180.0, 180.0),
];
const IMAGE_TINT_NAMES: [&str; 4] = ["white", "warm", "cool", "white 45%"];

/// Fit mode, size, tint and flip flags for the `UiImage` sample.
#[derive(Component, Clone, Copy)]
struct ImageState {
    fit_fill: bool,
    size: usize,
    tint: usize,
    flip_x: bool,
    flip_y: bool,
}

/// Returns the tint color and alpha for a tint index.
fn image_tint(index: usize) -> (Color, f32) {
    match index % 4 {
        0 => (Color::WHITE, 1.0),
        1 => (Color::srgb(1.0, 0.82, 0.55), 1.0),
        2 => (Color::srgb(0.55, 0.80, 1.0), 1.0),
        _ => (Color::WHITE, 0.45),
    }
}

/// Formats the fit mode, image size, tint name and flip flags.
fn image_summary(state: ImageState) -> String {
    let (width, height) = IMAGE_SIZES[state.size];
    format!(
        "fit {} · {:.0}×{:.0} px · tint {} · flip x {} / y {}",
        if state.fit_fill { "Fill" } else { "Contain" },
        width,
        height,
        IMAGE_TINT_NAMES[state.tint],
        if state.flip_x { "on" } else { "off" },
        if state.flip_y { "on" } else { "off" }
    )
}

/// Applies the state's size, fit mode, tint and flips to the image node.
fn apply_image_state(
    state: ImageState,
    image: Entity,
    nodes: &mut Query<&mut Node>,
    images: &mut Query<&mut ImageNode>,
) {
    let (width, height) = IMAGE_SIZES[state.size];
    if let Ok(mut node) = nodes.get_mut(image) {
        node.width = Val::Px(width);
        node.height = Val::Px(height);
        node.max_width = Val::Percent(100.0);
    }
    if let Ok(mut image_node) = images.get_mut(image) {
        image_node.image_mode = if state.fit_fill {
            NodeImageMode::Stretch
        } else {
            NodeImageMode::Auto
        };
        image_node.flip_x = state.flip_x;
        image_node.flip_y = state.flip_y;
        let (tint, opacity) = image_tint(state.tint);
        image_node.color = tint.with_alpha(opacity);
    }
}

/// Builds the `UiImage` sample: a procedural test image with fit, size, tint and flip controls.
pub(super) fn uiimage(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "UiImage + UiImageFit",
        "Switch between Contain and Fill, resize the node, tint, and mirror the image.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Image fit preview");
    let frame = Column::new()
        .fluid_w(720.0)
        .h_px(200.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(card));
    let image = UiImage::new(Handle::<Image>::default())
        .fit(UiImageFit::Contain)
        .fluid_w(IMAGE_SIZES[0].0)
        .h_px(IMAGE_SIZES[0].1)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(frame));
    // Procedural 64x64 image with four different quadrants, so Flip X and
    // Flip Y are visibly distinct (a symmetric dot would hide both).
    cx.commands.queue(move |world: &mut World| {
        let mut data = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64 {
            for x in 0..64 {
                let pixel: [u8; 4] = match (x < 32, y < 32) {
                    (true, true) => [255, 64, 64, 255],
                    (false, true) => [64, 255, 64, 255],
                    (true, false) => [64, 64, 255, 255],
                    (false, false) => [255, 255, 64, 255],
                };
                data.extend_from_slice(&pixel);
            }
        }
        let mut procedural = Image::default();
        procedural.data = Some(data);
        procedural.texture_descriptor.size.width = 64;
        procedural.texture_descriptor.size.height = 64;
        procedural.texture_descriptor.size.depth_or_array_layers = 1;
        let handle = world
            .get_resource_mut::<Assets<Image>>()
            .map(|mut assets| assets.add(procedural));
        if let Some(handle) = handle {
            if let Some(mut image_node) = world.get_mut::<ImageNode>(image) {
                image_node.image = handle;
            }
            return;
        }
        if let Some(server) = world.get_resource::<AssetServer>() {
            let handle: Handle<Image> = server.load("sprites/dot.png");
            if let Some(mut image_node) = world.get_mut::<ImageNode>(image) {
                image_node.image = handle;
            }
        }
    });

    let controls = wrap_row(cx, card);
    let state = ImageState {
        fit_fill: false,
        size: 0,
        tint: 0,
        flip_x: false,
        flip_y: false,
    };
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, image_summary(state));

    let fit_btn = button(cx, controls, "Fit");
    cx.commands.entity(fit_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ImageState>,
              mut nodes: Query<&mut Node>,
              mut images: Query<&mut ImageNode>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.fit_fill = !state.fit_fill;
            apply_image_state(*state, image, &mut nodes, &mut images);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = image_summary(*state);
            }
        },
    );

    let size_btn = button(cx, controls, "Size");
    cx.commands.entity(size_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ImageState>,
              mut nodes: Query<&mut Node>,
              mut images: Query<&mut ImageNode>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.size = (state.size + 1) % IMAGE_SIZES.len();
            apply_image_state(*state, image, &mut nodes, &mut images);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = image_summary(*state);
            }
        },
    );

    let tint_btn = button(cx, controls, "Tint");
    cx.commands.entity(tint_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ImageState>,
              mut nodes: Query<&mut Node>,
              mut images: Query<&mut ImageNode>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.tint = (state.tint + 1) % IMAGE_TINT_NAMES.len();
            apply_image_state(*state, image, &mut nodes, &mut images);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = image_summary(*state);
            }
        },
    );

    let flip_x_btn = button(cx, controls, "Flip X");
    cx.commands.entity(flip_x_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ImageState>,
              mut nodes: Query<&mut Node>,
              mut images: Query<&mut ImageNode>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.flip_x = !state.flip_x;
            apply_image_state(*state, image, &mut nodes, &mut images);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = image_summary(*state);
            }
        },
    );

    let flip_y_btn = button(cx, controls, "Flip Y");
    cx.commands.entity(flip_y_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ImageState>,
              mut nodes: Query<&mut Node>,
              mut images: Query<&mut ImageNode>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.flip_y = !state.flip_y;
            apply_image_state(*state, image, &mut nodes, &mut images);
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = image_summary(*state);
            }
        },
    );
}

// ---------------------------------------------------------------------------
// FND-D09: Placeholder
// ---------------------------------------------------------------------------

const PLACEHOLDER_SIZES: [(f32, f32); 3] = [(180.0, 100.0), (260.0, 140.0), (320.0, 170.0)];
const PLACEHOLDER_STROKES: [f32; 3] = [1.0, 2.0, 4.0];
const PLACEHOLDER_COLORS: [Color; 3] = [ACCENT, ACCENT2, ACCENT3];
const PLACEHOLDER_COLOR_NAMES: [&str; 3] = ["blue", "orange", "green"];
const PLACEHOLDER_SLOT_WIDTH: f32 = 700.0;
const PLACEHOLDER_SLOT_HEIGHT: f32 = 190.0;

/// Size, stroke, color, expand and child flags plus the current preview entity.
#[derive(Component, Clone, Copy)]
struct PlaceholderState {
    size: usize,
    stroke: usize,
    color: usize,
    expand: bool,
    with_child: bool,
    preview: Entity,
}

/// Formats the fallback extent, stroke width, color, expand and child state.
fn placeholder_summary(state: PlaceholderState) -> String {
    format!(
        "fallback {}×{} · stroke {} px · {} · expand {} · child {}",
        if state.expand {
            PLACEHOLDER_SLOT_WIDTH
        } else {
            PLACEHOLDER_SIZES[state.size].0
        },
        if state.expand {
            PLACEHOLDER_SLOT_HEIGHT
        } else {
            PLACEHOLDER_SIZES[state.size].1
        },
        PLACEHOLDER_STROKES[state.stroke],
        PLACEHOLDER_COLOR_NAMES[state.color],
        if state.expand { "on" } else { "off" },
        if state.with_child { "on" } else { "off" }
    )
}

/// Builds a `Placeholder` for the current state, optionally expanded and with an overlay child.
fn placeholder_element(state: PlaceholderState) -> Placeholder {
    let (width, height) = if state.expand {
        (PLACEHOLDER_SLOT_WIDTH, PLACEHOLDER_SLOT_HEIGHT)
    } else {
        PLACEHOLDER_SIZES[state.size]
    };
    let mut placeholder = Placeholder::new(width, height, PLACEHOLDER_COLORS[state.color])
        .stroke_width(PLACEHOLDER_STROKES[state.stroke]);
    if state.expand {
        placeholder = placeholder.expand();
    }
    placeholder = placeholder.max_full();
    if state.with_child {
        placeholder = placeholder.child(
            Container::new()
                .size_full()
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Overlay label").size(14.0).color(TEXT)),
        );
    }
    placeholder
}

/// The setting changed by one `Placeholder` control button.
#[derive(Clone, Copy)]
enum PlaceholderOp {
    Size,
    Stroke,
    Color,
    Expand,
    Child,
}

/// Attaches an observer to `button_entity` that applies `op` and rebuilds the preview.
fn observe_placeholder_op(
    cx: &mut SampleContext<'_, '_, '_>,
    button_entity: Entity,
    card: Entity,
    slot: Entity,
    label: Entity,
    op: PlaceholderOp,
) {
    cx.commands.entity(button_entity).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut PlaceholderState>,
              mut texts: Query<&mut Text>,
              mut commands: Commands| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            match op {
                PlaceholderOp::Size => {
                    state.size = (state.size + 1) % PLACEHOLDER_SIZES.len();
                }
                PlaceholderOp::Stroke => {
                    state.stroke = (state.stroke + 1) % PLACEHOLDER_STROKES.len();
                }
                PlaceholderOp::Color => {
                    state.color = (state.color + 1) % PLACEHOLDER_COLORS.len();
                }
                PlaceholderOp::Expand => state.expand = !state.expand,
                PlaceholderOp::Child => state.with_child = !state.with_child,
            }
            let old = state.preview;
            commands.entity(old).despawn();
            let preview = placeholder_element(*state).spawn_into(&mut commands, Some(slot));
            state.preview = preview;
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = placeholder_summary(*state);
            }
        },
    );
}

/// Builds the `Placeholder` sample: a configurable stroked box with corner diagonals.
pub(super) fn placeholder(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "Placeholder",
        "A stroked box with corner diagonals; adjust fallback extent, stroke, color, expand, and child.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Placeholder preview");
    let slot = Column::new()
        .fluid_w(PLACEHOLDER_SLOT_WIDTH)
        .h_px(PLACEHOLDER_SLOT_HEIGHT)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(card));
    let mut state = PlaceholderState {
        size: 1,
        stroke: 1,
        color: 0,
        expand: false,
        with_child: false,
        preview: Entity::PLACEHOLDER,
    };
    let preview = placeholder_element(state).spawn_into(cx.commands, Some(slot));
    state.preview = preview;
    cx.commands.entity(card).insert(state);
    let controls = wrap_row(cx, card);
    let label = status(cx, card, placeholder_summary(state));
    for (text, op) in [
        ("Size", PlaceholderOp::Size),
        ("Stroke", PlaceholderOp::Stroke),
        ("Color", PlaceholderOp::Color),
        ("Expand", PlaceholderOp::Expand),
        ("Child label", PlaceholderOp::Child),
    ] {
        let button_entity = button(cx, controls, text);
        observe_placeholder_op(cx, button_entity, card, slot, label, op);
    }
}

// ---------------------------------------------------------------------------
// FND-D10: Divider
// ---------------------------------------------------------------------------

const DIVIDER_THICKNESSES: [f32; 3] = [1.0, 2.0, 4.0];
const DIVIDER_SPACES: [f32; 4] = [8.0, 16.0, 24.0, 32.0];
const DIVIDER_INDENTS: [f32; 4] = [0.0, 12.0, 24.0, 40.0];

/// Axis, thickness, space, indent and rounding settings plus the current preview entity.
#[derive(Component, Clone, Copy)]
struct DividerState {
    horizontal: bool,
    thickness: usize,
    space: usize,
    indent: usize,
    rounded: bool,
    preview: Entity,
}

/// Formats the divider axis, thickness, space, indent and rounding.
fn divider_summary(state: DividerState) -> String {
    format!(
        "{} · {} px · space {} · indent {} · rounded {}",
        if state.horizontal {
            "Horizontal"
        } else {
            "Vertical"
        },
        DIVIDER_THICKNESSES[state.thickness],
        DIVIDER_SPACES[state.space],
        DIVIDER_INDENTS[state.indent],
        if state.rounded { "on" } else { "off" }
    )
}

/// Builds a `Divider` for the current state.
fn divider_element(state: DividerState) -> Divider {
    let axis = if state.horizontal {
        DividerAxis::Horizontal
    } else {
        DividerAxis::Vertical
    };
    let thickness = DIVIDER_THICKNESSES[state.thickness];
    let mut divider = Divider::new(axis, thickness, ACCENT)
        .space(DIVIDER_SPACES[state.space])
        .indent(DIVIDER_INDENTS[state.indent])
        .end_indent(DIVIDER_INDENTS[state.indent]);
    if state.rounded {
        divider = divider.radius((thickness * 0.5).max(1.0));
    }
    divider
}

/// The setting changed by one `Divider` control button.
#[derive(Clone, Copy)]
enum DividerOp {
    Axis,
    Thickness,
    Space,
    Indent,
    Rounded,
}

/// Attaches an observer to `button_entity` that applies `op` and rebuilds the preview.
fn observe_divider_op(
    cx: &mut SampleContext<'_, '_, '_>,
    button_entity: Entity,
    card: Entity,
    slot: Entity,
    label: Entity,
    op: DividerOp,
) {
    cx.commands.entity(button_entity).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut DividerState>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>,
              mut commands: Commands| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            match op {
                DividerOp::Axis => state.horizontal = !state.horizontal,
                DividerOp::Thickness => {
                    state.thickness = (state.thickness + 1) % DIVIDER_THICKNESSES.len();
                }
                DividerOp::Space => {
                    state.space = (state.space + 1) % DIVIDER_SPACES.len();
                }
                DividerOp::Indent => {
                    state.indent = (state.indent + 1) % DIVIDER_INDENTS.len();
                }
                DividerOp::Rounded => state.rounded = !state.rounded,
            }
            if let Ok(mut node) = nodes.get_mut(slot) {
                node.flex_direction = if state.horizontal {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                };
                node.align_items = AlignItems::Center;
                node.justify_content = JustifyContent::Center;
            }
            let old = state.preview;
            commands.entity(old).despawn();
            let preview = divider_element(*state).spawn_into(&mut commands, Some(slot));
            state.preview = preview;
            if let Ok(mut text) = texts.get_mut(label) {
                text.0 = divider_summary(*state);
            }
        },
    );
}

/// Builds the `Divider` sample: an interactive divider plus static `Divider::m3` and vertical
/// examples.
pub(super) fn divider(cx: &mut SampleContext<'_, '_, '_>) {
    let page = foundation_page(
        cx,
        "Divider",
        "Horizontal and vertical rules with thickness, space, indents, and rounded variants.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Interactive divider");
    let slot = Column::new()
        .fluid_w(700.0)
        .h_px(84.0)
        .padding(8.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(card));
    let mut state = DividerState {
        horizontal: true,
        thickness: 0,
        space: 1,
        indent: 1,
        rounded: false,
        preview: Entity::PLACEHOLDER,
    };
    let preview = divider_element(state).spawn_into(cx.commands, Some(slot));
    state.preview = preview;
    cx.commands.entity(card).insert(state);
    let label = status(cx, card, divider_summary(state));
    let controls = wrap_row(cx, card);
    for (text, op) in [
        ("Axis", DividerOp::Axis),
        ("Thickness", DividerOp::Thickness),
        ("Space", DividerOp::Space),
        ("Indent", DividerOp::Indent),
        ("Rounded", DividerOp::Rounded),
    ] {
        let button_entity = button(cx, controls, text);
        observe_divider_op(cx, button_entity, card, slot, label, op);
    }

    let static_row = wrap_row(cx, card);
    let m3_card = Column::new()
        .fluid_w(320.0)
        .main_axis_size(MainAxisSize::Min)
        .padding(10.0)
        .spacing(4.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(static_row));
    caption(cx, m3_card, "Divider::m3");
    UiText::new("Section A")
        .size(13.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(m3_card));
    Divider::m3(ACCENT3).spawn_into(cx.commands, Some(m3_card));
    UiText::new("Section B")
        .size(13.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(m3_card));

    let vertical_card = Row::new()
        .fluid_w(320.0)
        .h_px(76.0)
        .padding(8.0)
        .spacing(10.0)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(static_row));
    caption(cx, vertical_card, "Left");
    Divider::vertical(2.0, ACCENT2)
        .space(24.0)
        .indent(8.0)
        .end_indent(8.0)
        .radius(1.0)
        .spawn_into(cx.commands, Some(vertical_card));
    caption(cx, vertical_card, "Right");
}
