//! `CUP-N04`: CupertinoPageTransition (`cupertino-cupertinopagetransition`).

use bevy::ecs::schedule::Schedules;
use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy::ui::PositionType;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBackRequested, CupertinoBackSwipe, CupertinoBgColor,
    CupertinoButton, CupertinoButtonSize, CupertinoColors, CupertinoNavBarLeadingKind,
    CupertinoNavigationBar, CupertinoPageScaffold, CupertinoPageTransition, CupertinoSwitchChanged,
    CupertinoThemeData, observe_cupertino_page_transition, spawn_cupertino_page_edge_shadow,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, ensure_icon_font, spawn_caption, spawn_caption_raw, spawn_card, spawn_row,
    spawn_stage, spawn_status_panel, spawn_text, spawn_text_raw, spawn_text_weighted, spawn_toggle,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TransitionMode {
    Slide,
    Dialog,
}

impl TransitionMode {
    const fn label(self) -> &'static str {
        match self {
            Self::Slide => "slide",
            Self::Dialog => "fullscreen dialog",
        }
    }
}

#[derive(Component)]
struct TransitionStage {
    base: Entity,
    incoming: Option<Entity>,
    mode: TransitionMode,
    closing: bool,
}

#[derive(Component)]
struct TransitionIncomingPage {
    stage: Entity,
}

#[derive(Component)]
struct TransitionClosing;

#[derive(Component)]
struct TransitionDialogSwitch;

#[derive(Component)]
struct TransitionProgressText;

#[derive(Resource, Default)]
struct TransitionSampleSystems;

pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoPageTransition",
        "Push or pop a page, or drag right from the preview's left edge (gesture zone widened to 80 dp) to scrub the back-swipe. CupertinoBackSwipe reports a committing pop.",
    );
    ensure_icon_font(cx);
    ensure_systems(cx);
    let _ = cx.commands.add_observer(on_transition_back_requested);

    let stage = spawn_stage(cx, page, 290.0);
    let base = spawn_base_page(cx, stage);
    cx.commands.entity(stage).insert(TransitionStage {
        base,
        incoming: None,
        mode: TransitionMode::Slide,
        closing: false,
    });

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Transition controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let progress = spawn_text(
        cx,
        controls,
        "No page presented — push a page to start",
        12.0,
        CupertinoColors::LABEL,
    );
    cx.commands.entity(progress).insert(TransitionProgressText);

    let row = spawn_row(cx, controls, 12.0);
    let dialog_switch = spawn_toggle(cx, row, "Fullscreen dialog mode", false);
    cx.commands
        .entity(dialog_switch)
        .insert(TransitionDialogSwitch)
        .observe(on_mode_switch);
    let push = CupertinoButton::filled("Push page")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, row, cx.cupertino_theme);
    cx.commands.entity(push).observe(on_push_page);
    let pop = CupertinoButton::tinted("Pop page")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, row, cx.cupertino_theme);
    cx.commands.entity(pop).observe(on_pop_page);

    spawn_status_panel(
        cx,
        controls,
        SampleStatus::new("Idle · 500 ms slide or bottom-up dialog"),
    );
}

fn ensure_systems(cx: &mut SampleContext<'_, '_, '_>) {
    cx.commands.queue(|world: &mut World| {
        if world.get_resource::<TransitionSampleSystems>().is_some() {
            return;
        }
        if let Some(mut schedules) = world.get_resource_mut::<Schedules>() {
            schedules.add_systems(Update, finish_transition_pop_system);
            schedules.add_systems(Update, update_transition_progress_system);
        }
        world.insert_resource(TransitionSampleSystems);
    });
}

