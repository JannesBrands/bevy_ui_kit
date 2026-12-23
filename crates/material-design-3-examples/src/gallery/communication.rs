//! Gallery section: communication. Owned by one worker; add variants freely.

use bevy_ui_material::components::communication::indicators::spawn_linear_wave_dots;

use bevy_ui_material::components::communication::Md3CircleAvatar;
use bevy_ui_material::material_symbol_glyph;

use super::communication_extra::{
    spawn_loading_section, spawn_snackbar_section, spawn_tooltip_section,
};
use super::shared::{spawn_caption, spawn_heading};
use super::*;

/// Spawns every communication demo section (badges, progress, loading, snackbar, tooltip).
pub(super) fn spawn_communication_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    spawn_badges_section(commands, grid, theme);
    spawn_progress_section(commands, grid, theme);
    spawn_loading_section(commands, grid, theme);
    spawn_snackbar_section(commands, grid, theme);
    spawn_tooltip_section(commands, grid, theme);
}

// ---------------------------------------------------------------------------
// Badges
// ---------------------------------------------------------------------------

/// Spawns the badge and circle-avatar section.
fn spawn_badges_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Badges", theme);
    let body = spawn_column(commands, section);
    let row = spawn_row(commands, body);

    let dot = spawn_badge_anchor(commands, row, theme, "Small dot", Md3IconId::Favorite);
    let _ = Md3Badge::small().spawn(commands, dot, theme);

    let count_3 = spawn_badge_anchor(commands, row, theme, "Count 3", Md3IconId::Home);
    let _ = Md3Badge::count(3).spawn(commands, count_3, theme);

    let count_12 = spawn_badge_anchor(commands, row, theme, "Count 12", Md3IconId::Person);
    let _ = Md3Badge::count(12).spawn(commands, count_12, theme);

    let overflow = spawn_badge_anchor(commands, row, theme, "Overflow 999+", Md3IconId::Star);
    let _ = Md3Badge::count(1000).spawn(commands, overflow, theme);

    let label = spawn_badge_anchor(commands, row, theme, "Label", Md3IconId::Settings);
    let _ = Md3Badge::large("New").spawn(commands, label, theme);

    let circle_avatars = spawn_heading(
        commands,
        body,
        theme,
        "Circle Avatars",
        14.0,
        Some(500),
        SemanticToken::OnSurfaceVariant,
        16.0,
    );
    // Flutter lifts this subheading by 5 dp (`Transform.translate`) on top of
    // the column gap; against the standard 16 dp subheading margin that is a
    // ~10 dp reduction, which closes the Bevy badges block's +10 dp at the
    // avatar row.
    commands
        .entity(circle_avatars)
        .entry::<Node>()
        .and_modify(|mut node| node.margin.top = Val::Px(6.0));
    let avatars = spawn_row(commands, body);
    spawn_avatar_item(
        commands,
        avatars,
        theme,
        "Initials",
        40.0,
        AvatarContent::Initials("AB"),
    );
    spawn_avatar_item(
        commands,
        avatars,
        theme,
        "Icon",
        40.0,
        AvatarContent::Icon(Md3IconId::Person),
    );
    spawn_avatar_item(
        commands,
        avatars,
        theme,
        "Small 32",
        32.0,
        AvatarContent::Initials("AB"),
    );
    spawn_avatar_item(
        commands,
        avatars,
        theme,
        "Medium 40",
        40.0,
        AvatarContent::Initials("AB"),
    );
    spawn_avatar_item(
        commands,
        avatars,
        theme,
        "Large 56",
        56.0,
        AvatarContent::Initials("AB"),
    );
    spawn_avatar_item(
        commands,
        avatars,
        theme,
        "Custom colors",
        40.0,
        AvatarContent::Custom("AB"),
    );
}

