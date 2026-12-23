//! Input decoration theme sample (MD3-F16).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::ui::UiRect;
use bevy_ui_material::components::text_inputs::Md3TextFieldVariant;
use bevy_ui_material::core::events::{Activate, Md3TextChanged};
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::{
    Md3FloatingLabelBehavior, Md3InputBorder, Md3InputBorderSpec, Md3InputDecorationThemeData,
    Md3TextField, Md3Theme, PartialTypeStyle, SemanticToken, ShapeSpec,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Toggles and host entities for the input decoration theme sample.
#[derive(Component)]
struct InputThemeDemo {
    host: Entity,
    theme_field_on: bool,
    standalone_on: bool,
    error_on: bool,
    dense_on: bool,
    label_behavior_index: usize,
    readout: Entity,
}

/// Cycles `Auto`, `Always`, and `Never` floating-label behavior by index.
fn label_behavior(index: usize) -> Md3FloatingLabelBehavior {
    match index % 3 {
        0 => Md3FloatingLabelBehavior::Auto,
        1 => Md3FloatingLabelBehavior::Always,
        _ => Md3FloatingLabelBehavior::Never,
    }
}

/// Builds the input decoration theme from the demo toggles.
///
/// `standalone` builds the variant used for the standalone resource, with a filled
/// container and tertiary outlines instead of the surface-toned theme field.
fn build_input_theme(demo: &InputThemeDemo, standalone: bool) -> Md3InputDecorationThemeData {
    let mut theme = Md3InputDecorationThemeData::new();
    theme.floating_label_behavior = Some(label_behavior(demo.label_behavior_index));
    theme.is_dense = Some(demo.dense_on);
    theme.label_style = Some(PartialTypeStyle::new().with_weight(600));
    theme.floating_label_style = Some(PartialTypeStyle::new().with_weight(500));
    theme.helper_style = Some(PartialTypeStyle::new().with_size_sp(12.0));
    theme.shape = Some(ShapeSpec::symmetrical(12.0));
    if standalone {
        theme.filled = Some(true);
        theme.fill_color = Some(Md3StateProperty::constant(
            SemanticToken::SecondaryContainer,
        ));
        theme.content_padding = Some(UiRect::axes(Val::Px(24.0), Val::Px(16.0)));
        theme.focused_border = Some(
            Md3InputBorderSpec::new()
                .with_kind(Md3InputBorder::Outline)
                .with_color(SemanticToken::Tertiary)
                .with_width_dp(3.0),
        );
        theme.enabled_border = Some(
            Md3InputBorderSpec::new()
                .with_kind(Md3InputBorder::Outline)
                .with_color(SemanticToken::Tertiary)
                .with_width_dp(1.5),
        );
    } else {
        theme.filled = Some(false);
        theme.content_padding = Some(UiRect::axes(Val::Px(16.0), Val::Px(12.0)));
        theme.fill_color = Some(Md3StateProperty::constant(
            SemanticToken::SurfaceContainerHigh,
        ));
        theme.focused_border = Some(
            Md3InputBorderSpec::new()
                .with_kind(Md3InputBorder::Outline)
                .with_color(SemanticToken::Primary)
                .with_width_dp(2.0),
        );
        theme.enabled_border = Some(
            Md3InputBorderSpec::new()
                .with_kind(Md3InputBorder::Outline)
                .with_color(SemanticToken::Outline)
                .with_width_dp(1.0),
        );
    }
    theme.error_border = Some(
        Md3InputBorderSpec::new()
            .with_kind(Md3InputBorder::Outline)
            .with_color(SemanticToken::Error)
            .with_width_dp(1.5),
    );
    theme.focused_error_border = Some(
        Md3InputBorderSpec::new()
            .with_kind(Md3InputBorder::Outline)
            .with_color(SemanticToken::Error)
            .with_width_dp(2.5),
    );
    theme.disabled_border = Some(
        Md3InputBorderSpec::new()
            .with_kind(Md3InputBorder::Outline)
            .with_color(SemanticToken::OnSurface)
            .with_width_dp(1.0),
    );
    theme.border = Some(
        Md3InputBorderSpec::new()
            .with_kind(Md3InputBorder::Outline)
            .with_color(SemanticToken::Outline)
            .with_width_dp(1.0),
    );
    theme
}

/// Formats the theme/resource toggles, label behavior, dense and error flags.
fn input_theme_summary(demo: &InputThemeDemo) -> String {
    format!(
        "theme field {} · standalone resource {} · label {:?} · dense {} · error {}",
        if demo.theme_field_on { "on" } else { "off" },
        if demo.standalone_on {
            "on (wins per field)"
        } else {
            "off"
        },
        label_behavior(demo.label_behavior_index),
        demo.dense_on,
        demo.error_on,
    )
}

/// Mirrors the demo toggles into the theme field and the standalone resource.
fn sync_theme_resources(commands: &mut Commands, theme: &mut Md3Theme, demo: &InputThemeDemo) {
    theme.input_decoration_theme = if demo.theme_field_on {
        Some(build_input_theme(demo, false))
    } else {
        None
    };
    if demo.standalone_on {
        commands.insert_resource(build_input_theme(demo, true));
    } else {
        commands.remove_resource::<Md3InputDecorationThemeData>();
    }
}

/// Despawns and respawns the demo text fields, observing their text changes.
fn rebuild_fields(
    commands: &mut Commands,
    theme: &Md3Theme,
    children: &Query<&Children>,
    demo: &InputThemeDemo,
    status: Entity,
) {
    if let Ok(kids) = children.get(demo.host) {
        for child in kids {
            commands.entity(*child).despawn();
        }
    }
    let theme = theme.clone();
    let error_on = demo.error_on;
    let dense = demo.dense_on;
    let host = demo.host;
    let mut fields = Vec::new();
    commands.entity(host).with_children(|spawner| {
        let filled = Md3TextField::new("Email")
            .variant(Md3TextFieldVariant::Filled)
            .value("ada@example.com")
            .supporting_text("Filled container with bottom indicator")
            .min_width(240.0)
            .is_dense(dense)
            .spawn(spawner, &theme);
        fields.push(filled);
        let outlined = Md3TextField::new("Full name")
            .variant(Md3TextFieldVariant::Outlined)
            .placeholder("Ada Lovelace")
            .supporting_text("Outlined field")
            .min_width(240.0)
            .is_dense(dense)
            .spawn(spawner, &theme);
        fields.push(outlined);
        let borderless = Md3TextField::new("Borderless")
            .variant(Md3TextFieldVariant::Outlined)
            .border(Md3InputBorder::None)
            .placeholder("No border")
            .value("Borderless value")
            .supporting_text("Md3InputBorder::None")
            .min_width(240.0)
            .is_dense(dense)
            .spawn(spawner, &theme);
        fields.push(borderless);
        let focused = Md3TextField::new("Focused")
            .variant(Md3TextFieldVariant::Outlined)
            .value("Autofocus requests focus")
            .supporting_text("Focused border slot")
            .min_width(240.0)
            .autofocus(true)
            .is_dense(dense)
            .spawn(spawner, &theme);
        fields.push(focused);
        let mut error = Md3TextField::new("Validation")
            .variant(Md3TextFieldVariant::Outlined)
            .value("not-an-email")
            .min_width(240.0)
            .is_dense(dense);
        error = if error_on {
            error.error_text("Enter a valid email address")
        } else {
            error
                .supporting_text("No error decoration")
                .min_width(240.0)
        };
        fields.push(error.spawn(spawner, &theme));
        let disabled = Md3TextField::new("Disabled")
            .variant(Md3TextFieldVariant::Filled)
            .value("Locked value")
            .min_width(240.0)
            .disabled(true)
            .is_dense(dense)
            .spawn(spawner, &theme);
        fields.push(disabled);
    });
    for field in fields {
        commands.entity(field).observe(
            move |event: On<Md3TextChanged>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Field text: \"{}\"", event.value),
                );
            },
        );
    }
}

