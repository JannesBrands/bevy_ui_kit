//! Visual density, breakpoints, and safe-area/media-query samples
//! (MD3-F17, F18, F19).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent};
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::components::selection::{Md3Checkbox, Md3Chip, Md3ChipKind, Md3Switch};
use bevy_ui_material::core::a11y::enforce_min_touch_target_with_density;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3SizeMode};
use bevy_ui_material::foundations::breakpoints::{
    Breakpoint, DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect,
    HeightBreakpoint, Md3ViewportContext, SafeAreaInsets,
};
use bevy_ui_material::foundations::visual_density::{MAX_DENSITY, MIN_DENSITY};
use bevy_ui_material::{
    Md3MaterialTapTargetSize, Md3SafeAreaPolicy, Md3Theme, Md3VisualDensity, SemanticToken,
    ThemeBackgroundColor,
};

use super::helpers;
use crate::runtime::SampleContext;

/// State of the density sample: the preview host, the current density and tap-target
/// policy, and the readout entity.
#[derive(Component)]
struct DensityDemo {
    host: Entity,
    density: Md3VisualDensity,
    tap_size: Md3MaterialTapTargetSize,
    readout: Entity,
}

/// Formats the density readout: base size adjustment, tap target, and the padded 32×24
/// specimen.
fn density_summary(theme: &Md3Theme, demo: &DensityDemo) -> String {
    let density = theme.visual_density;
    let tap = theme.material_tap_target_size;
    let (base_h, base_v) = density.base_size_adjustment_dp();
    let (min_w, min_h) = density.effective_min_size_dp(32.0, 24.0);
    let mut spec = Md3LayoutSpec::default()
        .with_width(Md3SizeMode::Fixed(32.0))
        .with_height(Md3SizeMode::Fixed(24.0));
    let changed = enforce_min_touch_target_with_density(&mut spec, density, tap);
    let spec_w = match spec.width {
        Md3SizeMode::Fixed(v) => v,
        _ => spec.min_width.unwrap_or(32.0),
    };
    let spec_h = match spec.height {
        Md3SizeMode::Fixed(v) => v,
        _ => spec.min_height.unwrap_or(24.0),
    };
    format!(
        "density ({:.1}, {:.1}) · base ({:.1}, {:.1}) dp · tap target {:.1}×{:.1} dp ({:.1}) · 32×24 min → {:.1}×{:.1} · padded spec {:.1}×{:.1} (changed {}) · policy {:?}",
        density.horizontal(),
        density.vertical(),
        base_h,
        base_v,
        density.tap_target_width_dp(),
        density.tap_target_height_dp(),
        density.tap_target_dp(),
        min_w,
        min_h,
        spec_w,
        spec_h,
        changed,
        demo.tap_size,
    )
}

/// Despawns every child of `host` before the preview is repopulated.
fn clear_host(commands: &mut Commands, children: &Query<&Children>, host: Entity) {
    if let Ok(kids) = children.get(host) {
        for child in kids {
            commands.entity(*child).despawn();
        }
    }
}

