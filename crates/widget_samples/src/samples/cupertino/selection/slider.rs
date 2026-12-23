//! `CUP-S04`: CupertinoSlider (`cupertino-cupertinoslider`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoSlider, CupertinoSliderChangeEnded, CupertinoSliderChangeStarted,
    CupertinoSliderChanged,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, status_pill,
    update_status,
};

/// Builds the sample page with continuous, discrete, ranged, and disabled sliders.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoSlider",
        "Continuous, discrete, ranged, custom-colored, and disabled sliders with drag lifecycle events.",
    );
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Drag a slider thumb, click the track, or use arrow/Home/End/PageUp/PageDown keys when focused.",
    );

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Continuous and discrete sliders",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let header = spawn_row(cx, controls, 12.0);
    spawn_text(
        cx,
        header,
        "Continuous 0.0 - 1.0",
        13.0,
        CupertinoColors::LABEL,
    );
    let continuous_value = spawn_text(cx, header, "40%", 13.0, CupertinoColors::SECONDARY_LABEL);
    let continuous =
        CupertinoSlider::new(0.4)
            .label("Continuous value")
            .spawn(cx.commands, controls, theme);
    cx.commands
        .entity(continuous)
        .observe(
            move |changed: On<CupertinoSliderChanged>, mut texts: Query<&mut Text>| {
                let percent = (changed.value * 100.0).round();
                update_status(&mut texts, continuous_value, format!("{percent:.0}%"));
                update_status(
                    &mut texts,
                    status,
                    format!(
                        "Continuous value: {:.2} (CupertinoSliderChanged)",
                        changed.value
                    ),
                );
            },
        )
        .observe(
            move |changed: On<CupertinoSliderChangeStarted>, mut texts: Query<&mut Text>| {
                update_status(
                    &mut texts,
                    status,
                    format!("Drag started at {:.2}", changed.value),
                );
            },
        )
        .observe(
            move |changed: On<CupertinoSliderChangeEnded>, mut texts: Query<&mut Text>| {
                update_status(
                    &mut texts,
                    status,
                    format!("Drag ended at {:.2}", changed.value),
                );
            },
        );

    let header = spawn_row(cx, controls, 12.0);
    spawn_text(
        cx,
        header,
        "Discrete 0.0 - 5.0 (divisions 5)",
        13.0,
        CupertinoColors::LABEL,
    );
    let discrete_value = spawn_text(cx, header, "3 / 5", 13.0, CupertinoColors::SECONDARY_LABEL);
    let discrete = CupertinoSlider::new(3.0)
        .range(0.0, 5.0)
        .divisions(5)
        .label("Discrete rating")
        .spawn(cx.commands, controls, theme);
    cx.commands.entity(discrete).observe(
        move |changed: On<CupertinoSliderChanged>, mut texts: Query<&mut Text>| {
            let step = changed.value.round() as i32;
            update_status(&mut texts, discrete_value, format!("{step} / 5"));
            update_status(
                &mut texts,
                status,
                format!("Discrete rating: {step} of 5 (divisions 5)"),
            );
        },
    );
    spawn_caption(
        cx,
        controls,
        "Continuous sliders adjust by a tenth of their range per arrow press; discrete sliders accumulate unquantized pointer motion while snapping to steps over the 500 ms transition. Drags bracket with CupertinoSliderChangeStarted / CupertinoSliderChangeEnded.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Range, colors, and disabled state",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 24.0);

    let temp_cell = spawn_node(
        cx,
        row,
        Node {
            width: Val::Px(360.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(4.0),
            ..default()
        },
    );
    let temp_header = spawn_row(cx, temp_cell, 12.0);
    spawn_text(
        cx,
        temp_header,
        "Temperature -10 to 40",
        13.0,
        CupertinoColors::LABEL,
    );
    let temp_value = spawn_text(
        cx,
        temp_header,
        "20 C",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let temperature = CupertinoSlider::new(20.0)
        .range(-10.0, 40.0)
        .divisions(10)
        .active_color(CupertinoColors::SYSTEM_ORANGE)
        .thumb_color(CupertinoColors::SYSTEM_ORANGE)
        .label("Temperature")
        .spawn(cx.commands, temp_cell, theme);
    cx.commands.entity(temperature).observe(
        move |changed: On<CupertinoSliderChanged>, mut texts: Query<&mut Text>| {
            let value = changed.value.round() as i32;
            update_status(&mut texts, temp_value, format!("{value} C"));
            update_status(
                &mut texts,
                status,
                format!("Temperature: {value} C (active_color SYSTEM_ORANGE)"),
            );
        },
    );

    let disabled_cell = spawn_node(
        cx,
        row,
        Node {
            width: Val::Px(300.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(4.0),
            ..default()
        },
    );
    spawn_text(
        cx,
        disabled_cell,
        "Disabled slider",
        13.0,
        CupertinoColors::LABEL,
    );
    let _ = CupertinoSlider::new(0.35)
        .disabled()
        .label("Disabled slider")
        .spawn(cx.commands, disabled_cell, theme);
    spawn_caption(
        cx,
        disabled_cell,
        "No pointer or keyboard input and no tab stop.",
    );
}