/// MD3-F16: Input Decoration Theme.
pub(super) fn spawn_input_decoration_theme(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Input Decoration Theme",
        "Compare filled, outlined, borderless, focused, error, and disabled fields while editing Md3InputDecorationThemeData.",
    );
    let status = helpers::status(
        cx,
        page,
        "Focus or type in a field, toggle the theme field or standalone resource, and cycle label behavior and error state.",
    );
    let readout = helpers::spawn_text(
        cx,
        page,
        "theme field off · standalone resource off · label Auto · dense false · error false",
        12.0,
        cx.md3_theme.color_scheme().on_surface_variant,
    );

    let fields_section = helpers::section(cx, page, "Text field variants and states");
    let host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::FlexStart,
                column_gap: Val::Px(14.0),
                row_gap: Val::Px(12.0),
                ..default()
            },
            ChildOf(fields_section),
        ))
        .id();
    let mut demo = InputThemeDemo {
        host,
        theme_field_on: false,
        standalone_on: false,
        error_on: false,
        dense_on: false,
        label_behavior_index: 0,
        readout,
    };
    let theme = cx.md3_theme;
    // Initial fields are spawned directly; later changes rebuild through the
    // observer with the world's Children query.
    cx.commands.entity(host).with_children(|spawner| {
        let _ = Md3TextField::new("Email")
            .variant(Md3TextFieldVariant::Filled)
            .value("ada@example.com")
            .supporting_text("Filled container with bottom indicator")
            .min_width(240.0)
            .spawn(spawner, theme);
        let _ = Md3TextField::new("Full name")
            .variant(Md3TextFieldVariant::Outlined)
            .placeholder("Ada Lovelace")
            .supporting_text("Outlined field")
            .min_width(240.0)
            .spawn(spawner, theme);
        let _ = Md3TextField::new("Borderless")
            .variant(Md3TextFieldVariant::Outlined)
            .border(Md3InputBorder::None)
            .placeholder("No border")
            .value("Borderless value")
            .supporting_text("Md3InputBorder::None")
            .min_width(240.0)
            .spawn(spawner, theme);
        let _ = Md3TextField::new("Focused")
            .variant(Md3TextFieldVariant::Outlined)
            .value("Autofocus requests focus")
            .supporting_text("Focused border slot")
            .min_width(240.0)
            .autofocus(true)
            .spawn(spawner, theme);
        let _ = Md3TextField::new("Validation")
            .variant(Md3TextFieldVariant::Outlined)
            .value("not-an-email")
            .supporting_text("No error decoration")
            .min_width(240.0)
            .spawn(spawner, theme);
        let _ = Md3TextField::new("Disabled")
            .variant(Md3TextFieldVariant::Filled)
            .value("Locked value")
            .min_width(240.0)
            .disabled(true)
            .spawn(spawner, theme);
    });

    let controls = helpers::section(cx, page, "Decoration controls");
    let row = helpers::row(cx, controls);
    let theme_button = helpers::action_button(cx, row, "Toggle theme field");
    cx.commands.entity(theme_button).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut InputThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.theme_field_on = !demo.theme_field_on;
            sync_theme_resources(&mut commands, &mut theme, &demo);
            rebuild_fields(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(&mut texts, demo.readout, input_theme_summary(&demo));
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Md3Theme.input_decoration_theme: {}",
                    if demo.theme_field_on { "on" } else { "off" }
                ),
            );
        },
    );
    let standalone_button = helpers::action_button(cx, row, "Toggle standalone resource");
    cx.commands.entity(standalone_button).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut InputThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.standalone_on = !demo.standalone_on;
            sync_theme_resources(&mut commands, &mut theme, &demo);
            rebuild_fields(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(&mut texts, demo.readout, input_theme_summary(&demo));
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Standalone Md3InputDecorationThemeData resource: {}",
                    if demo.standalone_on { "on" } else { "off" }
                ),
            );
        },
    );
    let label_button = helpers::action_button(cx, row, "Cycle floating label behavior");
    cx.commands.entity(label_button).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut InputThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.label_behavior_index = (demo.label_behavior_index + 1) % 3;
            sync_theme_resources(&mut commands, &mut theme, &demo);
            rebuild_fields(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(&mut texts, demo.readout, input_theme_summary(&demo));
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Floating label behavior: {:?}",
                    label_behavior(demo.label_behavior_index)
                ),
            );
        },
    );
    let error_button = helpers::action_button(cx, row, "Toggle error decoration");
    cx.commands.entity(error_button).observe(
        move |_: On<Activate>,
              theme: Res<Md3Theme>,
              mut demos: Query<&mut InputThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.error_on = !demo.error_on;
            rebuild_fields(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(&mut texts, demo.readout, input_theme_summary(&demo));
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Validation error decoration: {}",
                    if demo.error_on { "shown" } else { "hidden" }
                ),
            );
        },
    );
    let dense_button = helpers::action_button(cx, row, "Toggle dense metrics");
    cx.commands.entity(dense_button).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut InputThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.dense_on = !demo.dense_on;
            sync_theme_resources(&mut commands, &mut theme, &demo);
            rebuild_fields(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(&mut texts, demo.readout, input_theme_summary(&demo));
            helpers::update_status(
                &mut texts,
                status,
                format!("Dense metrics: {}", demo.dense_on),
            );
        },
    );
    helpers::caption(
        cx,
        controls,
        "border_for(disabled, focused, error) selects per-state borders; a standalone resource wins per field over the theme field.",
    );
    demo.readout = readout;
    cx.commands.entity(page).insert(demo);
}