/// Spawns the sample widgets plus the footprint and tap-target specimens for the current
/// density.
fn populate_density_host(commands: &mut Commands, theme: &Md3Theme, host: Entity) {
    let scheme = theme.color_scheme();
    let density = theme.visual_density;
    let tap = theme.material_tap_target_size;
    let (min_w, min_h) = density.effective_min_size_dp(32.0, 24.0);

    let _ = Md3CommonButton::new("Save")
        .variant(Md3ButtonVariant::Filled)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(commands, host, theme);
    let _ = Md3Checkbox::new()
        .label("Accept terms")
        .spawn(commands, host, theme);
    let _ = Md3Switch::new(true)
        .semantic_label("Notifications")
        .spawn(commands, host, theme);
    let _ = Md3Chip::new("Filter", Md3ChipKind::Filter)
        .selected(true)
        .spawn(commands, host, theme);

    // Both specimen boxes follow the tap-target policy (not just density):
    // a 32×24 spec enforced through `enforce_min_touch_target_with_density`
    // stays 32×24 under ShrinkWrap and grows to the padded tap target under
    // Padded. Labels live below the boxes so they never overflow them.
    let mut spec = Md3LayoutSpec::default()
        .with_width(Md3SizeMode::Fixed(32.0))
        .with_height(Md3SizeMode::Fixed(24.0));
    let _ = enforce_min_touch_target_with_density(&mut spec, density, tap);
    let spec_dp = |mode: &Md3SizeMode, fallback: f32| match mode {
        Md3SizeMode::Fixed(value) => *value,
        _ => fallback,
    };
    let box_w = spec_dp(&spec.width, 32.0);
    let box_h = spec_dp(&spec.height, 24.0);
    let _ = (min_w, min_h);

    let footprint_cell = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(4.0),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(host),
        ))
        .id();
    commands.spawn((
        Node {
            width: Val::Px(box_w),
            max_width: Val::Percent(100.0),
            height: Val::Px(box_h),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            border: UiRect::all(Val::Px(1.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(scheme.secondary_container),
        BorderColor::all(scheme.outline),
        ChildOf(footprint_cell),
    ));
    commands.spawn((
        Text::new(format!("footprint {:.0}×{:.0} dp", box_w, box_h)),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(10.0)),
            ..default()
        },
        TextColor(scheme.on_secondary_container),
        ChildOf(footprint_cell),
    ));
    let target_cell = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(4.0),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(host),
        ))
        .id();
    commands.spawn((
        Node {
            width: Val::Px(box_w),
            max_width: Val::Percent(100.0),
            height: Val::Px(box_h),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            border: UiRect::all(Val::Px(2.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(scheme.tertiary_container),
        BorderColor::all(scheme.tertiary),
        ChildOf(target_cell),
    ));
    commands.spawn((
        Text::new(format!(
            "tap {:.0} dp · {}",
            density.tap_target_dp(),
            if tap.is_shrink_wrap() {
                "shrink-wrap"
            } else {
                "padded"
            }
        )),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(10.0)),
            ..default()
        },
        TextColor(scheme.on_tertiary_container),
        ChildOf(target_cell),
    ));
}

/// Clears and repopulates the density preview host from the current theme.
fn rebuild_density_host(
    commands: &mut Commands,
    theme: &Md3Theme,
    children: &Query<&Children>,
    demo: &DensityDemo,
) {
    clear_host(commands, children, demo.host);
    populate_density_host(commands, theme, demo.host);
}