fn spawn_base_page(cx: &mut SampleContext<'_, '_, '_>, stage: Entity) -> Entity {
    let theme = cx.cupertino_theme;
    let bg = CupertinoColors::SYSTEM_BACKGROUND;
    let base = cx
        .commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(16.0)),
                ..default()
            },
            CupertinoBgColor(bg),
            BackgroundColor(theme.resolved_color(&bg)),
            UiTransform::default(),
            ChildOf(stage),
        ))
        .id();
    spawn_text_weighted(cx, base, "Root page", 20.0, 600, CupertinoColors::LABEL);
    spawn_caption(
        cx,
        base,
        "Outgoing page · parallaxes to -1/3 in slide mode and stays still for fullscreen dialogs.",
    );
    base
}

fn spawn_incoming_page(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    stage_entity: Entity,
    base: Entity,
    mode: TransitionMode,
) -> Entity {
    let transition = match mode {
        TransitionMode::Slide => CupertinoPageTransition::with_outgoing(base),
        TransitionMode::Dialog => CupertinoPageTransition::fullscreen_dialog(Some(base)),
    }
    .with_direction(theme.direction)
    .edge_inset_dp(80.0)
    .pop_gesture_enabled(mode == TransitionMode::Slide);
    let page = commands
        .spawn((
            TransitionIncomingPage {
                stage: stage_entity,
            },
            transition,
            UiTransform::default(),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(stage_entity),
        ))
        .id();
    observe_cupertino_page_transition(commands, page);
    commands.entity(page).observe(on_transition_back_swipe);
    if mode == TransitionMode::Slide {
        let _ = spawn_cupertino_page_edge_shadow(commands, page, theme.direction);
    }

    let content = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(16.0)),
                ..default()
            },
            ChildOf(page),
        ))
        .id();
    let title = match mode {
        TransitionMode::Slide => "Detail page",
        TransitionMode::Dialog => "Compose",
    };
    let _ = spawn_text_raw(
        commands,
        content,
        theme,
        title,
        20.0,
        600,
        CupertinoColors::LABEL,
    );
    let _ = spawn_caption_raw(
        commands,
        content,
        theme,
        "Incoming page · drag right from the preview's left edge to scrub the back-swipe, or use the navigation bar Back/Cancel button.",
    );
    let bar = if mode == TransitionMode::Dialog {
        CupertinoNavigationBar::new(title).leading_kind(CupertinoNavBarLeadingKind::Cancel)
    } else {
        CupertinoNavigationBar::new(title).previous_page_title("Root")
    };
    let _ = CupertinoPageScaffold::new()
        .navigation_bar(bar)
        .child(content)
        .spawn(commands, page, theme);
    page
}

fn pop_presented(
    commands: &mut Commands,
    stages: &mut Query<&mut TransitionStage>,
    transitions: &mut Query<&mut CupertinoPageTransition>,
) -> bool {
    let mut popped = false;
    for mut stage in stages.iter_mut() {
        if let Some(page) = stage.incoming
            && !stage.closing
        {
            stage.closing = true;
            commands.entity(page).insert(TransitionClosing);
            if let Ok(mut transition) = transitions.get_mut(page) {
                transition.dismiss();
            }
            popped = true;
        }
    }
    popped
}

fn on_push_page(
    _activated: On<CupertinoActivated>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
    mut stages: Query<(Entity, &mut TransitionStage)>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let Some((stage_entity, mut stage)) = stages.iter_mut().next() else {
        return;
    };
    if stage.incoming.is_some() {
        for (mut status, mut text) in &mut statuses {
            status.record("A page is already presented — pop it first");
            text.0 = status.render();
        }
        return;
    }
    let page = spawn_incoming_page(&mut commands, &theme, stage_entity, stage.base, stage.mode);
    stage.incoming = Some(page);
    stage.closing = false;
    let mode = stage.mode.label();
    for (mut status, mut text) in &mut statuses {
        status.record(format!("Pushed {mode} page route"));
        text.0 = status.render();
    }
}

fn on_pop_page(
    _activated: On<CupertinoActivated>,
    mut commands: Commands,
    mut stages: Query<&mut TransitionStage>,
    mut transitions: Query<&mut CupertinoPageTransition>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let popped = pop_presented(&mut commands, &mut stages, &mut transitions);
    for (mut status, mut text) in &mut statuses {
        if popped {
            status.record("Popping presented page · transition.dismiss()");
        } else {
            status.record("No presented page to pop");
        }
        text.0 = status.render();
    }
}

