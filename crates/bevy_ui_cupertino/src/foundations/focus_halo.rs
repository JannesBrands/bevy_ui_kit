//! Cupertino keyboard-only focus halo (`cupertino_focus_halo.dart`).
//!
//! [`CupertinoFocusHalo`] follows Flutter's `FocusHighlightMode.traditional`:
//! the halo is painted only for focus acquired through keyboard traversal,
//! never for a pointer press. The policy lives in
//! [`CupertinoFocusHaloPolicy`]; the paint is a `bevy_ui` `Outline`
//! (width [`CUPERTINO_FOCUS_HALO_WIDTH_DP`], colour from the HSL derivation
//! in [`cupertino_focus_halo_color`]), so the halo neither shifts layout
//! nor overwrites the widget's own border colour. A halo carrier paints
//! while the focused entity is the carrier itself or one of its
//! descendants — Flutter's `hasFocus` semantics
//! (`focus_manager.dart:771-772`), where the ancestor of the primary-focus
//! node counts as focused and the halo wraps its child subtree
//! (`cupertino_focus_halo.dart:117-125`) — so a halo on a broad container
//! (up to the screen root) lights whenever keyboard focus is anywhere
//! inside it; there is no always-on halo at the screen root itself. The
//! default colour basis is the fixed `CupertinoColors::ACTIVE_BLUE`
//! (`cupertino_focus_halo.dart:109-113`), never the theme's
//! `primaryColor`; an entity may override it per widget with
//! [`CupertinoFocusHaloColor`] (the HSL derivation) or
//! [`CupertinoFocusHaloExactColor`] (verbatim `focusColor`).
//!
//! The carrier entity is the widget's *visual part* (switch track,
//! checkbox indicator, radio ring), not the focus-owning root, so
//! the `bevy_ui` outline radius derives from the part's own
//! `BorderRadius` — Flutter's per-widget shapes (track inflated by
//! 1.75 at r=15.5, box inflated by 1, circle at r+1.5). Ring width
//! and band offset are per-carrier via [`CupertinoFocusHaloGeometry`]
//! (defaults: the generic 3.5 dp halo at offset 0, the band Flutter
//! strokes centred on the part edge). Because focus itself stays on
//! the widget root, a part carrier also paints while an *ancestor*
//! holds focus. The rounded-superellipse shape has no `bevy_ui`
//! equivalent and is not supported.

use bevy::app::{App, Plugin, Update};
use bevy::color::{Alpha, Color, Hsla};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::events::PointerPress;
use bevy::ui::{Outline, Val};

use super::colors::{CupertinoColors, CupertinoDynamicColor};
use super::constants::{
    CUPERTINO_FOCUS_COLOR_LIGHTNESS, CUPERTINO_FOCUS_COLOR_OPACITY,
    CUPERTINO_FOCUS_COLOR_SATURATION, CUPERTINO_FOCUS_HALO_WIDTH_DP,
};
use super::theme::CupertinoThemeData;

/// Marker for an entity that paints a keyboard-only focus halo.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct CupertinoFocusHalo;

/// Optional per-widget basis colour for the focus halo.
///
/// Flutter's halo basis is fixed: `_effectiveFocusOutlineColor` always
/// derives from `CupertinoColors.activeBlue`
/// (`cupertino_focus_halo.dart:109-113`), never from the focused
/// widget's own accent or the theme's `primaryColor`. An entity may
/// carry this component next to [`CupertinoFocusHalo`] to supply a
/// different (Bevy-side) basis, e.g. for widget-specific rings;
/// without it the halo derives from the theme-resolved
/// [`CupertinoColors::ACTIVE_BLUE`]. The derivation itself lives in
/// [`cupertino_focus_halo_color`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoFocusHaloColor(pub CupertinoDynamicColor);

/// Optional verbatim focus-halo colour (no HSL derivation).
///
/// Mirrors Flutter's explicit `focusColor` on widgets whose focus
/// outline uses the given colour as-is (`cupertino/button.dart:490-499`:
/// `widget.focusColor ?? HSLColor.fromColor(...)...`): when this
/// component sits next to [`CupertinoFocusHalo`] it wins over
/// [`CupertinoFocusHaloColor`] and the halo paints the theme-resolved
/// colour unchanged, at the standard halo width.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoFocusHaloExactColor(pub CupertinoDynamicColor);