/// MD3-F17: Visual Density & Touch Targets.
pub(super) fn spawn_visual_density(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Visual Density & Touch Targets",
        "Cycle density presets or custom horizontal/vertical pairs and compare padded versus shrink-wrapped tap targets.",
    );
    let status = helpers::status(
        cx,
        page,
        "Cycle Standard / Comfortable / Compact, nudge custom density axes, and toggle tap-target policy.",
    );
    let theme = cx.md3_theme;
    let readout = helpers::spawn_text(
        cx,
        page,
        "density (0.0, 0.0) · tap target 48 dp",
        12.0,
        theme.color_scheme().on_surface_variant,
    );

    let preview = helpers::section(cx, page, "Live footprint preview");
    let host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(theme.color_scheme().surface_container_low),
            ChildOf(preview),
        ))
        .id();
    let demo = DensityDemo {
        host,
        density: theme.visual_density,
        tap_size: theme.material_tap_target_size,
        readout,
    };
    populate_density_host(cx.commands, theme, host);

    let controls = helpers::section(cx, page, "Density controls");
    let row = helpers::row(cx, controls);
    for (name, preset) in [
        ("Standard", Md3VisualDensity::STANDARD),
        ("Comfortable", Md3VisualDensity::COMFORTABLE),
        ("Compact", Md3VisualDensity::COMPACT),
    ] {
        let button = helpers::action_button(cx, row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut theme: ResMut<Md3Theme>,
                  mut demos: Query<&mut DensityDemo>,
                  children: Query<&Children>,
                  mut commands: Commands,
                  mut texts: Query<&mut Text>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                demo.density = preset;
                theme.set_visual_density(preset);
                rebuild_density_host(&mut commands, &theme, &children, &demo);
                let summary = density_summary(&theme, &demo);
                helpers::update_status(&mut texts, demo.readout, summary);
                helpers::update_status(&mut texts, status, format!("Density preset: {name}"));
            },
        );
    }
    for (name, axis, delta) in [
        ("H -0.5", true, -0.5_f32),
        ("H +0.5", true, 0.5),
        ("V -0.5", false, -0.5),
        ("V +0.5", false, 0.5),
    ] {
        let button = helpers::action_button(cx, row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut theme: ResMut<Md3Theme>,
                  mut demos: Query<&mut DensityDemo>,
                  children: Query<&Children>,
                  mut commands: Commands,
                  mut texts: Query<&mut Text>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                let h = (demo.density.horizontal() + if axis { delta } else { 0.0 })
                    .clamp(MIN_DENSITY, MAX_DENSITY);
                let v = (demo.density.vertical() + if axis { 0.0 } else { delta })
                    .clamp(MIN_DENSITY, MAX_DENSITY);
                demo.density = Md3VisualDensity::custom(h, v);
                theme.set_visual_density(demo.density);
                rebuild_density_host(&mut commands, &theme, &children, &demo);
                helpers::update_status(&mut texts, demo.readout, density_summary(&theme, &demo));
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Custom density ({h:.1}, {v:.1})"),
                );
            },
        );
    }
    let tap_button = helpers::action_button(cx, row, "Toggle Padded / ShrinkWrap");
    cx.commands.entity(tap_button).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut DensityDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.tap_size = match demo.tap_size {
                Md3MaterialTapTargetSize::Padded => Md3MaterialTapTargetSize::ShrinkWrap,
                _ => Md3MaterialTapTargetSize::Padded,
            };
            theme.set_material_tap_target_size(demo.tap_size);
            rebuild_density_host(&mut commands, &theme, &children, &demo);
            helpers::update_status(&mut texts, demo.readout, density_summary(&theme, &demo));
            helpers::update_status(
                &mut texts,
                status,
                format!("Tap target policy: {:?}", demo.tap_size),
            );
        },
    );
    helpers::caption(
        cx,
        controls,
        "Each density step is 4 dp: the padded tap target shrinks from 48 dp to 44 dp (comfortable) and 40 dp (compact).",
    );
    cx.commands.entity(page).insert(demo);
}

/// State of the breakpoint sample: the simulated size, side insets, hinge flag, and the
/// readout, bar, and label entities.
#[derive(Component)]
struct BreakpointDemo {
    width: f32,
    height: f32,
    side_insets: f32,
    hinge: bool,
    readout: Entity,
    raw_bar: Entity,
    effective_bar: Entity,
    raw_label: Entity,
    effective_label: Entity,
}

/// Builds an `Md3ViewportContext` from the demo size, adding side safe-area insets and a
/// vertical hinge when they are enabled.
fn breakpoint_context(demo: &BreakpointDemo) -> Md3ViewportContext {
    let mut context = Md3ViewportContext::new(demo.width, demo.height);
    if demo.side_insets > 0.0 {
        context = context.with_safe_area(SafeAreaInsets::new(
            0.0,
            demo.side_insets,
            0.0,
            demo.side_insets,
        ));
    }
    if demo.hinge {
        let mid = demo.width * 0.5;
        context = context.with_display_features(vec![DisplayFeature::new(
            DisplayRect::new(mid - 10.0, 0.0, mid + 10.0, demo.height),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::PostureFlat,
        )]);
    }
    context
}

