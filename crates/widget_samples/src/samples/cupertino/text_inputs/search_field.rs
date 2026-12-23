//! `CUP-T02`: CupertinoSearchTextField (`cupertino-cupertinosearchtextfield`).

use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoEditingComplete, CupertinoIcon,
    CupertinoOverlayVisibilityMode, CupertinoSearchSuffixTapBehavior, CupertinoSearchSuffixTapped,
    CupertinoSearchTextField, CupertinoSubmitted, CupertinoTapOutside, CupertinoTextChanged,
};
use bevy_ui_foundation::{
    AnyUiElement, IntoUiElement, ParentElement, ScrollAxis, ScrollView, ScrollViewState,
};
use std::cell::Cell;
use std::rc::Rc;

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_cell, spawn_node, spawn_row,
    spawn_scroll_body, spawn_text, spawn_text_weighted, status_pill, update_status, wrap_text,
};

const FRAMEWORKS: [&str; 10] = [
    "Swift", "Kotlin", "Rust", "Bevy", "Fuchsia", "Flutter", "Go", "C++", "Python", "Ruby",
];

/// Marks the status pill that mirrors search field events.
#[derive(Component)]
struct T02Status;

/// Marks the inner scroll view whose offset fades the search chrome.
#[derive(Component)]
struct T02FadeScroll;

/// A button request to jump the inner list to a vertical offset in pixels.
#[derive(Component)]
struct T02ScrollCommand(f32);

/// The two labels that show a live query and its matches.
#[derive(Clone, Copy)]
struct SearchLive {
    query_label: Entity,
    results_label: Entity,
}

/// Returns the framework names that contain `query`, ignoring case.
fn filter_items(query: &str) -> Vec<&'static str> {
    let needle = query.to_lowercase();
    FRAMEWORKS
        .iter()
        .copied()
        .filter(|item| item.to_lowercase().contains(&needle))
        .collect()
}

/// Observes one search field and mirrors its events into the status labels.
fn observe_search(
    cx: &mut SampleContext<'_, '_, '_>,
    field: Entity,
    tag: &'static str,
    status: Entity,
    live: Option<SearchLive>,
) {
    cx.commands.entity(field).observe(
        move |changed: On<CupertinoTextChanged>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!("{tag}: \"{}\" (CupertinoTextChanged)", changed.text),
            );
            if let Some(live) = live {
                let matches = filter_items(&changed.text);
                update_status(
                    &mut texts,
                    live.query_label,
                    format!("Query: \"{}\"", changed.text),
                );
                let listed = if matches.is_empty() {
                    "No matches".to_owned()
                } else {
                    matches.join(", ")
                };
                update_status(
                    &mut texts,
                    live.results_label,
                    format!("Results ({}): {listed}", matches.len()),
                );
            }
        },
    );
    cx.commands.entity(field).observe(
        move |submitted: On<CupertinoSubmitted>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!(
                    "{tag}: submitted \"{}\" (CupertinoSubmitted · Search action)",
                    submitted.value
                ),
            );
        },
    );
    cx.commands.entity(field).observe(
        move |_complete: On<CupertinoEditingComplete>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!("{tag}: editing complete (CupertinoEditingComplete)"),
            );
        },
    );
    cx.commands.entity(field).observe(
        move |_outside: On<CupertinoTapOutside>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!("{tag}: tap outside (CupertinoTapOutside; notification only)"),
            );
        },
    );
    cx.commands.entity(field).observe(
        move |_tapped: On<CupertinoSearchSuffixTapped>, mut texts: Query<&mut Text>| {
            update_status(
                &mut texts,
                status,
                format!("{tag}: suffix tapped (CupertinoSearchSuffixTapped) — text kept"),
            );
        },
    );
}

/// Jumps the fading list to the requested offset and reports the result.
fn on_scroll_command(
    event: On<CupertinoActivated>,
    commands: Query<&T02ScrollCommand>,
    mut scrolls: Query<&mut ScrollViewState, With<T02FadeScroll>>,
    mut status: Query<&mut Text, With<T02Status>>,
) {
    let Ok(command) = commands.get(event.entity) else {
        return;
    };
    if let Ok(mut state) = scrolls.single_mut() {
        let _ = state.jump_to(Vec2::new(0.0, command.0));
    }
    for mut text in &mut status {
        text.0 = if command.0 > 0.0 {
            format!(
                "Scroll fade: inner list jumped to {:.0} px — search icons and placeholder fade out.",
                command.0
            )
        } else {
            "Scroll fade: inner list returned to 0 px — search chrome restored.".to_owned()
        };
    }
}

