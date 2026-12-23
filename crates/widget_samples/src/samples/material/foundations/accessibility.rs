//! Material accessibility sample (MD3-F22).

use bevy::ecs::observer::On;
use bevy::ecs::schedule::Schedules;
use bevy::ecs::system::Query;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_material::core::a11y::{
    Md3A11yMeta, Md3A11yRole, Md3A11yToggled, Md3FocusRing, Md3FocusTraversal,
    Md3KeyboardDismissed, Md3LiveRegion, min_touch_target_deficit,
};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::{Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeTextColor};

use super::helpers;
use crate::runtime::SampleContext;

/// Shared state for the accessibility sample: a counter and the entities it updates.
#[derive(Component)]
struct A11yDemo {
    counter: u32,
    live_entity: Entity,
    overlay: Entity,
    status: Entity,
}

/// Links a metadata readout text entity to the control it describes and that control's size.
#[derive(Component)]
struct A11yInfoText {
    control: Entity,
    size: Vec2,
}

/// Builds a one-line summary of a control's accessibility metadata and interaction state.
fn a11y_summary(
    meta: &Md3A11yMeta,
    interaction: &Md3InteractionState,
    ring: &Md3FocusRing,
    size: Vec2,
) -> String {
    let deficit = min_touch_target_deficit(size);
    format!(
        "{:?} · label \"{}\" · desc \"{}\" · toggled {:?} · live {:?} · disabled {} · selected {} · focused {} · ring {} · size {:.0}×{:.0} · deficit {}",
        meta.role,
        meta.label.as_deref().unwrap_or(""),
        meta.description.as_deref().unwrap_or(""),
        meta.toggled,
        meta.live,
        meta.disabled,
        interaction.selected,
        interaction.focused,
        ring.visible,
        size.x,
        size.y,
        deficit.map_or_else(
            || "none".to_owned(),
            |d| format!("{:.0}×{:.0} dp", d.x, d.y)
        ),
    )
}

/// Rewrites each info text from the current metadata, interaction, and focus ring of its control.
fn refresh_a11y_info(
    infos: &mut Query<(&A11yInfoText, &mut Text)>,
    metas: &Query<&Md3A11yMeta>,
    interactions: &Query<&Md3InteractionState>,
    rings: &Query<&Md3FocusRing>,
) {
    for (info, mut text) in infos.iter_mut() {
        let Ok(meta) = metas.get(info.control) else {
            continue;
        };
        let interaction = interactions.get(info.control).copied().unwrap_or_default();
        let ring = rings
            .get(info.control)
            .copied()
            .unwrap_or_else(|_| Md3FocusRing::new());
        text.0 = a11y_summary(meta, &interaction, &ring, info.size);
    }
}

/// Updates the live region and status text with `message`, and stores it as the live label.
fn announce(
    demo: &mut A11yDemo,
    texts: &mut Query<&mut Text, Without<A11yInfoText>>,
    metas: &mut Query<&mut Md3A11yMeta>,
    message: impl Into<String>,
) {
    let message = message.into();
    helpers::update_status(texts, demo.live_entity, message.clone());
    if let Ok(mut meta) = metas.get_mut(demo.live_entity) {
        meta.label = Some(message.clone());
    }
    helpers::update_status(
        texts,
        demo.status,
        format!("Live region updated: {message}"),
    );
}

/// Spawns a focusable demo control with `label`, size, accessibility `meta`, and a colour token.
fn spawn_control(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &str,
    width: f32,
    height: f32,
    meta: Md3A11yMeta,
    color: SemanticToken,
) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    let control = cx
        .commands
        .spawn((
            UiWidgetButton,
            PickingInteraction::default(),
            TabIndex(0),
            Md3FocusRing::new(),
            Md3InteractionState::new(),
            meta,
            Node {
                width: Val::Px(width),
                max_width: Val::Percent(100.0),
                height: Val::Px(height),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(scheme.color(color)),
            ThemeBackgroundColor::new(color),
            ChildOf(parent),
        ))
        .id();
    let text_token = match color {
        SemanticToken::Primary => SemanticToken::OnPrimary,
        SemanticToken::SecondaryContainer => SemanticToken::OnSecondaryContainer,
        SemanticToken::TertiaryContainer => SemanticToken::OnTertiaryContainer,
        _ => SemanticToken::OnSurface,
    };
    cx.commands.spawn((
        Text::new(label),
        TextFont {
            font_size: FontSize::Px(cx.md3_theme.scaled_sp(13.0)),
            ..default()
        },
        TextColor(scheme.color(text_token)),
        ThemeTextColor::new(text_token),
        ChildOf(control),
    ));
    control
}