fn on_transition_back_requested(
    event: On<CupertinoBackRequested>,
    mut commands: Commands,
    mut stages: Query<&mut TransitionStage>,
    mut transitions: Query<&mut CupertinoPageTransition>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let popped = pop_presented(&mut commands, &mut stages, &mut transitions);
    let kind = match event.kind {
        CupertinoNavBarLeadingKind::Back => "Back",
        CupertinoNavBarLeadingKind::Cancel => "Cancel",
        CupertinoNavBarLeadingKind::None => "None",
        _ => "Other",
    };
    for (mut status, mut text) in &mut statuses {
        if popped {
            status.record(format!("Navigation bar requested pop ({kind})"));
        } else {
            status.record(format!("Back request ({kind}) ignored — nothing to pop"));
        }
        text.0 = status.render();
    }
}

fn on_transition_back_swipe(
    swipe: On<CupertinoBackSwipe>,
    pages: Query<&TransitionIncomingPage>,
    mut stages: Query<&mut TransitionStage>,
    mut commands: Commands,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let Ok(link) = pages.get(swipe.entity) else {
        return;
    };
    let mut marked = false;
    if let Ok(mut stage) = stages.get_mut(link.stage)
        && !stage.closing
        && stage.incoming == Some(swipe.entity)
    {
        stage.closing = true;
        commands.entity(swipe.entity).insert(TransitionClosing);
        marked = true;
    }
    if marked {
        for (mut status, mut text) in &mut statuses {
            status.record("CupertinoBackSwipe committed · settling to pop");
            text.0 = status.render();
        }
    }
}

fn on_mode_switch(
    changed: On<CupertinoSwitchChanged>,
    switches: Query<&TransitionDialogSwitch>,
    mut stages: Query<&mut TransitionStage>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    if switches.get(changed.entity).is_err() {
        return;
    }
    let mode = if changed.value {
        TransitionMode::Dialog
    } else {
        TransitionMode::Slide
    };
    for mut stage in &mut stages {
        stage.mode = mode;
    }
    for (mut status, mut text) in &mut statuses {
        status.record(format!("Mode set to {}", mode.label()));
        text.0 = status.render();
    }
}

fn finish_transition_pop_system(
    mut commands: Commands,
    closing: Query<
        (Entity, &CupertinoPageTransition, &TransitionIncomingPage),
        With<TransitionClosing>,
    >,
    mut stages: Query<&mut TransitionStage>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
) {
    let mut finished = Vec::new();
    for (page, transition, link) in &closing {
        if transition.progress() <= f32::EPSILON
            && !transition.is_transitioning()
            && !transition.is_dragging()
        {
            finished.push((page, link.stage));
        }
    }
    for (page, stage_entity) in finished {
        commands.entity(page).despawn();
        if let Ok(mut stage) = stages.get_mut(stage_entity) {
            if stage.incoming == Some(page) {
                stage.incoming = None;
                stage.closing = false;
            }
        }
        for (mut status, mut text) in &mut statuses {
            status.record("Page popped and despawned after transition settled");
            text.0 = status.render();
        }
    }
}

fn update_transition_progress_system(
    transitions: Query<&CupertinoPageTransition, With<TransitionIncomingPage>>,
    mut labels: Query<&mut Text, With<TransitionProgressText>>,
) {
    let rendered = if let Some(transition) = transitions.iter().next() {
        let percent = (transition.progress() * 100.0).round();
        format!(
            "Transition progress: {percent:.0}% · mode: {}",
            if transition.mode.is_fullscreen_dialog() {
                "fullscreen dialog"
            } else {
                "slide"
            }
        )
    } else {
        "No page presented — push a page to start".to_owned()
    };
    for mut text in &mut labels {
        if text.0 != rendered {
            text.0 = rendered.clone();
        }
    }
}
