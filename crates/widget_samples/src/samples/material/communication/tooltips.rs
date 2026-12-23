//! Tooltip sample (MD3-C09).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_material::components::communication::{
    Md3Dismissed, Md3Tooltip, Md3TooltipTriggered, dismiss_all_tooltips,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use bevy_ui_material::core::events::Activate;

use super::helpers;
use crate::runtime::SampleContext;

/// Minimum width for the rich tooltip cards, in dp.
///
/// Without a floor the absolute rich card shrink-wraps to the trigger box and
/// squeezes its text multi-line (audit C09-1). 280 dp matches the intrinsic
/// width of the sample copy and still fits a 320 dp viewport with the portal's
/// 10 dp margins.
const RICH_TOOLTIP_MIN_WIDTH_DP: f32 = 280.0;

/// MD3-C09: plain, rich, title-less rich, and action-bearing rich tooltips
/// anchored to real focusable triggers.
pub(super) fn spawn_tooltip(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Tooltip",
        "Plain and rich Material tooltips anchored to hoverable, focusable triggers. Rich tooltips can carry a title, supporting text, and up to two action links.",
    );
    let status = helpers::status(
        cx,
        page,
        "Hover a trigger to show its tooltip; rich tooltip action links are clickable.",
    );

    let section = helpers::section(cx, page, "Tooltip variants");
    let row = helpers::row(cx, section);

    let plain = tooltip_trigger(cx, row, "Plain");
    helpers::observe_activate(cx, plain, status, "Plain trigger");
    let plain_surface = Md3Tooltip::plain("Plain tooltip message")
        .with_hover_delay(0.3)
        .spawn(cx.commands, plain, cx.md3_theme);
    observe_tooltip(cx, plain_surface, status, "Plain tooltip");

    let rich = tooltip_trigger(cx, row, "Rich");
    helpers::observe_activate(cx, rich, status, "Rich trigger");
    let rich_surface = Md3Tooltip::rich("Rich tooltip", "Supporting text with more detail.")
        .min_width_dp(RICH_TOOLTIP_MIN_WIDTH_DP)
        .with_hover_delay(0.3)
        .spawn(cx.commands, rich, cx.md3_theme);
    observe_tooltip(cx, rich_surface, status, "Rich tooltip");

    let untitled = tooltip_trigger(cx, row, "Rich without title");
    helpers::observe_activate(cx, untitled, status, "Untitled trigger");
    let untitled_surface = Md3Tooltip::rich_without_title("Supporting text without a heading.")
        .min_width_dp(RICH_TOOLTIP_MIN_WIDTH_DP)
        .with_hover_delay(0.3)
        .spawn(cx.commands, untitled, cx.md3_theme);
    observe_tooltip(cx, untitled_surface, status, "Untitled rich tooltip");

    let actions = tooltip_trigger(cx, row, "Rich with actions");
    helpers::observe_activate(cx, actions, status, "Action tooltip trigger");
    let actions_surface = Md3Tooltip::rich("With actions", "Both action links are real buttons.")
        .min_width_dp(RICH_TOOLTIP_MIN_WIDTH_DP)
        .with_hover_delay(0.3)
        .add_action("Learn more")
        .add_action("Dismiss")
        .spawn(cx.commands, actions, cx.md3_theme);
    observe_tooltip(cx, actions_surface, status, "Action tooltip");

    let controls = helpers::section(cx, page, "Controls");
    let row = helpers::row(cx, controls);
    let dismiss = helpers::action_button(cx, row, "Dismiss all tooltips");
    cx.commands.entity(dismiss).observe(
        move |_: On<Activate>, mut commands: Commands, mut texts: Query<&mut Text>| {
            dismiss_all_tooltips(&mut commands);
            helpers::update_status(&mut texts, status, "All visible tooltips dismissed");
        },
    );
    helpers::caption(
        cx,
        controls,
        "Try hovering each trigger, then click a rich tooltip action link.",
    );
}

/// Spawns a focusable tooltip trigger button labelled `label` under `parent` and returns it.
fn tooltip_trigger(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, label: &str) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    let trigger = cx
        .commands
        .spawn((
            UiWidgetButton,
            PickingInteraction::default(),
            TabIndex(0),
            Md3FocusRing::new(),
            Md3A11yMeta::new(Md3A11yRole::Button).with_label(label),
            Node {
                padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.secondary_container),
            ChildOf(parent),
        ))
        .id();
    cx.commands.spawn((
        Text::new(label),
        TextFont {
            font_size: FontSize::Px(cx.md3_theme.scaled_sp(14.0)),
            ..default()
        },
        TextColor(scheme.on_secondary_container),
        Pickable::IGNORE,
        ChildOf(trigger),
    ));
    trigger
}

/// Observes `surface` to report tooltip show and dismiss events in `status`, prefixed by `label`.
fn observe_tooltip(
    cx: &mut SampleContext<'_, '_, '_>,
    surface: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(surface).observe(
        move |_: On<Md3TooltipTriggered>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("{label} shown"));
        },
    );
    cx.commands.entity(surface).observe(
        move |dismissed: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("{label} dismissed ({:?})", dismissed.reason),
            );
        },
    );
}
