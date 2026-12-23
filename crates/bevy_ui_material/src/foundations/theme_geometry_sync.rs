//! Runtime geometry sync for `Node`-spawning builders (WP-27-1/MAT-12).
//!
//! Flutter rebuilds a widget when the ambient `Theme` changes
//! (`Theme.of`, `material/theme.dart:136-153`): a button whose
//! `VisualDensity` or `materialTapTargetSize` moves re-lays-out at
//! its new size in the same frame.
//!
//! Builders in this crate spawn their `Node` geometry from the theme
//! passed at spawn, so without a runtime pass a later `Md3Theme` edit
//! (or a `ThemeScope` mutation, or a running `AnimatedTheme` blend)
//! left the painted minima, the density-adjusted padding, and the
//! tap-target footprint frozen at the spawn snapshot.
//!
//! That was the MAT-12 defect: button extent/padding were
//! spawn-density snapshots, and the touch-target enforcement only
//! reached `Md3LayoutSpec` entities, never direct `Node`s.
//!
//! [`Md3ThemeGeometryBinding`] is the stamp a builder (or a host)
//! places on the entity whose geometry must follow the effective
//! theme. It carries:
//!
//! * the *undensitised* base minima and base padding, plus optional
//!   maxima;
//! * an optional density override (a style-pinned density wins over
//!   the theme density, exactly like Flutter's
//!   `ButtonStyle.visualDensity`);
//! * an optional tap-target policy override;
//! * for split painted/footprint surfaces such as the action buttons,
//!   the painted entity whose minima/padding the binding governs while
//!   the stamped entity owns the footprint box.
//!
//! [`sync_theme_geometry_system`] resolves the effective theme per
//! entity (nearest `ThemeScope`, then the transitional blend, then
//! the global `Md3Theme` resource — the same precedence as the colour
//! syncs).
//!
//! It writes `Node.min_width`/`min_height`/`padding` (painted entity)
//! and the footprint minima (stamped entity) from the current
//! `visual_density` plus `material_tap_target_size`, writing only
//! when a value actually differs.
//!
//! It is registered by `Md3BevyUiPlugin` after `UiSystems::Layout`, so
//! the writes land for the next layout pass without fighting the spec
//! apply; no respawn is needed.
//!
//! Builder stamps adopt the effective theme as their baseline on the
//! first sync without rewriting (their spawn geometry may come from an
//! explicit builder theme parameter that deliberately diverges from
//! the resource); from then on, effective density/tap-target changes
//! rewrite the geometry in the same pass.
//!
//! Widgets with one layout exception (cross-axis-only tap-target
//! floors on toggle cells, fixed chip visual height with an explicit
//! root height) attach a [`Md3ThemeGeometryHints`] companion next to
//! the binding.
//!
//! Density arithmetic mirrors Flutter: `effectiveConstraints` adds
//! `baseSizeAdjustment` (`density * 4` per axis) to the minimums
//! (`theme_data.dart:3307-3314,3326-3345`).
//!
//! The vertical padding edges take the full vertical delta clamped at
//! zero while the horizontal padding is exempt
//! (`button_style_button.dart:500-506`).
//!
//! A padded tap target floors the layout footprint at the
//! density-adjusted `kMinInteractiveDimension` (48 dp standard,
//! 44 comfortable, 40 compact) while `shrinkWrap` imposes none
//! (`constants.dart:27`, `theme_data.dart:403-412`).

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Query, Res};
use bevy::ui::{Node, UiRect, Val};
use bevy_ui_foundation::numeric::positive_or;

use super::theme::Md3Theme;
use super::theme_scope::ScopedThemeQueries;
use super::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

