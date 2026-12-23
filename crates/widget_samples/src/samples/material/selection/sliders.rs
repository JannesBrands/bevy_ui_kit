//! Slider sample (MD3-S08).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::selection::{
    Md3ShowValueIndicator, Md3Slider, Md3SliderAllowedInteraction, Md3SliderGeneration,
    Md3SliderOrientation,
};
use bevy_ui_material::core::events::Md3SliderChanged;

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-S08: continuous, discrete, range, centered, vertical, expressive, and
/// disabled sliders with live value-change reporting.
pub(super) fn spawn_slider(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Slider",
        "Continuous, discrete, range, centered, vertical, expressive-generation, and disabled sliders with live pointer and keyboard updates.",
    );
    let status = helpers::status(
        cx,
        page,
        "Drag a handle, click a track, or focus a slider and use the arrow keys.",
    );
    let theme = cx.md3_theme;
    let section = helpers::section(cx, page, "Sliders");
    let grid = helpers::row(cx, section);

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Continuous");
    let slider = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(40.0)
        .allowed_interaction(Md3SliderAllowedInteraction::TapAndSlide)
        .spawn(cx.commands, cell, theme);
    observe_slider(cx, slider, status, "Continuous");

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Discrete with value label");
    let slider = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(40.0)
        .steps(Some(5))
        // AlwaysVisible: the default OnlyForDiscrete bubble only shows
        // while dragging, so the static preview would show no label.
        .show_value_indicator(Md3ShowValueIndicator::AlwaysVisible)
        .spawn(cx.commands, cell, theme);
    observe_slider(cx, slider, status, "Discrete");

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Range");
    let slider = Md3Slider::range()
        .bounds(0.0, 100.0)
        .value(20.0)
        .range_end(80.0)
        .spawn(cx.commands, cell, theme);
    observe_slider(cx, slider, status, "Range");

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Centered");
    let slider =
        Md3Slider::centered()
            .bounds(-1.0, 1.0)
            .value(0.35)
            .spawn(cx.commands, cell, theme);
    observe_slider(cx, slider, status, "Centered");

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Inset icon (accessible label: Volume)");
    let slider = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(60.0)
        .inset_icon()
        .label("Volume")
        .spawn(cx.commands, cell, theme);
    observe_slider(cx, slider, status, "Volume");

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Expressive 2024 discrete");
    let slider = Md3Slider::new()
        .generation(Md3SliderGeneration::M2024)
        .bounds(0.0, 100.0)
        .value(64.0)
        .steps(Some(10))
        .show_value_indicator(Md3ShowValueIndicator::AlwaysVisible)
        .spawn(cx.commands, cell, theme);
    observe_slider(cx, slider, status, "Expressive 2024");

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(30.0)
        .disabled()
        .spawn(cx.commands, cell, theme);

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Vertical");
    let slider = Md3Slider::new()
        .orientation(Md3SliderOrientation::Vertical)
        .length(140.0)
        .bounds(0.0, 100.0)
        .value(65.0)
        .spawn(cx.commands, cell, theme);
    observe_slider(cx, slider, status, "Vertical");

    let cell = helpers::cell(cx, grid, 30.0);
    helpers::caption(cx, cell, "Slide-thumb interaction only");
    let slider = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(25.0)
        .allowed_interaction(Md3SliderAllowedInteraction::SlideThumb)
        .spawn(cx.commands, cell, theme);
    observe_slider(cx, slider, status, "Slide thumb only");
}

/// Reports slider value changes, including range end and commit state, in the status pill.
fn observe_slider(
    cx: &mut SampleContext<'_, '_, '_>,
    slider: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(slider).observe(
        move |event: On<Md3SliderChanged>, mut texts: Query<&mut Text>| {
            let suffix = if event.committed { " (committed)" } else { "" };
            let message = match event.range_end {
                Some(end) => format!("{label}: {:.1} – {:.1}{suffix}", event.value, end),
                None => format!("{label}: {:.1}{suffix}", event.value),
            };
            helpers::update_status(&mut texts, status, message);
        },
    );
}