/// Formats the raw and effective width classes, height class, orientation, usable width,
/// and pane count of a viewport context.
fn breakpoint_summary(context: &Md3ViewportContext) -> String {
    format!(
        "raw {:.0}×{:.0} dp · width {:?} · effective {:?} · height {:?} · orientation {:?} · usable {:.0} dp · panes {}",
        context.width_dp,
        context.height_dp,
        context.width_breakpoint(),
        context.effective_width_breakpoint(),
        context.height_breakpoint(),
        context.orientation(),
        context.usable_width_dp(),
        context.effective_width_breakpoint().recommended_panes(),
    )
}

/// Updates the readout, labels, and raw/effective width bars to match the demo viewport.
fn refresh_breakpoint_demo(
    demo: &BreakpointDemo,
    texts: &mut Query<&mut Text>,
    nodes: &mut Query<&mut Node>,
) {
    let context = breakpoint_context(demo);
    helpers::update_status(texts, demo.readout, breakpoint_summary(&context));
    helpers::update_status(
        texts,
        demo.raw_label,
        format!("raw {:.0} dp", context.width_dp),
    );
    helpers::update_status(
        texts,
        demo.effective_label,
        format!("effective {:.0} dp", context.usable_width_dp()),
    );
    let raw_px = (context.width_dp / 1800.0 * 300.0).clamp(4.0, 300.0);
    let effective_px = (context.usable_width_dp() / 1800.0 * 300.0).clamp(4.0, 300.0);
    if let Ok(mut node) = nodes.get_mut(demo.raw_bar) {
        node.width = Val::Px(raw_px);
    }
    if let Ok(mut node) = nodes.get_mut(demo.effective_bar) {
        node.width = Val::Px(effective_px);
    }
}