/// Spawn provenance of one entity's density-driven geometry
/// (WP-27-1/MAT-12).
///
/// Stamping this component binds the entity's `Node` minima/padding
/// (and, for split surfaces, its footprint box) to the effective
/// theme at runtime; see the module docs for the full contract. All
/// lengths are logical pixels; invalid values (negative/non-finite)
/// repair to `0` on every resolve.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3ThemeGeometryBinding {
    /// Undensitised minimum width (before the density delta; the
    /// `minimumSize` width the spawn density-adjusted).
    pub base_min_width_dp: f32,
    /// Undensitised minimum height (before the density delta).
    pub base_min_height_dp: f32,
    /// Undensitised padding as `[left, top, right, bottom]` before
    /// the vertical density delta (the density only ever adjusts the
    /// vertical edges, clamped at zero).
    pub base_padding_dp: [f32; 4],
    /// Maximum width cap applied after the density delta, when set.
    pub max_width_dp: Option<f32>,
    /// Maximum height cap applied after the density delta, when set.
    pub max_height_dp: Option<f32>,
    /// Style-pinned density (`ButtonStyle.visualDensity`): when set,
    /// the painted geometry and footprint follow it instead of the
    /// theme density, exactly like Flutter.
    pub density_override: Option<Md3VisualDensity>,
    /// Widget tap-target policy; `None` follows the effective theme's
    /// `materialTapTargetSize`.
    pub tap_target_size: Option<Md3MaterialTapTargetSize>,
    /// Painted inner surface of a split action surface (see
    /// `Md3ActionPaintedSurface`): its minima/padding are governed
    /// here, while the stamped entity's own node carries the
    /// footprint minima. `None` for a standalone `Node`, whose minima
    /// also floor at the padded tap target.
    pub painted_entity: Option<Entity>,
    /// Density the stamped geometry was last resolved with (the
    /// spawn density for builder stamps; the sync updates it whenever
    /// it writes).
    pub applied_density: Md3VisualDensity,
    /// Tap-target policy the stamped geometry was last resolved with.
    pub applied_tap_target_size: Md3MaterialTapTargetSize,
    /// Builder-stamp baseline adoption: when `true`, the first sync
    /// adopts the effective theme as the baseline *without* writing,
    /// so geometry spawned from an explicit builder theme parameter
    /// (the established builder contract, which may deliberately
    /// diverge from the global resource) stands until the effective
    /// theme actually changes. Hosts stamping a bare binding keep
    /// `false` and get their geometry populated on the first sync.
    pub adopt_baseline_on_first_sync: bool,
    /// Whether the sync has adopted/applied its first baseline.
    pub baseline_synced: bool,
}

impl Md3ThemeGeometryBinding {
    /// Creates a standalone binding from the undensitised base minima
    /// and padding (`[left, top, right, bottom]`).
    #[must_use]
    pub const fn new(
        base_min_width_dp: f32,
        base_min_height_dp: f32,
        base_padding_dp: [f32; 4],
    ) -> Self {
        Self {
            base_min_width_dp,
            base_min_height_dp,
            base_padding_dp,
            max_width_dp: None,
            max_height_dp: None,
            density_override: None,
            tap_target_size: None,
            painted_entity: None,
            applied_density: Md3VisualDensity::STANDARD,
            applied_tap_target_size: Md3MaterialTapTargetSize::Padded,
            adopt_baseline_on_first_sync: false,
            baseline_synced: false,
        }
    }

    /// Returns this binding recorded with the density/tap-target the
    /// stamped geometry was spawned with (builder stamps).
    #[must_use]
    pub const fn with_applied_geometry(
        mut self,
        density: Md3VisualDensity,
        tap_target_size: Md3MaterialTapTargetSize,
    ) -> Self {
        self.applied_density = density;
        self.applied_tap_target_size = tap_target_size;
        self
    }

    /// Returns this binding marked for baseline adoption on the first
    /// sync (builder stamps whose spawn geometry already reflects a
    /// builder theme parameter; see the field docs).
    #[must_use]
    pub const fn adopting_baseline_on_first_sync(mut self) -> Self {
        self.adopt_baseline_on_first_sync = true;
        self
    }