/// System that refreshes the accessibility info readouts each frame.
fn sync_a11y_info_system(
    mut infos: Query<(&A11yInfoText, &mut Text)>,
    metas: Query<&Md3A11yMeta>,
    interactions: Query<&Md3InteractionState>,
    rings: Query<&Md3FocusRing>,
) {
    refresh_a11y_info(&mut infos, &metas, &interactions, &rings);
}

/// MD3-F22: Material Accessibility.
pub(super) fn spawn_material_accessibility(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Material Accessibility",
        "Tab through focusable controls, activate with Enter or Space, dismiss with Escape, trigger a live region, and inspect projected metadata and touch-target deficits.",
    );
    let status = helpers::status(
        cx,
        page,
        "Tab into controls and use Enter/Space to activate; Escape dismisses the overlay. Click hides the focus ring until Tab resumes it.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();

    let controls_section = helpers::section(cx, page, "Focusable controls and metadata");
    let row = helpers::row(cx, controls_section);
    let save = spawn_control(
        cx,
        row,
        "Save",
        120.0,
        48.0,
        Md3A11yMeta::new(Md3A11yRole::Button)
            .with_label("Save changes")
            .with_description("Writes the draft to local storage"),
        SemanticToken::Primary,
    );
    let wifi = spawn_control(
        cx,
        row,
        "Wi-Fi",
        140.0,
        40.0,
        Md3A11yMeta::new(Md3A11yRole::Switch)
            .with_label("Wi-Fi")
            .with_description("Toggle wireless networking")
            .with_toggled(Md3A11yToggled::False),
        SemanticToken::SecondaryContainer,
    );
    let link = spawn_control(
        cx,
        row,
        "Privacy",
        84.0,
        24.0,
        Md3A11yMeta::new(Md3A11yRole::Link)
            .with_label("Privacy policy")
            .with_description("Opens the privacy policy"),
        SemanticToken::TertiaryContainer,
    );
    let disabled = spawn_control(
        cx,
        row,
        "Disabled",
        110.0,
        48.0,
        Md3A11yMeta::new(Md3A11yRole::Button)
            .with_label("Unavailable action")
            .with_disabled(),
        SemanticToken::SurfaceContainerHighest,
    );
    cx.commands.entity(disabled).insert(Md3InteractionState {
        disabled: true,
        ..Md3InteractionState::new()
    });
    // Disabled controls are not tab stops.
    cx.commands.entity(disabled).remove::<TabIndex>();

    let info_list = helpers::column(cx, controls_section);
    let mut infos = Vec::new();
    for (control, size) in [
        (save, Vec2::new(120.0, 48.0)),
        (wifi, Vec2::new(140.0, 40.0)),
        (link, Vec2::new(84.0, 24.0)),
        (disabled, Vec2::new(110.0, 48.0)),
    ] {
        let info = helpers::spawn_text(
            cx,
            info_list,
            "Metadata pending…",
            10.0,
            scheme.on_surface_variant,
        );
        cx.commands
            .entity(info)
            .insert(A11yInfoText { control, size });
        infos.push(info);
    }

    let live_section = helpers::section(cx, page, "Live region and overlay");
    let live_box = helpers::bound_panel(cx, live_section, SemanticToken::InverseSurface, 10.0);
    let live_entity = cx
        .commands
        .spawn((
            Text::new("No announcement yet."),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(13.0)),
                ..default()
            },
            TextColor(scheme.inverse_on_surface),
            ThemeTextColor::new(SemanticToken::InverseOnSurface),
            Md3A11yMeta::new(Md3A11yRole::Status)
                .with_label("No announcement yet.")
                .with_live(Md3LiveRegion::Polite),
            ChildOf(live_box),
        ))
        .id();
    helpers::bound_text(
        cx,
        live_box,
        "Status role + live region (Polite by default); Md3A11yPlugin projects Md3A11yMeta onto foundation SemanticsProperties.",
        12.0,
        SemanticToken::InverseOnSurface,
    );

    let overlay = cx
        .commands
        .spawn((
            Node {
                display: Display::None,
                width: Val::Px(260.0),
                max_width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(scheme.tertiary_container),
            ThemeBackgroundColor::new(SemanticToken::TertiaryContainer),
            Md3A11yMeta::new(Md3A11yRole::Dialog).with_label("Quick settings overlay"),
            ChildOf(live_section),
        ))
        .id();
    helpers::bound_text(
        cx,
        overlay,
        "Overlay open · press Escape while a control is focused to dismiss",
        12.0,
        SemanticToken::OnTertiaryContainer,
    );

    let actions = helpers::row(cx, live_section);
    let trigger = helpers::action_button(cx, actions, "Trigger live region");
    cx.commands.entity(trigger).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut A11yDemo>,
              mut texts: Query<&mut Text, Without<A11yInfoText>>,
              mut metas: Query<&mut Md3A11yMeta>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.counter = demo.counter.saturating_add(1);
            let message = format!("Draft saved (#{})", demo.counter);
            announce(&mut demo, &mut texts, &mut metas, message);
        },
    );
    let urgency = helpers::action_button(cx, actions, "Toggle live urgency");
    cx.commands.entity(urgency).observe(
        move |_: On<Activate>,
              demos: Query<&A11yDemo>,
              mut texts: Query<&mut Text, Without<A11yInfoText>>,
              mut metas: Query<&mut Md3A11yMeta>| {
            let Ok(demo) = demos.single() else {
                return;
            };
            if let Ok(mut meta) = metas.get_mut(demo.live_entity) {
                let next = match meta.live {
                    Some(Md3LiveRegion::Assertive) => Md3LiveRegion::Polite,
                    _ => Md3LiveRegion::Assertive,
                };
                meta.live = Some(next);
                helpers::update_status(
                    &mut texts,
                    demo.status,
                    format!("Live region urgency: {next:?}"),
                );
            }
        },
    );
    let open_overlay = helpers::action_button(cx, actions, "Open overlay");
    cx.commands.entity(open_overlay).observe(
        move |_: On<Activate>,
              demos: Query<&A11yDemo>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text, Without<A11yInfoText>>| {
            let Ok(demo) = demos.single() else {
                return;
            };
            if let Ok(mut node) = nodes.get_mut(demo.overlay) {
                node.display = Display::Flex;
            }
            helpers::update_status(
                &mut texts,
                demo.status,
                "Overlay open · focus a control and press Escape to dismiss",
            );
        },
    );
    let close_overlay = helpers::action_button(cx, actions, "Close overlay");
    cx.commands.entity(close_overlay).observe(
        move |_: On<Activate>,
              demos: Query<&A11yDemo>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text, Without<A11yInfoText>>| {
            let Ok(demo) = demos.single() else {
                return;
            };
            if let Ok(mut node) = nodes.get_mut(demo.overlay) {
                node.display = Display::None;
            }
            helpers::update_status(&mut texts, demo.status, "Overlay closed");
        },
    );

    // Activation observers on each interactive control.
    cx.commands.entity(save).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut A11yDemo>,
              mut texts: Query<&mut Text, Without<A11yInfoText>>,
              mut metas: Query<&mut Md3A11yMeta>| {
            if let Ok(mut demo) = demos.single_mut() {
                announce(&mut demo, &mut texts, &mut metas, "Save changes activated");
            }
        },
    );
    cx.commands.entity(wifi).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut A11yDemo>,
              mut metas: Query<&mut Md3A11yMeta>,
              mut interactions: Query<&mut Md3InteractionState>,
              mut texts: Query<&mut Text, Without<A11yInfoText>>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            let now = match metas.get(wifi).ok().and_then(|meta| meta.toggled) {
                Some(Md3A11yToggled::True) => Md3A11yToggled::False,
                _ => Md3A11yToggled::True,
            };
            if let Ok(mut meta) = metas.get_mut(wifi) {
                meta.toggled = Some(now);
                meta.selected = matches!(now, Md3A11yToggled::True);
            }
            if let Ok(mut interaction) = interactions.get_mut(wifi) {
                interaction.selected = matches!(now, Md3A11yToggled::True);
            }
            announce(
                &mut demo,
                &mut texts,
                &mut metas,
                format!("Wi-Fi {:?}", now),
            );
        },
    );
    cx.commands.entity(link).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut A11yDemo>,
              mut texts: Query<&mut Text, Without<A11yInfoText>>,
              mut metas: Query<&mut Md3A11yMeta>| {
            if let Ok(mut demo) = demos.single_mut() {
                announce(&mut demo, &mut texts, &mut metas, "Privacy policy opened");
            }
        },
    );
    for control in [save, wifi, link] {
        cx.commands.entity(control).observe(
            move |_: On<Md3KeyboardDismissed>,
                  demos: Query<&A11yDemo>,
                  mut nodes: Query<&mut Node>,
                  mut texts: Query<&mut Text, Without<A11yInfoText>>| {
                let Ok(demo) = demos.single() else {
                    return;
                };
                if let Ok(mut node) = nodes.get_mut(demo.overlay) {
                    node.display = Display::None;
                }
                helpers::update_status(
                    &mut texts,
                    demo.status,
                    "Escape dismissed the overlay (Md3KeyboardDismissed)",
                );
            },
        );
    }

    cx.commands.queue(move |world: &mut World| {
        if let Some(mut traversal) = world.get_resource_mut::<Md3FocusTraversal>() {
            traversal.order = vec![save, wifi, link];
        }
        world
            .resource_mut::<Schedules>()
            .add_systems(Update, sync_a11y_info_system);
    });

    cx.commands.entity(page).insert(A11yDemo {
        counter: 0,
        live_entity,
        overlay,
        status,
    });
}