/// Per-carrier halo ring geometry: stroke width and band offset.
///
/// Flutter strokes each widget's focus ring centred on a rect
/// inflated from the visual part (`trackRRect.inflate(1.75)` with a
/// 3.5 stroke in `cupertino/switch.dart:1291-1298`,
/// `outer.inflate(1)` with a 3.5 stroke in
/// `cupertino/checkbox.dart:656-663`, a circle at
/// `_kOuterRadius + _kFocusOutlineStrokeWidth / 2` with a 3.0 stroke
/// in `cupertino/radio.dart:53,600-606`). A `bevy_ui` `Outline`
/// instead paints the band `[offset, offset + width]` *outside* the
/// node edge, so the equivalent offset is `inflate − width / 2`
/// (0.0 for the switch track and the radio ring, −0.75 for the
/// checkbox box); the radius the outline derives from the part's
/// `BorderRadius` then matches Flutter's outer stroke edge
/// box-for-box. Without this component the generic halo geometry
/// (width [`CUPERTINO_FOCUS_HALO_WIDTH_DP`], offset 0.0) applies.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoFocusHaloGeometry {
    /// Ring stroke width in logical pixels.
    pub width_dp: f32,
    /// Distance from the carrier node's edge to the ring band's
    /// inner edge in logical pixels (negative overlaps the part,
    /// as a centre-stroked Flutter ring does).
    pub offset_dp: f32,
}

impl CupertinoFocusHaloGeometry {
    /// Creates a halo geometry from a stroke width and band offset,
    /// both in logical pixels.
    #[must_use]
    pub const fn new(width_dp: f32, offset_dp: f32) -> Self {
        Self {
            width_dp,
            offset_dp,
        }
    }

    /// The ring `(width, offset)` this geometry paints, sanitised:
    /// a non-finite or non-positive width collapses the ring, a
    /// non-finite offset falls back to `0.0`.
    #[must_use]
    pub fn sanitized(&self) -> (f32, f32) {
        let width = if self.width_dp.is_finite() && self.width_dp > 0.0 {
            self.width_dp
        } else {
            0.0
        };
        let offset = if self.offset_dp.is_finite() {
            self.offset_dp
        } else {
            0.0
        };
        (width, offset)
    }
}

/// Derives the focus-halo colour from a resolved basis colour.
///
/// Mirrors Flutter's `_effectiveFocusOutlineColor`
/// (`cupertino_focus_halo.dart:109-113`): take the basis colour at
/// [`CUPERTINO_FOCUS_COLOR_OPACITY`] opacity, then force HSL lightness to
/// [`CUPERTINO_FOCUS_COLOR_LIGHTNESS`] and saturation to
/// [`CUPERTINO_FOCUS_COLOR_SATURATION`], keeping the basis hue and alpha
/// (`constants.dart:40-42`).
#[must_use]
pub fn cupertino_focus_halo_color(base: Color) -> Color {
    let mut hsla = Hsla::from(base.with_alpha(CUPERTINO_FOCUS_COLOR_OPACITY));
    hsla.lightness = CUPERTINO_FOCUS_COLOR_LIGHTNESS;
    hsla.saturation = CUPERTINO_FOCUS_COLOR_SATURATION;
    Color::Hsla(hsla)
}

/// Tracks whether focus was last acquired through a pointer.
///
/// Mirrors Flutter's `FocusHighlightMode`: clicking or touching a control may
/// focus it, but must not paint the focus indicator. Keyboard traversal clears
/// [`Self::pointer_focus`] again (through `InputFocusVisible`), which switches
/// the highlight mode back to traditional keyboard input.
///
/// [`Self::suppressed`] is the persistent counterpart (audit CUP-F06:
/// the sample's "Keyboard focus highlights" switch): while it is set,
/// halos stay suppressed across keyboard traversal — the clear system
/// never clears the transient [`Self::pointer_focus`] either, so a host
/// reading `pointer_focus` while suppressed still sees the suppression.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoFocusHaloPolicy {
    /// `true` after a pointer press until keyboard traversal moves focus.
    pub pointer_focus: bool,
    /// Persistent suppression: halos never paint while set, and
    /// keyboard traversal does not clear [`Self::pointer_focus`]
    /// underneath it. Cleared only by an explicit host write.
    pub suppressed: bool,
}

impl CupertinoFocusHaloPolicy {
    /// Returns `true` while focus indicators should follow keyboard input.
    #[must_use]
    pub const fn keyboard_focus(&self) -> bool {
        !self.pointer_focus && !self.suppressed
    }