    /// Returns this binding with the painted inner surface set (split
    /// action surfaces: this entity owns the footprint box).
    #[must_use]
    pub const fn with_painted_entity(mut self, painted: Entity) -> Self {
        self.painted_entity = Some(painted);
        self
    }

    /// Returns this binding with the style-pinned density set.
    #[must_use]
    pub const fn with_density_override(mut self, density: Md3VisualDensity) -> Self {
        self.density_override = Some(density);
        self
    }

    /// Returns this binding with the widget tap-target policy set.
    #[must_use]
    pub const fn with_tap_target_size(mut self, size: Md3MaterialTapTargetSize) -> Self {
        self.tap_target_size = Some(size);
        self
    }

    /// Returns this binding with maximum caps set (applied after the
    /// density delta).
    #[must_use]
    pub const fn with_maxima(mut self, max_width_dp: f32, max_height_dp: f32) -> Self {
        self.max_width_dp = Some(max_width_dp);
        self.max_height_dp = Some(max_height_dp);
        self
    }
}

/// One resolved geometry snapshot for a binding under one effective
/// theme (see the module docs for the arithmetic).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3ResolvedThemeGeometry {
    /// Painted minimum width in dp (density-adjusted, capped).
    pub min_width_dp: f32,
    /// Painted minimum height in dp (density-adjusted, capped).
    pub min_height_dp: f32,
    /// Padding as `[left, top, right, bottom]` after the vertical
    /// density delta.
    pub padding_dp: [f32; 4],
    /// Tap-target footprint in dp (`0` while shrink-wrapped; the
    /// scalar the action spawns floor their outer box at).
    pub footprint_dp: f32,
}

/// Axis of a split surface whose tap-target floor applies to the cross
/// axis only (toggle-button cells floor the cross axis at the padded
/// target while the main axis keeps its constraints minimum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Md3ThemeGeometryCrossAxis {
    /// Horizontal layout: the cross axis is the height.
    Horizontal,
    /// Vertical layout: the cross axis is the width.
    Vertical,
}

/// Widget-specific refinements attached next to a
/// [`Md3ThemeGeometryBinding`] when the generic density/tap-target
/// arithmetic needs one layout exception (WP-29-1/B18).
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Md3ThemeGeometryHints {
    /// Replaces the density-adjusted stand-alone minimum height with a
    /// fixed logical extent (chips keep their 32 dp visual floor while
    /// only the tap-target footprint follows the theme density).
    pub(crate) fixed_min_height_dp: Option<f32>,
    /// Mirrors the resolved stand-alone height into the explicit
    /// `Node::height` slot (chips pin an explicit height at spawn so a
    /// runtime tap-target change must rewrite both fields).
    pub(crate) write_explicit_height: bool,
    /// Split surfaces floor only this cross axis at the footprint.
    pub(crate) cross_axis_floor: Option<Md3ThemeGeometryCrossAxis>,
    /// `ButtonStyle.fixedSize` width in logical pixels (WP-30-1/B18):
    /// the sync re-clamps it against the current density-adjusted
    /// minima/maxima and keeps width/min/max tight (Flutter
    /// `effectiveConstraints.constrain(fixedSize)`,
    /// `button_style_button.dart:481-495`).
    pub(crate) fixed_width_dp: Option<f32>,
    /// `ButtonStyle.fixedSize` height in logical pixels; see
    /// [`Self::fixed_width_dp`].
    pub(crate) fixed_height_dp: Option<f32>,
}

/// Sanitises one base length (negative/non-finite counts as `0`).
const fn base_or_zero(value: f32) -> f32 {
    positive_or(value, 0.0)
}