/// Content of a gallery circle-avatar preview.
enum AvatarContent {
    /// Default `primaryContainer` avatar with initials.
    Initials(&'static str),
    /// `primaryContainer` avatar with a centred icon glyph.
    Icon(Md3IconId),
    /// `tertiaryContainer` avatar with initials and custom colours.
    Custom(&'static str),
}

/// One 64 dp avatar cell: a 56 dp slot aligns small/large circles on a common
/// baseline, then the caption.
fn spawn_avatar_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    diameter: f32,
    content: AvatarContent,
) {
    let item = commands
        .spawn((
            Node {
                width: Val::Px(64.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();

    let holder = commands
        .spawn((
            Node {
                width: Val::Px(56.0),
                height: Val::Px(56.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(item),
        ))
        .id();

    match content {
        AvatarContent::Initials(initials) => {
            let _ = Md3CircleAvatar::new()
                .with_radius(diameter * 0.5)
                .with_initials(initials)
                .spawn(commands, holder, theme);
        }
        AvatarContent::Icon(icon) => {
            spawn_manual_avatar(
                commands,
                holder,
                theme,
                diameter,
                AvatarGlyph::Icon(icon),
                SemanticToken::PrimaryContainer,
                SemanticToken::OnPrimaryContainer,
            );
        }
        AvatarContent::Custom(initials) => {
            spawn_manual_avatar(
                commands,
                holder,
                theme,
                diameter,
                AvatarGlyph::Initials(initials),
                SemanticToken::TertiaryContainer,
                SemanticToken::OnTertiaryContainer,
            );
        }
    }

    spawn_caption(commands, item, theme, caption, 11.0);
}

/// Glyph or initials painted inside a manually coloured avatar circle.
enum AvatarGlyph {
    Icon(Md3IconId),
    Initials(&'static str),
}

/// Paints an icon/custom-colour avatar with the same geometry as
/// [`Md3CircleAvatar`]; the crate builder only models initials and the default
/// container role.
fn spawn_manual_avatar(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    diameter: f32,
    glyph: AvatarGlyph,
    background: SemanticToken,
    foreground: SemanticToken,
) -> Entity {
    let scheme = theme.color_scheme();
    let circle = commands
        .spawn((
            Node {
                width: Val::Px(diameter),
                height: Val::Px(diameter),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(diameter * 0.5)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(scheme.color(background)),
            ThemeBackgroundColor::new(background),
            ChildOf(parent),
        ))
        .id();

    match glyph {
        AvatarGlyph::Icon(icon) => {
            commands.spawn((
                Md3ButtonIcon { icon: icon.clone() },
                Text::new(material_symbol_glyph(&icon)),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(24.0)),
                    ..default()
                },
                TextColor(scheme.color(foreground)),
                ThemeTextColor::new(foreground),
                // Explicit 24 dp box so flex cannot squeeze the glyph.
                Node {
                    width: Val::Px(24.0),
                    height: Val::Px(24.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(circle),
            ));
        }
        AvatarGlyph::Initials(initials) => {
            let style = TypeScaleToken::TitleMedium.style();
            commands.spawn((
                Text::new(initials),
                TextFont {
                    font_size: FontSize::Px(style.size_sp),
                    ..default()
                },
                TextColor(scheme.color(foreground)),
                ThemeTextColor::new(foreground),
                ThemeTypography::new(TypeScaleToken::TitleMedium),
                ChildOf(circle),
            ));
        }
    }

    circle
}

/// A miniature icon surface whose top-end corner hosts a badge overlay.
fn spawn_badge_anchor(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    icon: Md3IconId,
) -> Entity {
    let scheme = theme.color_scheme();
    let item = commands
        .spawn((
            Node {
                width: Val::Px(72.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();

    let holder = commands
        .spawn((
            Node {
                width: Val::Px(48.0),
                height: Val::Px(48.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(item),
        ))
        .id();

    let anchor = commands
        .spawn((
            Node {
                width: Val::Px(40.0),
                height: Val::Px(40.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(20.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_high),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerHigh),
            ChildOf(holder),
        ))
        .id();

    commands.spawn((
        Md3ButtonIcon { icon: icon.clone() },
        Text::new(material_symbol_glyph(&icon)),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(20.0)),
            ..default()
        },
        TextColor(scheme.on_surface_variant),
        ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
        ChildOf(anchor),
    ));

    spawn_caption(commands, item, theme, caption, 11.0);
    anchor
}

// ---------------------------------------------------------------------------
// Progress indicators
// ---------------------------------------------------------------------------

/// Spawns the progress-indicator section with linear, circular and wavy variants.
fn spawn_progress_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Progress Indicators", theme);
    let body = spawn_column(commands, section);
    let row = spawn_row(commands, body);

    let builder = |value: Option<f32>| match value {
        Some(value) => Md3ProgressIndicator::linear()
            .determinate(value)
            .with_track_height(6.0),
        None => Md3ProgressIndicator::linear()
            .indeterminate()
            .with_track_height(6.0),
    };

    spawn_linear_item(
        commands,
        row,
        theme,
        "Linear determinate",
        builder(Some(0.72)).with_end_stop(),
    );
    spawn_linear_item(
        commands,
        row,
        theme,
        "Linear determinate · no stop",
        builder(Some(0.72)).without_end_stop(),
    );
    spawn_linear_item(
        commands,
        row,
        theme,
        "Linear indeterminate",
        builder(None).without_end_stop(),
    );
    spawn_linear_wavy_item(
        commands,
        row,
        theme,
        "Linear wavy determinate",
        builder(Some(0.65)).wavy().with_end_stop().build(),
    );
    spawn_linear_wavy_item(
        commands,
        row,
        theme,
        "Linear wavy indeterminate",
        builder(None).wavy().without_end_stop().build(),
    );

    spawn_circular_flat_item(
        commands,
        row,
        theme,
        "Circular determinate",
        Some(0.64),
        true,
    );
    spawn_circular_flat_item(
        commands,
        row,
        theme,
        "Circular determinate · no stop",
        Some(0.64),
        false,
    );
    spawn_circular_flat_item(commands, row, theme, "Circular indeterminate", None, false);
    spawn_circular_wavy_item(
        commands,
        row,
        theme,
        "Circular wavy determinate",
        Some(0.5),
        true,
    );
    spawn_circular_wavy_item(
        commands,
        row,
        theme,
        "Circular wavy indeterminate",
        None,
        false,
    );
    spawn_circular_four_color_item(commands, row, theme, "Circular four-color");
}

/// Indeterminate circular ring whose active arc walks the four-colour
/// Expressive palette (`primary → primaryContainer → tertiary →
/// tertiaryContainer`) once per 1.8 s cycle.
fn spawn_circular_four_color_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
) {
    let item = spawn_progress_item(commands, parent, true);
    let holder = commands
        .spawn((
            Node {
                width: Val::Px(56.0),
                height: Val::Px(56.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(item),
        ))
        .id();

    let _ring = Md3ProgressIndicator::circular()
        .indeterminate()
        .without_end_stop()
        .four_color()
        .spawn(commands, holder, theme);
    // The crate paints the head/tail sweep, rotation, and colour cycle; no
    // gallery-side rotation marker, which would double the rotation.

    spawn_caption(commands, item, theme, caption, 11.0);
}

/// Spawns a 190 dp column that holds one progress indicator and its caption.
fn spawn_progress_item(commands: &mut Commands, parent: Entity, centered: bool) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Px(190.0),
                flex_direction: FlexDirection::Column,
                align_items: if centered {
                    AlignItems::Center
                } else {
                    AlignItems::FlexStart
                },
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// A flat linear track spawned by the crate so indeterminate values stagger.
fn spawn_linear_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    indicator: Md3ProgressIndicator,
) {
    let item = spawn_progress_item(commands, parent, false);
    let track = indicator.spawn(commands, item, theme);
    commands
        .entity(track)
        .entry::<Node>()
        .and_modify(|mut node| node.width = Val::Px(180.0));

    spawn_caption(commands, item, theme, caption, 11.0);
}

/// Expressive wavy linear track rendered as a sampled sine of dots.
///
/// Mirrors the Flutter gallery's custom painter (`communication.dart`): the crate's
/// `spawn_linear_wave_dots` owns the wave
/// `y = amplitude * sin(x / wavelength * τ + phase * τ)`.
///
/// Determinate demos pin the phase at zero (static sine clipped at the value, with the
/// thicker head dot at the fill point); indeterminate demos sweep the fill 0→100 % on the
/// 1800 ms controller cycle. Reduced Motion freezes the indeterminate phase at zero with
/// every dot active.
fn spawn_linear_wavy_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    state: Md3ProgressState,
) {
    let item = spawn_progress_item(commands, parent, false);
    let width = 180.0_f32;
    let height = 24.0_f32;
    let wavelength = 24.0_f32;
    let dot = 4.0_f32;
    let dots = 45_usize;

    let track = commands
        .spawn((
            state.clone(),
            Node {
                width: Val::Px(width),
                height: Val::Px(height),
                ..default()
            },
            ChildOf(item),
        ))
        .id();

    spawn_linear_wave_dots(
        commands, track, theme, &state, width, height, wavelength, dot, dots,
    );

    spawn_caption(commands, item, theme, caption, 11.0);
}

/// Circular ring from the crate, optionally with the trailing stop dot.
fn spawn_circular_flat_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    value: Option<f32>,
    end_stop: bool,
) {
    let item = spawn_progress_item(commands, parent, true);
    let holder = commands
        .spawn((
            Node {
                width: Val::Px(56.0),
                height: Val::Px(56.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(item),
        ))
        .id();

    let builder = match value {
        Some(value) => Md3ProgressIndicator::circular().determinate(value),
        None => Md3ProgressIndicator::circular().indeterminate(),
    };
    let builder = if end_stop {
        builder.with_end_stop()
    } else {
        builder.without_end_stop()
    };
    let _ring = builder.spawn(commands, holder, theme);
    // The crate animates the indeterminate arc (head/tail sweep + rotation);
    // adding the gallery rotation marker would rotate it twice.

    spawn_caption(commands, item, theme, caption, 11.0);
}

/// Expressive wavy circular ring rendered as a scalloped dot ring.
fn spawn_circular_wavy_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    value: Option<f32>,
    end_stop: bool,
) {
    let scheme = theme.color_scheme();
    let item = spawn_progress_item(commands, parent, true);
    let size = 56.0_f32;
    let center = size / 2.0;
    let base_radius = 20.0_f32;
    let amplitude = 3.0_f32;
    let dot = 4.0_f32;
    let count = 24_usize;
    let active_count = value.map_or(18, |value| (value * count as f32).round() as usize);

    let ring = commands
        .spawn((
            Node {
                width: Val::Px(size),
                height: Val::Px(size),
                ..default()
            },
            ChildOf(item),
        ))
        .id();

    if value.is_none() {
        commands
            .entity(ring)
            .insert((UiTransform::default(), LoadingOrb));
    }

    for index in 0..count {
        let theta =
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * index as f32 / count as f32;
        let radius = base_radius + amplitude * (theta * 5.0).sin();
        let x = center + radius * theta.cos();
        let y = center + radius * theta.sin();
        let active = index < active_count;
        let color = if active {
            scheme.primary
        } else {
            scheme.secondary_container
        };
        let token = if active {
            SemanticToken::Primary
        } else {
            SemanticToken::SecondaryContainer
        };
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(x - dot / 2.0),
                top: Val::Px(y - dot / 2.0),
                width: Val::Px(dot),
                height: Val::Px(dot),
                border_radius: BorderRadius::all(Val::Px(dot / 2.0)),
                ..default()
            },
            BackgroundColor(color),
            ThemeBackgroundColor::new(token),
            ChildOf(ring),
        ));
    }

    if end_stop && let Some(value) = value {
        spawn_circular_stop_dot(commands, ring, theme, value, base_radius, amplitude, center);
    }

    spawn_caption(commands, item, theme, caption, 11.0);
}

/// Spawns the trailing stop dot on the wavy circular ring at the given value.
fn spawn_circular_stop_dot(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    value: f32,
    base_radius: f32,
    amplitude: f32,
    center: f32,
) {
    let scheme = theme.color_scheme();
    let diameter = 4.0_f32;
    let theta = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * value;
    // Same wave radius formula as the wavy dots above, so the stop dot sits
    // exactly on the wavy path instead of floating inside it.
    let radius = base_radius + amplitude * (theta * 5.0).sin();
    let x = center + radius * theta.cos();
    let y = center + radius * theta.sin();
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(x - diameter / 2.0),
            top: Val::Px(y - diameter / 2.0),
            width: Val::Px(diameter),
            height: Val::Px(diameter),
            border_radius: BorderRadius::all(Val::Px(diameter / 2.0)),
            ..default()
        },
        BackgroundColor(scheme.primary),
        ThemeBackgroundColor::new(SemanticToken::Primary),
        ChildOf(parent),
    ));
}