    /// Pure policy decision for painting a focus halo.
    ///
    /// The halo is visible only when `focused` is set — the halo entity
    /// itself holds focus or is an ancestor of the focused entity
    /// (Flutter's `hasFocus`, `focus_manager.dart:771-772`) — focus is in
    /// the keyboard-driven highlight mode, neither flag suppresses it,
    /// and `focus_visible` (`InputFocusVisible`) is set.
    #[must_use]
    pub const fn paints_halo(&self, focused: bool, focus_visible: bool) -> bool {
        focused && !self.pointer_focus && !self.suppressed && focus_visible
    }
}

/// Observer: a pointer press hides the keyboard focus indicator.
///
/// The observer is global because clicking anywhere leaves Flutter's
/// traditional highlight mode, including clicks on decorative surfaces that
/// never receive focus themselves.
fn on_cupertino_pointer_press(
    _press: On<PointerPress>,
    mut policy: ResMut<CupertinoFocusHaloPolicy>,
    mut focus_visible: Option<ResMut<InputFocusVisible>>,
) {
    policy.pointer_focus = true;
    if let Some(focus_visible) = focus_visible.as_deref_mut()
        && focus_visible.0
    {
        focus_visible.0 = false;
    }
}

/// Clears the pointer-focus suppression once keyboard traversal shows the
/// focus indicator again.
///
/// A persistent [`CupertinoFocusHaloPolicy::suppressed`]
/// suppression is sticky: keyboard traversal neither paints halos nor
/// clears the transient `pointer_focus` flag underneath it.
pub fn clear_cupertino_pointer_focus_system(
    focus_visible: Option<Res<InputFocusVisible>>,
    mut policy: ResMut<CupertinoFocusHaloPolicy>,
) {
    if policy.pointer_focus && !policy.suppressed && focus_visible.is_some_and(|visible| visible.0)
    {
        policy.pointer_focus = false;
    }
}