/// Resolves `binding` under `theme` (the module docs give the Flutter
/// formulas).
///
/// The minima are the *painted* minima (no tap-target floor);
/// standalone hosts floor them at the per-axis tap targets in
/// [`sync_theme_geometry_system`], split surfaces floor the outer
/// box at [`Md3ResolvedThemeGeometry::footprint_dp`] instead —
/// mirroring Flutter's painted `Material` inside `_InputPadding`
/// (`button_style_button.dart:578-613`).
#[must_use]
pub fn resolve_theme_geometry(
    binding: &Md3ThemeGeometryBinding,
    theme: &Md3Theme,
) -> Md3ResolvedThemeGeometry {
    let density = binding
        .density_override
        .unwrap_or(theme.visual_density)
        .sanitised();
    let tap_target = binding
        .tap_target_size
        .unwrap_or(theme.material_tap_target_size);
    let delta_x = density.min_size_delta_x_dp();
    let delta_y = density.min_size_delta_y_dp();
    let mut min_width = (base_or_zero(binding.base_min_width_dp) + delta_x).max(0.0);
    let mut min_height = (base_or_zero(binding.base_min_height_dp) + delta_y).max(0.0);
    if let Some(max) = binding.max_width_dp.map(base_or_zero) {
        min_width = min_width.min(max);
    }
    if let Some(max) = binding.max_height_dp.map(base_or_zero) {
        min_height = min_height.min(max);
    }
    let base = binding.base_padding_dp;
    Md3ResolvedThemeGeometry {
        min_width_dp: min_width,
        min_height_dp: min_height,
        padding_dp: [
            base_or_zero(base[0]),
            (base_or_zero(base[1]) + delta_y).max(0.0),
            base_or_zero(base[2]),
            (base_or_zero(base[3]) + delta_y).max(0.0),
        ],
        footprint_dp: match tap_target {
            Md3MaterialTapTargetSize::Padded => density.tap_target_dp(),
            Md3MaterialTapTargetSize::ShrinkWrap => 0.0,
        },
    }
}

/// Writes one pixel extent when it differs; returns `true` on a write.
fn write_px_extent(slot: &mut Val, desired_dp: f32) -> bool {
    let desired = Val::Px(desired_dp.max(0.0));
    if *slot == desired {
        false
    } else {
        *slot = desired;
        true
    }
}