/// Spawns the `CupertinoSearchTextField` sample page.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoSearchTextField",
        "iOS search fields with live filtering, default and custom suffix taps, styled and disabled variants, and scroll-linked chrome fading.",
    );
    ensure_icon_font(cx);
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Search, edit, or tap the suffix icon; CupertinoTextChanged, CupertinoSubmitted, CupertinoTapOutside, and CupertinoSearchSuffixTapped report here.",
    );
    cx.commands.entity(status).insert(T02Status);
    let body = spawn_scroll_body(cx, page);

    // Live filtering search.
    let live_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        live_card,
        "Live search",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        live_card,
        "Type to filter the framework list case-insensitively; the default ClearText suffix empties the query and emits CupertinoTextChanged. Enter uses the search field's fixed Search action, emitting editing-complete then submitted.",
    );
    let query_label = spawn_text(
        cx,
        live_card,
        "Query: \"\"",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    wrap_text(cx, query_label);
    let results_label = spawn_text(
        cx,
        live_card,
        format!("Results ({}): {}", FRAMEWORKS.len(), FRAMEWORKS.join(", ")),
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    wrap_text(cx, results_label);
    let search = CupertinoSearchTextField::new()
        .placeholder("Search frameworks")
        .accessibility_label("Search frameworks")
        .on_suffix_tap(CupertinoSearchSuffixTapBehavior::ClearText)
        .spawn(cx.commands, live_card, theme);
    observe_search(
        cx,
        search,
        "Live search",
        status,
        Some(SearchLive {
            query_label,
            results_label,
        }),
    );

    // Suffix behaviors and styled variants.
    let variants = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        variants,
        "Suffix behaviors and variants",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 14.0);

    let clear_cell = spawn_cell(cx, row);
    spawn_text(
        cx,
        clear_cell,
        "ClearText suffix",
        13.0,
        CupertinoColors::LABEL,
    );
    let clear_search = CupertinoSearchTextField::new()
        .placeholder("Search")
        .query("swift")
        .accessibility_label("ClearText search")
        .on_suffix_tap(CupertinoSearchSuffixTapBehavior::ClearText)
        .spawn(cx.commands, clear_cell, theme);
    observe_search(cx, clear_search, "ClearText search", status, None);

    let custom_cell = spawn_cell(cx, row);
    spawn_text(
        cx,
        custom_cell,
        "Custom suffix tap",
        13.0,
        CupertinoColors::LABEL,
    );
    let custom_search = CupertinoSearchTextField::new()
        .placeholder("Search")
        .query("custom query")
        .accessibility_label("Custom suffix search")
        .on_suffix_tap(CupertinoSearchSuffixTapBehavior::Custom)
        .spawn(cx.commands, custom_cell, theme);
    observe_search(cx, custom_search, "Custom suffix search", status, None);

    let disabled_cell = spawn_cell(cx, row);
    spawn_text(cx, disabled_cell, "Disabled", 13.0, CupertinoColors::LABEL);
    let _disabled = CupertinoSearchTextField::new()
        .placeholder("Disabled search")
        .disabled(true)
        .accessibility_label("Disabled search")
        .spawn(cx.commands, disabled_cell, theme);

    let styled_cell = spawn_cell(cx, row);
    spawn_text(cx, styled_cell, "Styled pill", 13.0, CupertinoColors::LABEL);
    let styled_search = CupertinoSearchTextField::new()
        .placeholder("Search")
        .query("styled")
        .accessibility_label("Styled search")
        .prefix_icon(CupertinoIcon::Search)
        .suffix_icon(CupertinoIcon::XmarkCircleFill)
        .item_color(CupertinoColors::SYSTEM_BLUE)
        .item_size(18.0)
        .background_color(CupertinoColors::SECONDARY_SYSTEM_FILL)
        .border_radius(18.0)
        .suffix_mode(CupertinoOverlayVisibilityMode::WhileEditing)
        .spawn(cx.commands, styled_cell, theme);
    observe_search(cx, styled_search, "Styled search", status, None);

    spawn_caption(
        cx,
        variants,
        "ClearText clears through the shared text pipeline while Custom leaves the query untouched and emits CupertinoSearchSuffixTapped for the host. Styled search overrides icon colour and size, background fill, and corner radius. Disabled fields reject focus, edits, and events.",
    );

    // Scroll-linked chrome fade.
    let fade_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        fade_card,
        "Scroll fade · scroll_entity",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        fade_card,
        "The search field below is bound to the inner ScrollView with scroll_entity. Scroll the list with the wheel or drag, or use the buttons: as the offset approaches the field height, the magnifier/clear icons and placeholder fade out and the top text inset halves. Scroll back to restore them.",
    );

    let inner_slot = Rc::new(Cell::new(Entity::PLACEHOLDER));
    let child_slot = Rc::clone(&inner_slot);
    let scroll = ScrollView::new(ScrollAxis::Vertical)
        .show_scrollbar(true)
        .child(AnyUiElement::from_fn(move |commands, parent| {
            let Some(parent) = parent else {
                return Entity::PLACEHOLDER;
            };
            let inner = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        row_gap: Val::Px(6.0),
                        padding: UiRect::all(Val::Px(8.0)),
                        ..default()
                    },
                    ChildOf(parent),
                ))
                .id();
            child_slot.set(inner);
            inner
        }))
        .spawn_into(cx.commands, Some(fade_card));
    cx.commands
        .entity(scroll)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
            node.height = Val::Px(200.0);
            node.flex_grow = 0.0;
            node.flex_shrink = 0.0;
        });
    cx.commands.entity(scroll).insert(T02FadeScroll);
    let inner = inner_slot.get();
    let bound_search = CupertinoSearchTextField::new()
        .placeholder("Search notes")
        .accessibility_label("Search notes (scroll fade)")
        .scroll_entity(scroll)
        .spawn(cx.commands, inner, theme);
    observe_search(cx, bound_search, "Scroll-fade search", status, None);
    for index in 1..=14 {
        let row = spawn_node(
            cx,
            inner,
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
        );
        let fill = CupertinoColors::TERTIARY_SYSTEM_FILL;
        cx.commands
            .entity(row)
            .insert(BackgroundColor(theme.resolved_color(&fill)));
        spawn_text(
            cx,
            row,
            format!("Note {index}: scroll the list to fade the search chrome"),
            12.0,
            CupertinoColors::LABEL,
        );
    }

    let buttons = spawn_row(cx, fade_card, 8.0);
    let fade_button = small_button(cx, buttons, "Scroll to fade");
    cx.commands
        .entity(fade_button)
        .insert(T02ScrollCommand(21.0))
        .observe(on_scroll_command);
    let top_button = small_button(cx, buttons, "Scroll to top");
    cx.commands
        .entity(top_button)
        .insert(T02ScrollCommand(0.0))
        .observe(on_scroll_command);
}