/// Paints [`CupertinoFocusHalo`] as a `bevy_ui` [`Outline`].
///
/// While the focused entity ([`InputFocus`]) is the halo entity itself,
/// one of its descendants, or one of its *ancestors* — Flutter's
/// `hasFocus` counts every ancestor of the primary-focus node as
/// focused (`focus_manager.dart:771-772`), and the Flutter halo wraps
/// its child subtree in a `Focus` (`cupertino_focus_halo.dart:117-125`);
/// the ancestor arm covers visual-part carriers (a switch track under
/// its focused root) — focus is keyboard-driven, and
/// `InputFocusVisible` is set, the outline paints in the HSL-derived
/// colour ([`cupertino_focus_halo_color`]) of the entity's
/// [`CupertinoFocusHaloColor`] basis — or the entity's
/// [`CupertinoFocusHaloExactColor`] verbatim, when present (Flutter's
/// explicit `focusColor` wins over the derivation,
/// `cupertino/button.dart:490-499`) — or, by default, the theme-resolved
/// fixed [`CupertinoColors::ACTIVE_BLUE`] basis — Flutter never derives
/// the halo from `primaryColor`, `cupertino_focus_halo.dart:109-113`).
/// Ring width and band offset come from the entity's
/// [`CupertinoFocusHaloGeometry`] when present, else the generic
/// [`CUPERTINO_FOCUS_HALO_WIDTH_DP`] at offset `0.0`; otherwise the
/// width collapses to `0.0` with [`Color::NONE`]. The focused entity's
/// ancestor chain (itself first) is collected once per run over
/// `ChildOf` links for at most `bevy_ui_foundation::MAX_ANCESTOR_WALK`
/// steps, so a corrupted hierarchy cycle stops at the bound; a focused
/// entity that no longer exists in the hierarchy contributes only
/// itself and therefore matches no living halo. Painting through
/// `Outline` is layout-neutral (focus changes never resize the node)
/// and leaves the widget's own `BorderColor`/`BorderRadius` untouched
/// — `bevy_ui` derives the outline radius from the node's
/// `BorderRadius`. The system writes only when a value differs, so
/// idle frames stay change-detection free, and it tolerates entities
/// without an existing [`Outline`] by inserting one.
pub fn sync_cupertino_focus_halo_system(
    theme: Res<CupertinoThemeData>,
    focus: Option<Res<InputFocus>>,
    focus_visible: Option<Res<InputFocusVisible>>,
    policy: Res<CupertinoFocusHaloPolicy>,
    parents: Query<&ChildOf>,
    mut halos: Query<
        (
            Entity,
            Option<&CupertinoFocusHaloColor>,
            Option<&CupertinoFocusHaloExactColor>,
            Option<&CupertinoFocusHaloGeometry>,
            Option<&mut Outline>,
        ),
        With<CupertinoFocusHalo>,
    >,
    mut commands: Commands,
) {
    let focused_entity = focus.as_deref().and_then(InputFocus::get);
    // Self-or-descendant set: the focused entity plus its ancestors,
    // collected once for this run (Flutter `hasFocus`,
    // `focus_manager.dart:771-772`). A stale focused entity that is no
    // longer in the hierarchy contributes only itself, which no living
    // halo entity can equal, so it matches nothing.
    let mut focus_chain: Vec<Entity> = Vec::new();
    if let Some(focused) = focused_entity {
        let mut current = focused;
        for _ in 0..bevy_ui_foundation::MAX_ANCESTOR_WALK {
            focus_chain.push(current);
            match parents.get(current) {
                Ok(parent) => current = parent.parent(),
                Err(_) => break,
            }
        }
    }
    let focus_visible = focus_visible.as_deref().is_none_or(|visible| visible.0);
    for (entity, basis, exact, geometry, outline) in &mut halos {
        // Visual-part carriers sit *below* the focused root, so the
        // ancestor arm (walk the carrier's own chain looking for the
        // focused entity, bounded like the focus-chain walk) lights
        // them too; broad containers keep the descendant arm above.
        let ancestor_focused = focused_entity.is_some_and(|focused| {
            let mut current = entity;
            for _ in 0..bevy_ui_foundation::MAX_ANCESTOR_WALK {
                if let Ok(parent) = parents.get(current) {
                    current = parent.parent();
                    if current == focused {
                        return true;
                    }
                } else {
                    break;
                }
            }
            false
        });
        let visible = policy.paints_halo(
            focus_chain.contains(&entity) || ancestor_focused,
            focus_visible,
        );
        let (halo_width_dp, halo_offset_dp) = geometry.map_or(
            (CUPERTINO_FOCUS_HALO_WIDTH_DP, 0.0),
            CupertinoFocusHaloGeometry::sanitized,
        );
        // Idle gate: an unfocused halo whose outline is already
        // collapsed needs no colour resolution at all.
        if !visible
            && let Some(outline) = outline.as_deref()
            && outline.width == Val::Px(0.0)
            && outline.offset == Val::Px(halo_offset_dp)
            && outline.color == Color::NONE
        {
            continue;
        }
        let expected = if visible {
            // An explicit verbatim colour (Flutter's `focusColor`,
            // `button.dart:490-499`) wins over the HSL derivation.
            exact.map_or_else(
                || {
                    // Flutter's basis is the fixed `activeBlue`
                    // (`cupertino_focus_halo.dart:109-113`), not
                    // `primaryColor`; a per-entity
                    // [`CupertinoFocusHaloColor`] still wins.
                    let base = basis.map_or_else(
                        || theme.resolved_color(&CupertinoColors::ACTIVE_BLUE),
                        |basis| theme.resolved_color(&basis.0),
                    );
                    cupertino_focus_halo_color(base)
                },
                |exact| theme.resolved_color(&exact.0),
            )
        } else {
            Color::NONE
        };
        let expected_width = if visible {
            Val::Px(halo_width_dp)
        } else {
            Val::Px(0.0)
        };
        let expected = Outline::new(expected_width, Val::Px(halo_offset_dp), expected);
        if let Some(mut outline) = outline {
            if *outline != expected {
                *outline = expected;
            }
        } else {
            commands.entity(entity).try_insert(expected);
        }
    }
}

/// Marker resource making [`CupertinoFocusPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoFocusRegistered;

/// Registers the keyboard-only focus halo policy and paint system.
///
/// Initialises `InputFocus` and `InputFocusVisible` when the host has not
/// provided them, so the halo works in fully headless apps. The plugin is
/// idempotent.
#[derive(Default)]
pub struct CupertinoFocusPlugin;

impl Plugin for CupertinoFocusPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<CupertinoFocusRegistered>() {
            return;
        }
        app.init_resource::<CupertinoFocusHaloPolicy>()
            .init_resource::<InputFocus>()
            .init_resource::<InputFocusVisible>()
            .add_observer(on_cupertino_pointer_press)
            .add_systems(
                Update,
                (
                    clear_cupertino_pointer_focus_system,
                    sync_cupertino_focus_halo_system,
                )
                    .chain(),
            )
            .init_resource::<CupertinoFocusRegistered>();
    }
}