/// Rewrites every bound entity's density-driven geometry from its
/// effective theme (WP-27-1/MAT-12; see the module docs).
///
/// Change-gated by value equality like the colour syncs: idle frames
/// stay write-free, and a theme/scope/transitional change rewrites
/// the affected minima, padding, and footprint in the same pass.
/// Entities with an `Md3LayoutSpec` keep their spec-owned bounds (the
/// touch-target system governs those); bindings are stamped by the
/// direct-`Node` builders instead.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive per-binding resolve/write pass over minima, padding, fixed axes, and footprint"
)]
pub fn sync_theme_geometry_system(
    theme: Option<Res<Md3Theme>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    mut bindings: Query<(
        Entity,
        &mut Md3ThemeGeometryBinding,
        Option<&Md3ThemeGeometryHints>,
    )>,
    mut nodes: Query<&mut Node>,
) {
    for (entity, mut binding, hints) in &mut bindings {
        let hints = hints.copied().unwrap_or_default();
        let Some(effective) = scoped_theme.effective_cow(entity, theme.as_deref()) else {
            continue;
        };
        let effective_density = binding
            .density_override
            .unwrap_or(effective.visual_density)
            .sanitised();
        let effective_tap = binding
            .tap_target_size
            .unwrap_or(effective.material_tap_target_size);
        if !binding.baseline_synced && binding.adopt_baseline_on_first_sync {
            // Builder stamp: the spawn geometry already reflects the
            // builder's theme parameter (which may deliberately
            // diverge from the resource); adopt the effective theme
            // as the baseline without rewriting it.
            binding.baseline_synced = true;
            binding.applied_density = effective_density;
            binding.applied_tap_target_size = effective_tap;
            continue;
        }
        if binding.baseline_synced
            && effective_density == binding.applied_density.sanitised()
            && effective_tap == binding.applied_tap_target_size
        {
            continue;
        }
        let resolved = resolve_theme_geometry(&binding, &effective);
        let painted = binding.painted_entity.unwrap_or(entity);
        // The painted minima/padding: tap-target flooring applies to
        // standalone nodes only (split surfaces floor their outer
        // box below instead).
        let (painted_min_width, painted_min_height) = if binding.painted_entity.is_some() {
            (resolved.min_width_dp, resolved.min_height_dp)
        } else {
            let tap_target = binding
                .tap_target_size
                .unwrap_or(effective.material_tap_target_size);
            let density = binding
                .density_override
                .unwrap_or(effective.visual_density)
                .sanitised();
            let min_height = hints
                .fixed_min_height_dp
                .map_or(resolved.min_height_dp, base_or_zero);
            match tap_target {
                Md3MaterialTapTargetSize::Padded => (
                    resolved.min_width_dp.max(density.tap_target_width_dp()),
                    min_height.max(density.tap_target_height_dp()),
                ),
                Md3MaterialTapTargetSize::ShrinkWrap => (resolved.min_width_dp, min_height),
            }
        };
        let mut target_min_width = painted_min_width;
        let mut target_min_height = painted_min_height;
        if let Some(fixed_width) = hints.fixed_width_dp.filter(|value| value.is_finite()) {
            let upper = binding
                .max_width_dp
                .map_or(f32::INFINITY, base_or_zero)
                .max(target_min_width);
            target_min_width = fixed_width.clamp(target_min_width, upper);
        }
        if let Some(fixed_height) = hints.fixed_height_dp.filter(|value| value.is_finite()) {
            let upper = binding
                .max_height_dp
                .map_or(f32::INFINITY, base_or_zero)
                .max(target_min_height);
            target_min_height = fixed_height.clamp(target_min_height, upper);
        }
        if let Ok(mut node) = nodes.get_mut(painted) {
            write_px_extent(&mut node.min_width, target_min_width);
            write_px_extent(&mut node.min_height, target_min_height);
            if hints.fixed_width_dp.is_some() {
                write_px_extent(&mut node.width, target_min_width);
                write_px_extent(&mut node.max_width, target_min_width);
            }
            if hints.fixed_height_dp.is_some() {
                write_px_extent(&mut node.height, target_min_height);
                write_px_extent(&mut node.max_height, target_min_height);
            } else if binding.painted_entity.is_none() && hints.write_explicit_height {
                write_px_extent(&mut node.height, target_min_height);
            }
            let desired_padding = UiRect {
                left: Val::Px(resolved.padding_dp[0]),
                top: Val::Px(resolved.padding_dp[1]),
                right: Val::Px(resolved.padding_dp[2]),
                bottom: Val::Px(resolved.padding_dp[3]),
            };
            if node.padding != desired_padding {
                node.padding = desired_padding;
            }
        }
        if binding.painted_entity.is_some()
            && let Ok(mut outer) = nodes.get_mut(entity)
        {
            let (outer_min_width, outer_min_height) = match hints.cross_axis_floor {
                Some(Md3ThemeGeometryCrossAxis::Horizontal) => (
                    target_min_width,
                    target_min_height.max(resolved.footprint_dp),
                ),
                Some(Md3ThemeGeometryCrossAxis::Vertical) => (
                    target_min_width.max(resolved.footprint_dp),
                    target_min_height,
                ),
                None => (
                    target_min_width.max(resolved.footprint_dp),
                    target_min_height.max(resolved.footprint_dp),
                ),
            };
            write_px_extent(&mut outer.min_width, outer_min_width);
            write_px_extent(&mut outer.min_height, outer_min_height);
        }
        binding.applied_density = effective_density;
        binding.applied_tap_target_size = effective_tap;
        binding.baseline_synced = true;
    }
}
