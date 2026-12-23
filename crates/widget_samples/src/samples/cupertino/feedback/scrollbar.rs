//! `CUP-B03`: `CupertinoScrollbar` (`cupertino-cupertinoscrollbar`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoScrollbar, CupertinoScrollbarTrack, CupertinoScrollbarVisibility,
    CupertinoSegmentedChanged, CupertinoSegmentedControl, ScrollbarVisibilityMode,
};
use bevy_ui_foundation::{Container, IntoUiElement, ParentElement, Styled, UiText};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_dark_log_panel, spawn_scroll_body, spawn_text_weighted,
};

/// Marks the log panel that reports the selected scrollbar visibility mode.
#[derive(Component)]
struct ScrollbarStatus;

/// Builds the `CUP-B03` page with vertical and horizontal overlay scrollbars.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoScrollbar",
        "Scroll a vertical list and a horizontal carousel with iOS-style overlay scrollbars; switch between auto-fade, pinned thumb, and visible-track visibility modes.",
    );
    let body = spawn_scroll_body(cx, page);
    let theme = cx.cupertino_theme;
    let scaled = theme.scaled_font_size(13.0);

    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Scrollbar visibility mode",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "The thumb rests at 3 dp with a 1.5 dp radius, grows to 8 dp / 4 dp over 100 ms while dragged, fades over 250 ms, and waits 1200 ms of idle time before fading in Auto mode. The wrapped ScrollView spawns with show_scrollbar(false) so this overlay is the only bar.",
    );
    let segmented = CupertinoSegmentedControl::new(
        [
            (0_u32, "Auto fade"),
            (1, "Thumb only"),
            (2, "Track + thumb"),
        ],
        Some(0),
    )
    .spawn(cx.commands, controls, theme);
    let status = spawn_dark_log_panel(cx, controls, format_mode(ScrollbarVisibilityMode::Auto));
    cx.commands.entity(status).insert(ScrollbarStatus);

    let main_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        main_card,
        "Vertical list · 28 rows",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        main_card,
        "Scroll with the wheel or drag the content. Hover the viewport or drag the thumb itself to thicken it; pause in Auto mode to watch the thumb fade after 1.2 seconds.",
    );
    let label_color = theme.resolved_color(&CupertinoColors::LABEL);
    let mut bar = CupertinoScrollbar::vertical().thumb_visibility(false);
    for index in 0..28 {
        let mut line = Container::new()
            .w_full()
            .h_px(30.0)
            .padding_xy(10.0, 0.0)
            .align_items(AlignItems::Center);
        line.style_mut().flex_shrink = 0.0;
        line.style_mut().min_height = Val::Px(30.0);
        line = line.child(
            UiText::new(format!("Scroll row {:02}", index + 1))
                .size(scaled)
                .color(label_color),
        );
        bar = bar.child(line);
    }
    let vertical = bar.spawn(cx.commands, main_card);
    cx.commands
        .entity(vertical)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
            node.height = Val::Px(210.0);
            node.flex_shrink = 0.0;
        });

    cx.commands.entity(segmented).observe(
        move |changed: On<CupertinoSegmentedChanged>,
              mut tracks: Query<(&CupertinoScrollbarTrack, &mut CupertinoScrollbarVisibility)>,
              mut statuses: Query<&mut Text, With<ScrollbarStatus>>| {
            let mode = match changed.value {
                0 => ScrollbarVisibilityMode::Auto,
                1 => ScrollbarVisibilityMode::ThumbOnly,
                _ => ScrollbarVisibilityMode::ThumbAndTrack,
            };
            for (track, mut visibility) in &mut tracks {
                if track.owner != vertical {
                    continue;
                }
                visibility.mode = mode;
                visibility.foundation.mode = mode;
            }
            for mut text in &mut statuses {
                text.0 = format_mode(mode);
            }
        },
    );

    let horizontal_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        horizontal_card,
        "Horizontal carousel · 10 cards",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        horizontal_card,
        "A pinned horizontal scrollbar with its track painted; wheel or drag sideways to travel across ten 110 dp cards.",
    );
    let mut hbar = CupertinoScrollbar::horizontal()
        .thumb_visibility(true)
        .track_visibility(true);
    let palette = [
        CupertinoColors::SYSTEM_BLUE,
        CupertinoColors::SYSTEM_TEAL,
        CupertinoColors::SYSTEM_INDIGO,
        CupertinoColors::SYSTEM_PURPLE,
        CupertinoColors::SYSTEM_PINK,
        CupertinoColors::SYSTEM_ORANGE,
        CupertinoColors::SYSTEM_GREEN,
        CupertinoColors::SYSTEM_MINT,
        CupertinoColors::SYSTEM_BROWN,
        CupertinoColors::SYSTEM_GREY,
    ];
    for (index, color) in palette.iter().enumerate() {
        let mut card = Container::new()
            .w_px(110.0)
            .h_px(54.0)
            .padding(8.0)
            .bg(theme.resolved_color(color))
            .rounded(8.0)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center);
        card.style_mut().flex_shrink = 0.0;
        card.style_mut().margin = UiRect::horizontal(Val::Px(4.0));
        card = card.child(
            UiText::new(format!("Card {}", index + 1))
                .size(scaled)
                .color(Color::WHITE),
        );
        hbar = hbar.child(card);
    }
    let horizontal = hbar.spawn(cx.commands, horizontal_card);
    cx.commands
        .entity(horizontal)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
            node.height = Val::Px(72.0);
            node.flex_shrink = 0.0;
        });
}

/// Formats a visibility mode with the resting and dragged thumb dimensions.
fn format_mode(mode: ScrollbarVisibilityMode) -> String {
    let label = match mode {
        ScrollbarVisibilityMode::Auto => "Auto fade",
        ScrollbarVisibilityMode::ThumbOnly => "Thumb only",
        ScrollbarVisibilityMode::ThumbAndTrack => "Track + thumb",
        _ => "Custom mode",
    };
    format!(
        "Mode: {label} · resting 3 dp / dragged 8 dp · radius 1.5 → 4 dp · fade 250 ms · idle hold 1200 ms · SCROLLBAR_COLOR binding"
    )
}