#[cfg(test)]
mod tests {
    use bevy::app::App;
    use bevy::color::Color;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
    use bevy::ui::{BorderRadius, Node, Outline, Val};

    use super::{
        CupertinoFocusHalo, CupertinoFocusHaloColor, CupertinoFocusHaloExactColor,
        CupertinoFocusHaloGeometry, CupertinoFocusHaloPolicy, cupertino_focus_halo_color,
    };
    use crate::foundations::colors::{CupertinoBrightness, CupertinoColors};
    use crate::foundations::constants::CUPERTINO_FOCUS_HALO_WIDTH_DP;
    use crate::foundations::theme::{CupertinoThemeData, CupertinoThemePlugin};

    /// Builds an app with the theme/focus plugins and one halo entity.
    fn halo_app(radius: Option<BorderRadius>) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let entity = app
            .world_mut()
            .spawn((
                CupertinoFocusHalo,
                Outline::default(),
                Node {
                    border_radius: radius.unwrap_or_default(),
                    ..Node::default()
                },
            ))
            .id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(entity, FocusCause::Navigated);
        app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
        (app, entity)
    }

    /// Moves keyboard focus to `entity` (the `Navigated` cause, as in
    /// `halo_app`).
    fn focus_entity(app: &mut App, entity: Entity) {
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(entity, FocusCause::Navigated);
    }

    #[must_use]
    fn halo_outline(app: &App, entity: Entity) -> Option<Outline> {
        app.world().get::<Outline>(entity).copied()
    }

    #[must_use]
    fn painted_outline(color: Color) -> Outline {
        Outline::new(Val::Px(CUPERTINO_FOCUS_HALO_WIDTH_DP), Val::Px(0.0), color)
    }

    #[must_use]
    fn collapsed_outline() -> Outline {
        Outline::new(Val::Px(0.0), Val::Px(0.0), Color::NONE)
    }

    #[test]
    fn focus_halo_paints_only_for_keyboard_focus() {
        let keyboard = CupertinoFocusHaloPolicy::default();
        assert!(keyboard.keyboard_focus());
        assert!(keyboard.paints_halo(true, true));
        assert!(!keyboard.paints_halo(false, true));
        assert!(!keyboard.paints_halo(true, false));

        let pointer = CupertinoFocusHaloPolicy {
            pointer_focus: true,
            suppressed: false,
        };
        assert!(!pointer.keyboard_focus());
        assert!(!pointer.paints_halo(true, true));

        // Persistent suppression (CUP-F06): never paints, even with
        // keyboard focus visible and the transient flag cleared.
        let suppressed = CupertinoFocusHaloPolicy {
            pointer_focus: false,
            suppressed: true,
        };
        assert!(!suppressed.keyboard_focus());
        assert!(!suppressed.paints_halo(true, true));
    }

    #[test]
    fn focus_halo_color_matches_the_flutter_hsl_formula() {
        // Flutter `cupertino_focus_halo.dart:109-113`:
        // `HSLColor.fromColor(activeBlue.withOpacity(0.80))` with
        // lightness `kCupertinoFocusColorBrightness` 0.69 and saturation
        // `kCupertinoFocusColorSaturation` 0.835 (`constants.dart:40-42`),
        // keeping hue and alpha. Checked for two basis primaries.
        for base in [Color::srgb_u8(0, 122, 255), Color::srgb_u8(255, 59, 48)] {
            let derived = cupertino_focus_halo_color(base);
            let derived_hsla = bevy::color::Hsla::from(derived);
            let base_hsla = bevy::color::Hsla::from(base);
            assert!(
                (derived_hsla.hue - base_hsla.hue).abs() < 1.0e-3,
                "hue preserved for {base:?}: {derived_hsla:?}"
            );
            assert!((derived_hsla.saturation - 0.835).abs() < 1.0e-6);
            assert!((derived_hsla.lightness - 0.69).abs() < 1.0e-6);
            assert!((derived_hsla.alpha - 0.80).abs() < 1.0e-6);
            assert_ne!(derived, base);
        }
        assert!((CUPERTINO_FOCUS_HALO_WIDTH_DP - 3.5).abs() < 1.0e-6);
    }

    #[test]
    fn focus_halo_system_paints_outline_only_for_keyboard_focus() {
        let (mut app, entity) = halo_app(Some(BorderRadius::all(Val::Px(8.0))));
        app.update();

        // WP-6/C-08: the default basis is the fixed
        // `CupertinoColors.activeBlue` (`cupertino_focus_halo.dart:109-113`),
        // not `primaryColor` (equal only because the default primary is
        // `activeBlue`; the dedicated basis test below separates them).
        let expected = cupertino_focus_halo_color(
            app.world()
                .resource::<CupertinoThemeData>()
                .resolved_color(&CupertinoColors::ACTIVE_BLUE),
        );
        let outline = app.world().get::<Outline>(entity).copied();
        assert_eq!(
            outline,
            Some(Outline::new(
                Val::Px(CUPERTINO_FOCUS_HALO_WIDTH_DP),
                Val::Px(0.0),
                expected,
            ))
        );
        // Radius preserved: the outline derives its radius from the node's
        // own border radius, which the sync never rewrites.
        assert_eq!(
            app.world()
                .get::<Node>(entity)
                .map(|node| node.border_radius),
            Some(BorderRadius::all(Val::Px(8.0)))
        );

        // A pointer press hides the indicator even while the entity keeps focus.
        app.world_mut()
            .resource_mut::<CupertinoFocusHaloPolicy>()
            .pointer_focus = true;
        app.world_mut().resource_mut::<InputFocusVisible>().0 = false;
        app.update();
        assert_eq!(
            app.world().get::<Outline>(entity).copied(),
            Some(Outline::new(Val::Px(0.0), Val::Px(0.0), Color::NONE))
        );
    }

    #[test]
    fn focus_halo_paints_for_focused_descendant_but_not_for_foreign_focus() {
        // Flutter `hasFocus` (`focus_manager.dart:771-772`): an ancestor
        // of the primary-focus node counts as focused, so the halo
        // wrapping a subtree (`cupertino_focus_halo.dart:117-125`)
        // paints when any descendant holds keyboard focus.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let container = app
            .world_mut()
            .spawn((CupertinoFocusHalo, Outline::default()))
            .id();
        let child = app.world_mut().spawn(ChildOf(container)).id();
        let grandchild = app.world_mut().spawn(ChildOf(child)).id();
        let foreign = app.world_mut().spawn(Node::default()).id();
        app.world_mut().resource_mut::<InputFocusVisible>().0 = true;

        let expected = painted_outline(cupertino_focus_halo_color(
            app.world()
                .resource::<CupertinoThemeData>()
                .resolved_color(&CupertinoColors::ACTIVE_BLUE),
        ));

        // Grandchild focus lights the container halo.
        focus_entity(&mut app, grandchild);
        app.update();
        assert_eq!(halo_outline(&app, container), Some(expected));

        // Direct-child focus lights it too.
        focus_entity(&mut app, child);
        app.update();
        assert_eq!(halo_outline(&app, container), Some(expected));

        // Focus outside the subtree collapses it again.
        focus_entity(&mut app, foreign);
        app.update();
        assert_eq!(halo_outline(&app, container), Some(collapsed_outline()));

        // Pointer suppression still wins on the descendant path.
        focus_entity(&mut app, grandchild);
        app.world_mut()
            .resource_mut::<CupertinoFocusHaloPolicy>()
            .pointer_focus = true;
        app.world_mut().resource_mut::<InputFocusVisible>().0 = false;
        app.update();
        assert_eq!(halo_outline(&app, container), Some(collapsed_outline()));
    }

    #[test]
    fn focus_halo_stops_the_ancestor_walk_at_the_foundation_bound() {
        // The descendant walk is capped at
        // `bevy_ui_foundation::MAX_ANCESTOR_WALK` steps like every
        // foundation ancestor walk, so a focused descendant deeper than
        // the bound does not light a halo above it (and a corrupted
        // hierarchy cycle terminates instead of looping).
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let container = app
            .world_mut()
            .spawn((CupertinoFocusHalo, Outline::default()))
            .id();
        let mut parent = container;
        for _ in 0..(bevy_ui_foundation::MAX_ANCESTOR_WALK + 16) {
            parent = app.world_mut().spawn(ChildOf(parent)).id();
        }
        app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
        focus_entity(&mut app, parent);
        app.update();
        assert_eq!(halo_outline(&app, container), Some(collapsed_outline()));
    }

    #[test]
    fn focus_halo_ignores_a_focused_entity_that_no_longer_exists() {
        let (mut app, entity) = halo_app(None);
        let stale = app.world_mut().spawn(Node::default()).id();
        focus_entity(&mut app, stale);
        let _ = app.world_mut().despawn(stale);
        app.update();
        assert_eq!(halo_outline(&app, entity), Some(collapsed_outline()));
    }

    #[test]
    fn focus_halo_default_basis_is_active_blue_not_primary_color() {
        // Flutter derives the halo from the fixed `activeBlue`
        // (`cupertino_focus_halo.dart:109-113`:
        // `HSLColor.fromColor(CupertinoColors.activeBlue.withOpacity(0.80))`
        // at lightness 0.69 / saturation 0.835), in light and dark
        // appearance alike — a custom `primaryColor` must not recolour it.
        let (mut app, entity) = halo_app(None);
        {
            let mut theme = app.world_mut().resource_mut::<CupertinoThemeData>();
            theme.primary_color = CupertinoColors::SYSTEM_RED;
            theme.brightness = Some(CupertinoBrightness::Light);
        }
        app.update();
        {
            let theme = app.world().resource::<CupertinoThemeData>();
            let expected_blue =
                cupertino_focus_halo_color(theme.resolved_color(&CupertinoColors::ACTIVE_BLUE));
            let primary_derived = cupertino_focus_halo_color(theme.resolved_primary_color());
            assert_ne!(expected_blue, primary_derived);
            assert_eq!(
                halo_outline(&app, entity),
                Some(painted_outline(expected_blue))
            );
        }

        // Dark appearance: still the (dark) `activeBlue` quadrant.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .brightness = Some(CupertinoBrightness::Dark);
        app.update();
        let theme = app.world().resource::<CupertinoThemeData>();
        let expected_dark_blue =
            cupertino_focus_halo_color(theme.resolved_color(&CupertinoColors::ACTIVE_BLUE));
        let dark_primary_derived = cupertino_focus_halo_color(theme.resolved_primary_color());
        assert_ne!(expected_dark_blue, dark_primary_derived);
        assert_eq!(
            halo_outline(&app, entity),
            Some(painted_outline(expected_dark_blue))
        );
    }

    #[test]
    fn focus_halo_color_component_overrides_the_active_blue_basis() {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let entity = app
            .world_mut()
            .spawn((
                CupertinoFocusHalo,
                CupertinoFocusHaloColor(CupertinoColors::SYSTEM_RED),
                Outline::default(),
            ))
            .id();
        // A custom primary (green) must not win over the explicit basis.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .primary_color = CupertinoColors::SYSTEM_GREEN;
        app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
        focus_entity(&mut app, entity);
        app.update();

        let theme = app.world().resource::<CupertinoThemeData>();
        let expected =
            cupertino_focus_halo_color(theme.resolved_color(&CupertinoColors::SYSTEM_RED));
        assert_ne!(
            expected,
            cupertino_focus_halo_color(theme.resolved_color(&CupertinoColors::ACTIVE_BLUE))
        );
        assert_ne!(
            expected,
            cupertino_focus_halo_color(theme.resolved_color(&CupertinoColors::SYSTEM_GREEN))
        );
        assert_eq!(halo_outline(&app, entity), Some(painted_outline(expected)));
    }

    #[test]
    fn focus_halo_exact_color_paints_verbatim_without_hsl_derivation() {
        // Flutter's explicit `focusColor` is used as-is
        // (`cupertino/button.dart:490-491`); only the default outline
        // colour is HSL-derived from the background/`activeBlue`.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let entity = app
            .world_mut()
            .spawn((
                CupertinoFocusHalo,
                CupertinoFocusHaloExactColor(CupertinoColors::SYSTEM_RED),
                // A basis next to the exact colour must lose.
                CupertinoFocusHaloColor(CupertinoColors::SYSTEM_GREEN),
                Outline::default(),
            ))
            .id();
        app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
        focus_entity(&mut app, entity);
        app.update();

        let theme = app.world().resource::<CupertinoThemeData>();
        let verbatim = theme.resolved_color(&CupertinoColors::SYSTEM_RED);
        let derived = cupertino_focus_halo_color(verbatim);
        assert_ne!(verbatim, derived);
        assert_eq!(
            halo_outline(&app, entity),
            Some(painted_outline(verbatim)),
            "explicit focus colour paints verbatim at halo width"
        );
    }

    #[test]
    fn focus_halo_geometry_paints_the_per_widget_band() {
        // CUP-21: Flutter strokes the switch ring centred on the
        // track inflated by 1.75 (`switch.dart:1291-1298`) — a 3.5
        // band starting at the part edge; the checkbox ring is
        // centred on the box inflated by 1 (`checkbox.dart:656-663`)
        // — band [-0.75, 2.75]; the radio ring is 3.0 wide centred
        // at r+1.5 (`radio.dart:53,600-606`) — band [0, 3.0]. The
        // geometry component carries exactly those (width, offset)
        // pairs onto the visual-part carrier.
        let cases = [
            (CupertinoFocusHaloGeometry::new(3.5, 0.0), 3.5_f32, 0.0_f32),
            (
                CupertinoFocusHaloGeometry::new(3.5, -0.75),
                3.5_f32,
                -0.75_f32,
            ),
            (CupertinoFocusHaloGeometry::new(3.0, 0.0), 3.0_f32, 0.0_f32),
        ];
        for (geometry, expected_width, expected_offset) in cases {
            let mut app = App::new();
            app.add_plugins(CupertinoThemePlugin);
            let entity = app
                .world_mut()
                .spawn((CupertinoFocusHalo, geometry, Outline::default()))
                .id();
            app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
            focus_entity(&mut app, entity);
            app.update();
            let outline = halo_outline(&app, entity);
            assert_eq!(
                outline.map(|outline| (outline.width, outline.offset)),
                Some((Val::Px(expected_width), Val::Px(expected_offset)))
            );

            // Unfocused: still the geometry offset, width collapsed.
            app.world_mut()
                .resource_mut::<CupertinoFocusHaloPolicy>()
                .pointer_focus = true;
            app.world_mut().resource_mut::<InputFocusVisible>().0 = false;
            app.update();
            assert_eq!(
                halo_outline(&app, entity),
                Some(Outline::new(
                    Val::Px(0.0),
                    Val::Px(expected_offset),
                    Color::NONE,
                ))
            );
        }
    }

    #[test]
    fn focus_halo_paints_a_part_carrier_under_the_focused_root() {
        // CUP-21: the halo carrier is the visual part (switch track,
        // checkbox indicator, radio ring) while focus stays on the
        // widget root — the ancestor arm paints the part. A carrier
        // under a *different* root stays dark.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let root = app.world_mut().spawn(Node::default()).id();
        let part = app
            .world_mut()
            .spawn((
                CupertinoFocusHalo,
                CupertinoFocusHaloGeometry::new(3.5, -0.75),
                Outline::default(),
                ChildOf(root),
            ))
            .id();
        let other_root = app.world_mut().spawn(Node::default()).id();
        let other_part = app
            .world_mut()
            .spawn((CupertinoFocusHalo, Outline::default(), ChildOf(other_root)))
            .id();
        app.world_mut().resource_mut::<InputFocusVisible>().0 = true;

        focus_entity(&mut app, root);
        app.update();
        let outline = halo_outline(&app, part);
        assert_eq!(
            outline.map(|outline| (outline.width, outline.offset)),
            Some((Val::Px(3.5), Val::Px(-0.75)))
        );
        assert_eq!(halo_outline(&app, other_part), Some(collapsed_outline()));

        // Focus moving to the foreign root flips both carriers.
        focus_entity(&mut app, other_root);
        app.update();
        assert_eq!(
            halo_outline(&app, part),
            Some(Outline::new(Val::Px(0.0), Val::Px(-0.75), Color::NONE))
        );
        assert_eq!(
            halo_outline(&app, other_part).map(|outline| outline.width),
            Some(Val::Px(CUPERTINO_FOCUS_HALO_WIDTH_DP))
        );
    }

    #[test]
    fn focus_halo_system_inserts_a_missing_outline() {
        let mut app = App::new();
        // The theme plugin (which also installs the focus plugin) supplies
        // the `CupertinoThemeData` the paint system reads.
        app.add_plugins(CupertinoThemePlugin);
        let entity = app.world_mut().spawn(CupertinoFocusHalo).id();
        app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
        app.update();
        // Unfocused: the inserted outline is collapsed, not absent.
        assert_eq!(
            app.world().get::<Outline>(entity).copied(),
            Some(Outline::new(Val::Px(0.0), Val::Px(0.0), Color::NONE))
        );
    }
}