/// MD3-F18: Breakpoints & Viewport Context.
pub(super) fn spawn_breakpoints(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Breakpoints & Viewport Context",
        "Resize a simulated Md3ViewportContext across all five width classes, add insets or a vertical hinge, and compare raw and effective classes.",
    );
    let status = helpers::status(
        cx,
        page,
        "Change width and height presets, add side insets, or toggle a vertical hinge.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let readout = helpers::spawn_text(
        cx,
        page,
        breakpoint_summary(&Md3ViewportContext::new(850.0, 600.0)),
        12.0,
        scheme.on_surface_variant,
    );

    let bars_section = helpers::section(cx, page, "Raw vs effective usable width");
    let raw_label = helpers::spawn_text(cx, bars_section, "raw 850 dp", 11.0, scheme.on_surface);
    let raw_bar = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(142.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(14.0),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(scheme.outline),
            ChildOf(bars_section),
        ))
        .id();
    let effective_label = helpers::spawn_text(
        cx,
        bars_section,
        "effective 850 dp",
        11.0,
        scheme.on_surface,
    );
    let effective_bar = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(142.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(14.0),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(scheme.primary),
            ChildOf(bars_section),
        ))
        .id();
    let demo = BreakpointDemo {
        width: 850.0,
        height: 600.0,
        side_insets: 0.0,
        hinge: false,
        readout,
        raw_bar,
        effective_bar,
        raw_label,
        effective_label,
    };

    let controls = helpers::section(cx, page, "Simulated viewport controls");
    let row = helpers::row(cx, controls);
    for (name, width) in [
        ("Compact 480", 480.0_f32),
        ("Medium 720", 720.0),
        ("Expanded 1000", 1000.0),
        ("Large 1300", 1300.0),
        ("ExtraLarge 1700", 1700.0),
    ] {
        let button = helpers::action_button(cx, row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut BreakpointDemo>,
                  mut texts: Query<&mut Text>,
                  mut nodes: Query<&mut Node>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                demo.width = width;
                refresh_breakpoint_demo(&demo, &mut texts, &mut nodes);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Viewport width: {width:.0} dp"),
                );
            },
        );
    }
    let height_row = helpers::row(cx, controls);
    for (name, height) in [
        ("Height 900 (expanded)", 900.0_f32),
        ("Height 600 (medium)", 600.0),
        ("Height 420 (compact)", 420.0),
    ] {
        let button = helpers::action_button(cx, height_row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut BreakpointDemo>,
                  mut texts: Query<&mut Text>,
                  mut nodes: Query<&mut Node>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                demo.height = height;
                refresh_breakpoint_demo(&demo, &mut texts, &mut nodes);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Viewport height: {height:.0} dp"),
                );
            },
        );
    }
    let side_button = helpers::action_button(cx, height_row, "Toggle side insets 24 dp");
    cx.commands.entity(side_button).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut BreakpointDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.side_insets = if demo.side_insets > 0.0 { 0.0 } else { 24.0 };
            refresh_breakpoint_demo(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                format!("Side safe-area insets: {:.0} dp each", demo.side_insets),
            );
        },
    );
    let hinge_button = helpers::action_button(cx, height_row, "Toggle vertical hinge");
    cx.commands.entity(hinge_button).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut BreakpointDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.hinge = !demo.hinge;
            refresh_breakpoint_demo(&demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                if demo.hinge {
                    "Vertical hinge inserted at the viewport midpoint"
                } else {
                    "Hinge removed"
                },
            );
        },
    );
    let step_row = helpers::row(cx, controls);
    for (name, delta) in [("Width -40 dp", -40.0_f32), ("Width +40 dp", 40.0)] {
        let button = helpers::action_button(cx, step_row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut demos: Query<&mut BreakpointDemo>,
                  mut texts: Query<&mut Text>,
                  mut nodes: Query<&mut Node>| {
                let Ok(mut demo) = demos.single_mut() else {
                    return;
                };
                demo.width = (demo.width + delta).clamp(240.0, 1900.0);
                refresh_breakpoint_demo(&demo, &mut texts, &mut nodes);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Viewport width: {:.0} dp", demo.width),
                );
            },
        );
    }

    let thresholds = helpers::section(cx, page, "Breakpoint thresholds");
    let threshold_row = helpers::row(cx, thresholds);
    for (name, value) in [
        ("Compact", Breakpoint::Compact.min_width_dp()),
        ("Medium", Breakpoint::Medium.min_width_dp()),
        ("Expanded", Breakpoint::Expanded.min_width_dp()),
        ("Large", Breakpoint::Large.min_width_dp()),
        ("ExtraLarge", Breakpoint::ExtraLarge.min_width_dp()),
    ] {
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(118.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                },
                ChildOf(threshold_row),
            ))
            .id();
        helpers::spawn_text(cx, cell, name, 12.0, scheme.on_surface);
        helpers::caption(cx, cell, format!("min {value:.0} dp"));
    }
    helpers::caption(
        cx,
        thresholds,
        "HeightBreakpoint: Compact < 480 dp, Medium 480–900 dp, Expanded ≥ 900 dp. recommended_panes: 1 / 2 / 3.",
    );
    cx.commands.entity(page).insert(demo);
}

/// Marks the preview app bar so its `Md3SafeAreaPolicy` can be queried and toggled.
#[derive(Component)]
struct AppBarPolicy;

/// Marks the preview bottom bar so its `Md3SafeAreaPolicy` can be queried and toggled.
#[derive(Component)]
struct BottomBarPolicy;

/// Marks the media-query readout text entity.
#[derive(Component)]
struct SafeAreaReadout;

/// Formats view padding, view insets, and resolved padding from `MediaQueryData`.
fn media_summary(media: &MediaQueryData) -> String {
    let padding = media.padding();
    format!(
        "viewPadding T{:.0} R{:.0} B{:.0} L{:.0} · viewInsets B{:.0} · padding T{:.0} R{:.0} B{:.0} L{:.0}",
        media.view_padding.top,
        media.view_padding.right,
        media.view_padding.bottom,
        media.view_padding.left,
        media.view_insets.bottom,
        padding.top,
        padding.right,
        padding.bottom,
        padding.left,
    )
}

/// MD3-F19: Safe Area & MediaQuery Projection.
pub(super) fn spawn_safe_area(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Safe Area & MediaQuery Projection",
        "Drive MediaQueryData insets and a simulated keyboard, then watch Md3SafeAreaPolicy fold them into bar and sheet previews.",
    );
    let status = helpers::status(
        cx,
        page,
        "Add top, bottom, and side insets, toggle the keyboard inset, and compare padded versus height-extending policies.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let readout = helpers::spawn_text(
        cx,
        page,
        "viewPadding T0 R0 B0 L0 · viewInsets B0 · padding T0 R0 B0 L0",
        12.0,
        scheme.on_surface_variant,
    );
    cx.commands.entity(readout).insert(SafeAreaReadout);

    let preview_section = helpers::section(cx, page, "Policy previews");
    let preview_col = helpers::column(cx, preview_section);
    let appbar = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(48.0),
                min_height: Val::Px(48.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(scheme.primary_container),
            ThemeBackgroundColor::new(SemanticToken::PrimaryContainer),
            Md3SafeAreaPolicy::top_primary(),
            AppBarPolicy,
            ChildOf(preview_col),
        ))
        .id();
    helpers::bound_text(
        cx,
        appbar,
        "App bar · Md3SafeAreaPolicy::top_primary()",
        12.0,
        SemanticToken::OnPrimaryContainer,
    );
    let bottom = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(48.0),
                min_height: Val::Px(48.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(scheme.secondary_container),
            ThemeBackgroundColor::new(SemanticToken::SecondaryContainer),
            Md3SafeAreaPolicy::bottom_bar(),
            BottomBarPolicy,
            ChildOf(preview_col),
        ))
        .id();
    helpers::bound_text(
        cx,
        bottom,
        "Bottom bar · Md3SafeAreaPolicy::bottom_bar()",
        12.0,
        SemanticToken::OnSecondaryContainer,
    );
    let sheet_row = helpers::row(cx, preview_col);
    let start_edge = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(64.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(110.0),
                min_height: Val::Px(110.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(scheme.tertiary_container),
            ThemeBackgroundColor::new(SemanticToken::TertiaryContainer),
            Md3SafeAreaPolicy::start_edge(),
            ChildOf(sheet_row),
        ))
        .id();
    helpers::bound_text(
        cx,
        start_edge,
        "Rail",
        12.0,
        SemanticToken::OnTertiaryContainer,
    );
    let padded_sheet = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(240.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(96.0),
                min_height: Val::Px(96.0),
                padding: UiRect::all(Val::Px(12.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_high),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerHigh),
            Md3SafeAreaPolicy::new()
                .maintain_top(true)
                .maintain_bottom(true)
                .maintain_start(true)
                .maintain_end(true),
            ChildOf(sheet_row),
        ))
        .id();
    helpers::bound_text(
        cx,
        padded_sheet,
        "Padded sheet (all edges, no height extension)",
        11.0,
        SemanticToken::OnSurface,
    );

    let pane_section = helpers::section(cx, page, "Pane-local MediaQueryDataComponent");
    let pane = cx
        .commands
        .spawn((
            MediaQueryDataComponent(
                MediaQueryData::new(Vec2::new(360.0, 120.0), 1.0)
                    .with_view_padding(SafeAreaInsets::new(20.0, 0.0, 12.0, 0.0)),
            ),
            Node {
                width: Val::Px(260.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(80.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                padding: UiRect::all(Val::Px(8.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container),
            ChildOf(pane_section),
        ))
        .id();
    let pane_bar = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(28.0),
                min_height: Val::Px(28.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(scheme.primary),
            Md3SafeAreaPolicy::top_primary(),
            ChildOf(pane),
        ))
        .id();
    helpers::spawn_text(
        cx,
        pane_bar,
        "Pane-local top 20 dp",
        11.0,
        scheme.on_primary,
    );

    let controls = helpers::section(cx, page, "Inset controls");
    let row = helpers::row(cx, controls);
    let top = helpers::action_button(cx, row, "Cycle top inset");
    cx.commands.entity(top).observe(
        move |_: On<Activate>, mut media: ResMut<MediaQueryData>, mut texts: Query<&mut Text>| {
            media.view_padding.top = match media.view_padding.top {
                t if t < 12.0 => 24.0,
                t if t < 36.0 => 48.0,
                _ => 0.0,
            };
            helpers::update_status(&mut texts, readout, media_summary(&media));
            helpers::update_status(
                &mut texts,
                status,
                format!("Top viewPadding: {:.0} dp", media.view_padding.top),
            );
        },
    );
    let bottom_button = helpers::action_button(cx, row, "Cycle bottom inset");
    cx.commands.entity(bottom_button).observe(
        move |_: On<Activate>, mut media: ResMut<MediaQueryData>, mut texts: Query<&mut Text>| {
            media.view_padding.bottom = match media.view_padding.bottom {
                b if b < 16.0 => 34.0,
                b if b < 50.0 => 64.0,
                _ => 0.0,
            };
            helpers::update_status(&mut texts, readout, media_summary(&media));
            helpers::update_status(
                &mut texts,
                status,
                format!("Bottom viewPadding: {:.0} dp", media.view_padding.bottom),
            );
        },
    );
    let keyboard = helpers::action_button(cx, row, "Toggle keyboard inset 240 dp");
    cx.commands.entity(keyboard).observe(
        move |_: On<Activate>, mut media: ResMut<MediaQueryData>, mut texts: Query<&mut Text>| {
            media.view_insets.bottom = if media.view_insets.bottom > 0.0 {
                0.0
            } else {
                240.0
            };
            helpers::update_status(&mut texts, readout, media_summary(&media));
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Keyboard viewInsets.bottom: {:.0} dp",
                    media.view_insets.bottom
                ),
            );
        },
    );
    let sides = helpers::action_button(cx, row, "Cycle side inset");
    cx.commands.entity(sides).observe(
        move |_: On<Activate>, mut media: ResMut<MediaQueryData>, mut texts: Query<&mut Text>| {
            let next = match media.view_padding.left {
                s if s < 8.0 => 16.0,
                s if s < 24.0 => 32.0,
                _ => 0.0,
            };
            media.view_padding.left = next;
            media.view_padding.right = next;
            helpers::update_status(&mut texts, readout, media_summary(&media));
            helpers::update_status(
                &mut texts,
                status,
                format!("Side viewPadding: {next:.0} dp"),
            );
        },
    );
    let bottom_policy = helpers::action_button(cx, row, "Toggle maintainBottomViewPadding");
    cx.commands.entity(bottom_policy).observe(
        move |_: On<Activate>,
              mut policies: Query<&mut Md3SafeAreaPolicy, With<BottomBarPolicy>>,
              mut texts: Query<&mut Text>| {
            let Ok(mut policy) = policies.single_mut() else {
                return;
            };
            policy.maintain_bottom_view_padding = !policy.maintain_bottom_view_padding;
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Bottom bar maintain_bottom_view_padding: {}",
                    policy.maintain_bottom_view_padding
                ),
            );
        },
    );
    let appbar_extend = helpers::action_button(cx, row, "Toggle app bar extend height");
    cx.commands.entity(appbar_extend).observe(
        move |_: On<Activate>,
              mut policies: Query<&mut Md3SafeAreaPolicy, With<AppBarPolicy>>,
              mut texts: Query<&mut Text>| {
            let Ok(mut policy) = policies.single_mut() else {
                return;
            };
            policy.extend_height = !policy.extend_height;
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "App bar extend_height: {} ({} padding growth)",
                    policy.extend_height,
                    if policy.extend_height {
                        "height +"
                    } else {
                        "padding-only"
                    }
                ),
            );
        },
    );
    helpers::caption(
        cx,
        controls,
        "MediaQueryData is the viewport truth; sync_md3_media_query_projection_system mirrors geometry and insets to Md3ViewportContext.",
    );
}
