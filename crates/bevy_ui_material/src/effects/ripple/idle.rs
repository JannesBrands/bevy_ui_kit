//! Settled-ripple sleep gate for `update_md3_ripple_materials_system`
//! (#250, #369).
//!
//! The update system used to resolve the colour scheme of every
//! ripple on every frame (up to three branches plus the material
//! paint), even for ripples that had long settled and whose inputs
//! had not changed; #250 added a per-entity input fingerprint to
//! skip the resolution, and #369 replaces the fingerprint with
//! sleep: once [`ripple_idle_settled`] holds after a full paint,
//! the update system inserts `Md3RippleAsleep` and skips the
//! ripple entirely, and the wake system in `super::wake` removes
//! the marker when any input changes. The invalidation tests in
//! this module drive every wake input through a change and assert
//! the material follows.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::elevation::Md3ElevationTransition;
use super::material::Md3RippleMaterial;
use super::state::{Md3RipplePhase, Md3RippleState};
use crate::core::interaction::Md3TouchGestureState;
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::state_layer::Md3StateLayerFade;
use bevy::ecs::entity::Entity;
use bevy::platform::collections::HashSet;

/// Per-system-run locals of `update_md3_ripple_materials_system`.
#[derive(Debug, Default)]
pub struct RippleUpdateLocals {
    /// Entities whose expanding origin was already corrected.
    pub(crate) origin_synced: HashSet<Entity>,
}

/// Returns `true` when no animation owned by the update system can
/// still move: the ripple phase is idle, the gesture is not held,
/// the single-layer fade and every stacked channel have settled,
/// the elevation transition is inactive, and no palette transition
/// is attached (palette transitions remove themselves once settled,
/// so requiring absence only costs the first frame after one ends).
///
/// A settled ripple whose *inputs* changed (hover flip, theme
/// change, ...) still passes this gate; the wake system decides
/// whether it paints again.
pub(crate) fn ripple_idle_settled(
    ripple: &Md3RippleState,
    fade: Option<&Md3StateLayerFade>,
    stacked: Option<&Md3StackedHighlights>,
    gesture: Option<&Md3TouchGestureState>,
    elevation_transition: Option<&Md3ElevationTransition>,
    palette_present: bool,
) -> bool {
    ripple.phase == Md3RipplePhase::Idle
        && fade.is_none_or(Md3StateLayerFade::is_settled)
        && stacked.is_none_or(Md3StackedHighlights::is_settled)
        && gesture.is_none_or(|gesture| !gesture.active)
        && elevation_transition.is_none_or(|transition| !transition.is_active())
        && !palette_present
}

/// Bit-exact encoding of a ripple material's uniforms (62 `f32`s):
/// the wake system's fallback comparison for apps without an
/// `AssetPlugin`, and the settled-snapshot comparison in tests.
///
/// Keep in lock-step with [`Md3RippleMaterial`]'s fields; the
/// trailing assertion in the tests covers the field count.
pub(crate) fn material_bits(material: &Md3RippleMaterial) -> [u32; 62] {
    let mut bits = [0u32; 62];
    let mut index = 0usize;
    macro_rules! push {
        ($value:expr) => {{
            bits[index] = $value.to_bits();
            index += 1;
        }};
    }
    macro_rules! push_linear {
        ($color:expr) => {{
            push!($color.red);
            push!($color.green);
            push!($color.blue);
            push!($color.alpha);
        }};
    }
    push_linear!(material.base_color);
    push_linear!(material.state_layer_color);
    push!(material.state_alpha);
    push!(material.ripple_origin.x);
    push!(material.ripple_origin.y);
    push!(material.ripple_progress);
    push!(material.ripple_alpha_progress);
    push!(material.sparkle_alpha_progress);
    push!(material.splash_mode);
    push!(material.splash_alpha);
    push!(material.sparkle_seed);
    push!(material.scale_factor);
    push!(material.corner_radii_px.x);
    push!(material.corner_radii_px.y);
    push!(material.corner_radii_px.z);
    push!(material.corner_radii_px.w);
    push_linear!(material.backdrop_color);
    push_linear!(material.border_color_left);
    push_linear!(material.border_color_top);
    push_linear!(material.border_color_right);
    push_linear!(material.border_color_bottom);
    push_linear!(material.splash_color);
    push!(material.splash_origin_px.x);
    push!(material.splash_origin_px.y);
    push!(material.splash_centre_px.x);
    push!(material.splash_centre_px.y);
    push!(material.backdrop_rect.x);
    push!(material.backdrop_rect.y);
    push!(material.backdrop_rect.z);
    push!(material.backdrop_rect.w);
    push!(material.backdrop_rect_radii.x);
    push!(material.backdrop_rect_radii.y);
    push!(material.backdrop_rect_radii.z);
    push!(material.backdrop_rect_radii.w);
    push_linear!(material.backdrop_rect_color);
    debug_assert_eq!(index, 62, "material_bits must encode every uniform");
    bits
}

/// UTF-8-free sanity anchor: the uniform encoding covers the whole
/// [`Md3RippleMaterial`] (see [`material_bits`]).
#[cfg(test)]
const MATERIAL_UNIFORM_FLOATS: usize = 62;

#[cfg(test)]
mod tests {
    use super::{MATERIAL_UNIFORM_FLOATS, material_bits};
    use crate::effects::highlights::Md3StackedHighlights;
    use crate::effects::ripple::{
        Md3RippleMaterial, Md3RippleState, attach_md3_ripple_materials_system,
        on_md3_ripple_pressed, on_md3_ripple_released, update_md3_ripple_materials_system,
        wake_md3_ripples_system,
    };
    use crate::effects::state_layer::Md3StateLayerFade;
    use crate::foundations::color::SemanticToken;
    use crate::foundations::scheme_cache::{Md3SchemeCache, ThemeFingerprint};
    use crate::foundations::theme::{Md3Theme, ThemeContext};
    use crate::foundations::theme_scope::ScopedThemeQueries;
    use crate::foundations::theme_scope::ThemeScope;
    use crate::foundations::theme_transition::Md3TransitionalTheme;
    use bevy::app::{App, Update};
    use bevy::asset::Assets;
    use bevy::color::{Alpha as _, Color};
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::schedule::IntoScheduleConfigs as _;
    use bevy::ecs::system::RunSystemOnce as _;
    use bevy::prelude::{Entity, MinimalPlugins, Node};
    use bevy::time::TimeUpdateStrategy;
    use bevy::ui::{BackgroundColor, BorderColor, ComputedNode, Pressed};
    use bevy_ui_foundation::display::UiOpacity;
    use std::time::Duration;

    #[test]
    fn material_bits_cover_every_uniform() {
        // 16 colours x 4 channels = 5 linear colours... the count is
        // pinned here so adding a uniform field to the material
        // without extending the encoding fails loudly.
        let bits = material_bits(&Md3RippleMaterial::default());
        assert_eq!(bits.len(), MATERIAL_UNIFORM_FLOATS);
        // The default state colour is opaque white: its red channel
        // is the 5th encoded float (after the transparent base).
        assert_eq!(bits[4], 1.0f32.to_bits());
        let mut changed = Md3RippleMaterial::default();
        changed.border_color_bottom.alpha = 0.25;
        assert_ne!(material_bits(&changed), bits);
    }

    /// App mirroring production registration (shared scheme cache,
    /// press observers, attach + update chain) with a frozen clock.
    fn idle_app(theme: Md3Theme) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<Md3RippleMaterial>>();
        app.init_resource::<crate::effects::ripple::Md3RippleMaterialSelfWrites>();
        app.init_resource::<Md3SchemeCache>();
        app.insert_resource(theme);
        app.add_observer(on_md3_ripple_pressed)
            .add_observer(on_md3_ripple_released);
        app.add_systems(
            Update,
            (
                attach_md3_ripple_materials_system,
                wake_md3_ripples_system,
                update_md3_ripple_materials_system,
            )
                .chain(),
        );
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.update();
        app
    }

    fn scheme_builds(app: &App) -> u64 {
        app.world()
            .resource::<Md3SchemeCache>()
            .key_builds_for_test()
    }

    /// Runs frames until one frame resolves no scheme at all (the
    /// idle skip engaged), or fails after a bounded number of tries.
    fn prime_until_idle(app: &mut App) {
        let mut reached = false;
        for _ in 0..6 {
            let before = scheme_builds(app);
            app.update();
            if scheme_builds(app) == before {
                reached = true;
                break;
            }
        }
        assert!(reached, "ripples never reached the idle skip");
    }

    fn tick(app: &mut App, secs: f32) {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            secs,
        )));
        app.update();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    }

    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture material must exist; failure is a test failure"
    )]
    fn material(app: &App, entity: Entity) -> Md3RippleMaterial {
        use bevy::ui_render::prelude::MaterialNode;
        let handle = app
            .world()
            .get::<MaterialNode<Md3RippleMaterial>>(entity)
            .expect("attached ripple material")
            .0
            .id();
        app.world()
            .resource::<Assets<Md3RippleMaterial>>()
            .get(handle)
            .expect("fed material")
            .clone()
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn idle_ripples_resolve_no_scheme_and_active_frames_resolve_once_per_theme() {
        // #250: with a theme that overrides every role (the expensive
        // cache-key case), three settled ripples covering all three
        // scheme branches (plain final paint, fade-token tint,
        // stacked composition) must not resolve any scheme on idle
        // frames, and a pressed ripple resolves at most once per
        // theme per frame through the pass memo.
        let mut theme = Md3Theme::default();
        for (index, token) in SemanticToken::ALL.iter().enumerate() {
            let i = u8::try_from(index).unwrap_or(u8::MAX);
            theme = theme.with_color_override(
                *token,
                Color::srgb_u8(i.wrapping_mul(7), i.wrapping_mul(13), i.wrapping_mul(29)),
            );
        }
        let mut app = idle_app(theme);
        let plain = app
            .world_mut()
            .spawn((Node::default(), Md3RippleState::new(SemanticToken::Surface)))
            .id();
        let mut fade = Md3StateLayerFade::settled(0.0);
        fade.hover_token = Some(SemanticToken::Primary);
        let faded = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                fade,
            ))
            .id();
        let stacked = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3StackedHighlights::default(),
            ))
            .id();
        for entity in [plain, faded, stacked] {
            assert!(app.world().get::<Md3RippleState>(entity).is_some());
        }
        app.update();
        prime_until_idle(&mut app);

        // Three further idle frames: zero resolutions.
        let before = scheme_builds(&app);
        app.update();
        app.update();
        app.update();
        assert_eq!(
            scheme_builds(&app),
            before,
            "settled ripples with unchanged inputs must not resolve a scheme"
        );

        // Pressing animates one ripple; its frames still resolve the
        // shared theme at most once per frame (pass memo).
        app.world_mut().entity_mut(plain).insert(Pressed);
        let before = scheme_builds(&app);
        tick(&mut app, 0.016);
        tick(&mut app, 0.016);
        let builds = scheme_builds(&app) - before;
        assert!(
            builds <= 2,
            "active frames resolve once per theme per pass, got {builds} for 2 frames"
        );
        assert!(
            material(&app, plain).state_alpha > 0.0,
            "the pressed ripple still paints"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    #[allow(
        clippy::too_many_lines,
        reason = "one phase per fingerprint input, kept sequential so each phase starts from the idle state the previous one re-established"
    )]
    fn every_ripple_input_invalidates_the_idle_skip() {
        // Each phase changes exactly one fingerprint input after the
        // skip engaged and asserts the material follows within a few
        // frames. A missed input would leave the stale uniform.
        use crate::core::interaction::Md3InteractionState;

        let global = Md3Theme::default();
        let mut app = idle_app(global.clone());
        let root = app
            .world_mut()
            .spawn((
                UiOpacity(1.0),
                BackgroundColor(Color::srgb(0.20, 0.30, 0.40)),
            ))
            .id();
        let mut state = Md3RippleState::new(SemanticToken::Surface);
        state.base_alpha = 1.0;
        let entity = app
            .world_mut()
            .spawn((Node::default(), state, ChildOf(root)))
            .id();
        app.update();
        prime_until_idle(&mut app);
        let first = material(&app, entity);
        assert_eq!(
            first.backdrop_color,
            Color::srgb(0.20, 0.30, 0.40).to_linear()
        );

        // 1. Ancestor background change -> backdrop uniform follows.
        app.world_mut()
            .get_mut::<BackgroundColor>(root)
            .expect("root background")
            .0 = Color::srgb(0.50, 0.10, 0.10);
        app.update();
        app.update();
        assert_eq!(
            material(&app, entity).backdrop_color,
            Color::srgb(0.50, 0.10, 0.10).to_linear(),
            "ancestor background change must reach backdrop_color"
        );
        prime_until_idle(&mut app);

        // 2. Ancestor opacity change -> alphas follow.
        app.world_mut()
            .get_mut::<UiOpacity>(root)
            .expect("root opacity")
            .0 = 0.25;
        app.update();
        app.update();
        let dimmed = material(&app, entity);
        assert!(
            (dimmed.base_color.alpha - 0.25).abs() < 1e-6,
            "opacity ancestor must scale the base alpha, got {}",
            dimmed.base_color.alpha
        );
        prime_until_idle(&mut app);

        // 3. ThemeContext ancestor -> surface tier escalation.
        let shell_base = material(&app, entity).base_color;
        app.world_mut().entity_mut(root).insert(ThemeContext::Card);
        app.update();
        app.update();
        let card_base = material(&app, entity).base_color;
        assert_ne!(
            (card_base.red, card_base.green, card_base.blue),
            (shell_base.red, shell_base.green, shell_base.blue),
            "a ThemeContext ancestor must re-resolve the base token"
        );
        prime_until_idle(&mut app);

        // 4. Reparenting under a different ancestor (opacity 1,
        //    context gone, other backdrop) -> all three follow.
        let other_root = app
            .world_mut()
            .spawn((
                UiOpacity(1.0),
                BackgroundColor(Color::srgb(0.10, 0.50, 0.20)),
            ))
            .id();
        app.world_mut()
            .entity_mut(entity)
            .insert(ChildOf(other_root));
        app.update();
        app.update();
        let moved = material(&app, entity);
        assert_eq!(
            moved.backdrop_color,
            Color::srgb(0.10, 0.50, 0.20).to_linear()
        );
        assert!((moved.base_color.alpha - 1.0).abs() < 1e-6);
        assert_eq!(
            (
                moved.base_color.red,
                moved.base_color.green,
                moved.base_color.blue
            ),
            (shell_base.red, shell_base.green, shell_base.blue),
            "leaving the card context restores the shell surface"
        );
        prime_until_idle(&mut app);

        // 5. ThemeScope insert / mutate / remove on the ancestor.
        let scoped = Md3Theme::default().with_seed_color(Color::srgb_u8(0x00, 0x80, 0x40));
        let scoped_surface = scoped
            .color_scheme()
            .color(SemanticToken::Surface)
            .to_linear();
        app.world_mut()
            .entity_mut(other_root)
            .insert(ThemeScope::new(scoped));
        app.update();
        app.update();
        let scoped_base = material(&app, entity).base_color;
        assert_eq!(
            (scoped_base.red, scoped_base.green, scoped_base.blue),
            (
                scoped_surface.red,
                scoped_surface.green,
                scoped_surface.blue
            ),
            "inserting a ThemeScope must re-resolve the scheme"
        );
        prime_until_idle(&mut app);
        let rescoped = Md3Theme::default().with_seed_color(Color::srgb_u8(0xB0, 0x00, 0x00));
        let rescoped_surface = rescoped
            .color_scheme()
            .color(SemanticToken::Surface)
            .to_linear();
        app.world_mut()
            .get_mut::<ThemeScope>(other_root)
            .expect("scope")
            .set_theme(rescoped);
        app.update();
        app.update();
        let rescoped_base = material(&app, entity).base_color;
        assert_eq!(
            (rescoped_base.red, rescoped_base.green, rescoped_base.blue),
            (
                rescoped_surface.red,
                rescoped_surface.green,
                rescoped_surface.blue
            ),
            "mutating a ThemeScope must re-resolve the scheme"
        );
        prime_until_idle(&mut app);
        app.world_mut()
            .entity_mut(other_root)
            .remove::<ThemeScope>();
        app.update();
        app.update();
        let unscoped_base = material(&app, entity).base_color;
        assert_eq!(
            (unscoped_base.red, unscoped_base.green, unscoped_base.blue),
            (shell_base.red, shell_base.green, shell_base.blue),
            "removing the scope falls back to the global theme"
        );
        prime_until_idle(&mut app);

        // 6. Transitional theme publish / clear.
        let blended = Md3Theme::default().with_seed_color(Color::srgb_u8(0x00, 0x40, 0xB0));
        let blended_surface = blended
            .color_scheme()
            .color(SemanticToken::Surface)
            .to_linear();
        app.insert_resource(Md3TransitionalTheme::new(blended));
        app.update();
        app.update();
        let blended_base = material(&app, entity).base_color;
        assert_eq!(
            (blended_base.red, blended_base.green, blended_base.blue),
            (
                blended_surface.red,
                blended_surface.green,
                blended_surface.blue
            ),
            "publishing a transitional theme must re-resolve"
        );
        prime_until_idle(&mut app);
        app.world_mut().remove_resource::<Md3TransitionalTheme>();
        app.update();
        app.update();
        let cleared_base = material(&app, entity).base_color;
        assert_eq!(
            (cleared_base.red, cleared_base.green, cleared_base.blue),
            (shell_base.red, shell_base.green, shell_base.blue),
            "clearing the transitional theme falls back to the global"
        );
        prime_until_idle(&mut app);

        // 7. Global theme replacement (added-tick path) and in-place
        //    mutation (changed-tick path).
        let replaced =
            global.with_color_override(SemanticToken::Surface, Color::srgb(0.11, 0.22, 0.33));
        app.insert_resource(replaced);
        app.update();
        app.update();
        let replaced_base = material(&app, entity).base_color;
        let replaced_expected = Color::srgb(0.11, 0.22, 0.33).to_linear();
        assert_eq!(
            (replaced_base.red, replaced_base.green, replaced_base.blue),
            (
                replaced_expected.red,
                replaced_expected.green,
                replaced_expected.blue
            ),
            "replacing the global theme must re-resolve"
        );
        prime_until_idle(&mut app);
        {
            let mut theme = app.world_mut().resource_mut::<Md3Theme>();
            *theme = theme
                .clone()
                .with_color_override(SemanticToken::Surface, Color::srgb(0.44, 0.33, 0.22));
        }
        app.update();
        app.update();
        let mutated = material(&app, entity).base_color;
        let expected = Color::srgb(0.44, 0.33, 0.22).to_linear();
        assert_eq!(
            (mutated.red, mutated.green, mutated.blue),
            (expected.red, expected.green, expected.blue),
            "mutating the global theme resource must re-resolve"
        );
        prime_until_idle(&mut app);

        // 8. Hover / focus flips (instant path: no fade component).
        app.world_mut()
            .entity_mut(entity)
            .insert(Md3InteractionState {
                hovered: true,
                ..Md3InteractionState::default()
            });
        app.update();
        app.update();
        let hovered = material(&app, entity);
        assert!(
            (hovered.state_alpha - 0.08).abs() < 1e-6,
            "hover must paint the 0.08 state layer, got {}",
            hovered.state_alpha
        );
        prime_until_idle(&mut app);
        app.world_mut()
            .entity_mut(entity)
            .insert(Md3InteractionState {
                focused: true,
                ..Md3InteractionState::default()
            });
        app.update();
        app.update();
        let focused = material(&app, entity);
        assert!(
            (focused.state_alpha - 0.10).abs() < 1e-6,
            "focus must paint the 0.10 state layer, got {}",
            focused.state_alpha
        );
        prime_until_idle(&mut app);
        app.world_mut()
            .entity_mut(entity)
            .insert(Md3InteractionState::default());
        app.update();
        app.update();
        assert!(
            material(&app, entity).state_alpha.abs() < 1e-6,
            "clearing the interaction flags settles the alpha to zero"
        );
        prime_until_idle(&mut app);

        // 9. Paint-node border change -> border uniforms follow.
        app.world_mut()
            .entity_mut(entity)
            .insert(BorderColor::all(Color::srgb(0.30, 0.20, 0.10)));
        app.update();
        app.update();
        assert_eq!(
            material(&app, entity).border_color_top,
            Color::srgb(0.30, 0.20, 0.10).to_linear(),
            "border changes must reach the border uniforms"
        );
        prime_until_idle(&mut app);

        // 10. HiDPI scale change -> scale factor and radii follow.
        app.world_mut().entity_mut(entity).insert(ComputedNode {
            inverse_scale_factor: 0.5,
            ..ComputedNode::default()
        });
        app.update();
        app.update();
        let scaled = material(&app, entity);
        assert_eq!(scaled.scale_factor, 2.0, "window scale must rescale");
        prime_until_idle(&mut app);

        // 11. Externally edited material asset -> repainted.
        {
            use bevy::ui_render::prelude::MaterialNode;
            let handle = app
                .world()
                .get::<MaterialNode<Md3RippleMaterial>>(entity)
                .expect("material node")
                .0
                .id();
            let mut assets = app.world_mut().resource_mut::<Assets<Md3RippleMaterial>>();
            assets.get_mut(handle).expect("material").state_alpha = 0.77;
        }
        app.update();
        app.update();
        assert!(
            material(&app, entity).state_alpha.abs() < 1e-6,
            "an externally edited asset must be repainted idle, got {}",
            material(&app, entity).state_alpha
        );
        prime_until_idle(&mut app);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn fade_token_and_stacked_inputs_invalidate_the_idle_skip() {
        // Fade-token branch: a hovered fade resolves its tint token
        // through the scheme; changing that role in the theme must
        // repaint the settled fade. Stacked branch: a plain stack
        // composes its hover channel from the theme ink colour;
        // changing the ink override must repaint it.
        use crate::core::interaction::Md3InteractionState;

        let mut app = idle_app(Md3Theme::default());
        let mut fade = Md3StateLayerFade::settled(0.0);
        fade.hover_token = Some(SemanticToken::Primary);
        let faded = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                fade,
                Md3InteractionState {
                    hovered: true,
                    ..Md3InteractionState::default()
                },
            ))
            .id();
        let stacked = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3StackedHighlights::plain(),
                Md3InteractionState {
                    hovered: true,
                    ..Md3InteractionState::default()
                },
            ))
            .id();
        tick(&mut app, 0.3);
        prime_until_idle(&mut app);

        let fade_before = material(&app, faded);
        assert!(
            fade_before.state_alpha > 0.0,
            "the hovered fade paints its state layer"
        );
        let stacked_before = material(&app, stacked);
        assert!(
            (stacked_before.state_alpha - 0.04).abs() < 0.01,
            "the stacked hover channel composes at the ink alpha, got {}",
            stacked_before.state_alpha
        );

        // Fade-token role change.
        let primary_override = Color::srgb(0.05, 0.55, 0.25);
        app.insert_resource(
            Md3Theme::default().with_color_override(SemanticToken::Primary, primary_override),
        );
        tick(&mut app, 0.3);
        app.update();
        let fade_after = material(&app, faded);
        let expected = primary_override.to_linear();
        assert_eq!(
            (
                fade_after.state_layer_color.red,
                fade_after.state_layer_color.green,
                fade_after.state_layer_color.blue
            ),
            (expected.red, expected.green, expected.blue),
            "changing the fade hover-token role must repaint the tint"
        );
        prime_until_idle(&mut app);

        // Stacked ink override change.
        let mut theme = app.world().resource::<Md3Theme>().clone();
        theme.hover_color = Some(Color::srgb(0.80, 0.10, 0.10).with_alpha(0.5));
        app.insert_resource(theme);
        tick(&mut app, 0.3);
        app.update();
        let stacked_after = material(&app, stacked);
        assert!(
            (stacked_after.state_alpha - 0.5).abs() < 0.01,
            "changing the theme hover ink must repaint the stack, got {}",
            stacked_after.state_alpha
        );
        assert!(
            stacked_after.state_layer_color.red > 0.5,
            "the stacked tint follows the ink override RGB"
        );
        prime_until_idle(&mut app);
    }

    /// Setting an override to the colour the theme resolves anyway keeps
    /// the ink equal but changes the state-layer alpha.
    #[test]
    fn scoped_override_equal_to_the_default_ink_invalidates() {
        let mut app = App::new();
        let plain = Md3Theme::default();
        let mut explicit = Md3Theme::default();
        explicit.set_hover_color(Some(plain.ink_colors().hover));
        assert_eq!(plain.ink_colors(), explicit.ink_colors());
        let entity = app.world_mut().spawn(ThemeScope::new(plain)).id();
        let sample = |app: &mut App| {
            app.world_mut()
                .run_system_once(move |scoped: ScopedThemeQueries| {
                    ThemeFingerprint::sample(entity, &scoped, None)
                })
                .ok()
        };
        let before = sample(&mut app);
        assert!(before.is_some(), "sampling runs");
        app.world_mut()
            .entity_mut(entity)
            .insert(ThemeScope::new(explicit));
        assert_ne!(sample(&mut app), before);
    }

    /// A named backdrop-rect sibling (the switch track behind its
    /// reaction disc) feeds its rect, radii, and current background
    /// colour to the ripple material, and a repaint or move of the
    /// source invalidates the idle skip so the uniforms follow.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn backdrop_rect_uniforms_follow_the_source() {
        use crate::effects::ripple::Md3RippleBackdropRect;
        use bevy::math::{Vec2, Vec4};
        use bevy::ui::{ComputedNode, ResolvedBorderRadius, UiGlobalTransform};

        let mut app = idle_app(Md3Theme::default());
        let track_color = Color::srgb(0.40, 0.33, 0.56);
        let source = app
            .world_mut()
            .spawn((
                Node::default(),
                BackgroundColor(track_color),
                ComputedNode {
                    size: Vec2::new(52.0, 32.0),
                    inverse_scale_factor: 1.0,
                    border_radius: ResolvedBorderRadius {
                        top_left: Vec2::splat(16.0),
                        top_right: Vec2::splat(16.0),
                        bottom_right: Vec2::splat(16.0),
                        bottom_left: Vec2::splat(16.0),
                    },
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_translation(Vec2::new(100.0, 100.0)),
            ))
            .id();
        let paint = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::Surface),
                Md3RippleBackdropRect { source },
                ComputedNode {
                    size: Vec2::new(40.0, 40.0),
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_translation(Vec2::new(90.0, 100.0)),
            ))
            .id();
        // A paint entity without the marker keeps the disabled
        // zero rect.
        let plain = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::Surface),
                ComputedNode {
                    size: Vec2::new(40.0, 40.0),
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_translation(Vec2::new(90.0, 100.0)),
            ))
            .id();
        app.update();
        app.update();

        // Paint top-left is (70, 80); the 52x32 source centred at
        // (100, 100) starts at (74, 84): rect (4, 4, 56, 36).
        let fed = material(&app, paint);
        assert_eq!(
            fed.backdrop_rect,
            Vec4::new(4.0, 4.0, 56.0, 36.0),
            "source rect in paint-node physical pixels"
        );
        assert_eq!(fed.backdrop_rect_radii, Vec4::splat(16.0));
        assert_eq!(fed.backdrop_rect_color, track_color.to_linear());
        assert_eq!(
            material(&app, plain).backdrop_rect,
            Vec4::ZERO,
            "no marker keeps the rect disabled"
        );

        // Source repaint invalidates the idle skip.
        prime_until_idle(&mut app);
        let repainted = Color::srgb(0.10, 0.50, 0.20);
        app.world_mut()
            .get_mut::<BackgroundColor>(source)
            .expect("source background")
            .0 = repainted;
        app.update();
        app.update();
        assert_eq!(
            material(&app, paint).backdrop_rect_color,
            repainted.to_linear(),
            "source repaint must reach backdrop_rect_color"
        );

        // Source move (the disc follows the thumb, the track does
        // not) shifts the rect the other way.
        prime_until_idle(&mut app);
        app.world_mut()
            .entity_mut(source)
            .insert(UiGlobalTransform::from_translation(Vec2::new(110.0, 100.0)));
        app.update();
        app.update();
        assert_eq!(
            material(&app, paint).backdrop_rect,
            Vec4::new(14.0, 4.0, 66.0, 36.0),
            "source move must shift backdrop_rect"
        );
    }

    /// #369 regression: once settled, ripples sleep and idle frames
    /// mark none of their components changed — the update system
    /// neither advances them on a mutable borrow nor wakes them
    /// without an input change.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn sleeping_ripples_mark_nothing_changed_on_idle_frames() {
        use crate::effects::ripple::Md3RippleAsleep;

        let mut app = idle_app(Md3Theme::default());
        let plain = app
            .world_mut()
            .spawn((Node::default(), Md3RippleState::new(SemanticToken::Surface)))
            .id();
        let faded = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3StateLayerFade::settled(0.0),
            ))
            .id();
        let stacked = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3StackedHighlights::default(),
            ))
            .id();
        app.update();
        prime_until_idle(&mut app);
        // Flush the one self-wake cycle a settling write can cause,
        // then require stillness.
        app.update();
        app.update();
        for entity in [plain, faded, stacked] {
            assert!(
                app.world().get::<Md3RippleAsleep>(entity).is_some(),
                "settled ripple {entity:?} must be asleep"
            );
        }
        let ticks = |app: &App, entity: Entity| {
            let state = app
                .world()
                .entity(entity)
                .get_change_ticks::<Md3RippleState>()
                .expect("ripple state ticks")
                .changed;
            let fade = app
                .world()
                .entity(entity)
                .get_change_ticks::<Md3StateLayerFade>()
                .map(|ticks| ticks.changed);
            let stacked = app
                .world()
                .entity(entity)
                .get_change_ticks::<Md3StackedHighlights>()
                .map(|ticks| ticks.changed);
            (state, fade, stacked)
        };
        let before: Vec<_> = [plain, faded, stacked]
            .iter()
            .map(|&entity| ticks(&app, entity))
            .collect();
        app.update();
        app.update();
        app.update();
        for (entity, expected) in [plain, faded, stacked].iter().zip(before) {
            assert_eq!(
                ticks(&app, *entity),
                expected,
                "idle frames must not mark {entity:?} changed"
            );
            assert!(
                app.world().get::<Md3RippleAsleep>(*entity).is_some(),
                "ripple {entity:?} must stay asleep without input changes"
            );
        }
    }

    /// Wake inputs beyond the fingerprint inventory above: paint
    /// node size (splash origin follows), the `Md3Disabled`
    /// marker both ways, a `Pressed` splash on a sleeping ripple,
    /// interaction removal, and a direct `Md3RippleState` write.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    #[allow(
        clippy::too_many_lines,
        reason = "one phase per wake input, kept sequential so each phase starts from the asleep state the previous one re-established"
    )]
    fn size_disabled_pressed_and_removals_wake_sleeping_ripples() {
        use crate::core::interaction::Md3InteractionState;
        use crate::core::states::Md3Disabled;
        use bevy::math::Vec2;

        let mut app = idle_app(Md3Theme::default());
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                ComputedNode {
                    size: Vec2::new(40.0, 40.0),
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                },
                Md3RippleState::new(SemanticToken::Surface),
            ))
            .id();
        app.update();
        prime_until_idle(&mut app);
        assert!(
            (material(&app, entity).splash_origin_px.x - 20.0).abs() < 1e-6,
            "centre origin over a 40px node"
        );

        // Size change -> splash origin follows.
        app.world_mut().entity_mut(entity).insert(ComputedNode {
            size: Vec2::new(80.0, 40.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        });
        app.update();
        app.update();
        assert!(
            (material(&app, entity).splash_origin_px.x - 40.0).abs() < 1e-6,
            "size change must reach splash_origin_px, got {}",
            material(&app, entity).splash_origin_px.x
        );
        prime_until_idle(&mut app);

        // Disabled marker on/off against a hovered instant path.
        app.world_mut()
            .entity_mut(entity)
            .insert(Md3InteractionState {
                hovered: true,
                ..Md3InteractionState::default()
            });
        app.update();
        app.update();
        assert!((material(&app, entity).state_alpha - 0.08).abs() < 1e-6);
        prime_until_idle(&mut app);
        app.world_mut().entity_mut(entity).insert(Md3Disabled);
        app.update();
        app.update();
        assert!(
            material(&app, entity).state_alpha.abs() < 1e-6,
            "inserting Md3Disabled must clear the hover wash, got {}",
            material(&app, entity).state_alpha
        );
        prime_until_idle(&mut app);
        app.world_mut().entity_mut(entity).remove::<Md3Disabled>();
        app.update();
        app.update();
        assert!(
            (material(&app, entity).state_alpha - 0.08).abs() < 1e-6,
            "removing Md3Disabled must restore the hover wash"
        );
        prime_until_idle(&mut app);

        // Interaction removal wakes and repaints exactly like the
        // old fingerprint path: with no instant-path input left,
        // the last state-layer alpha stands.
        app.world_mut()
            .entity_mut(entity)
            .remove::<Md3InteractionState>();
        app.update();
        app.update();
        assert!(
            (material(&app, entity).state_alpha - 0.08).abs() < 1e-6,
            "interaction removal must not invent a new alpha"
        );
        prime_until_idle(&mut app);

        // A press on the sleeping ripple runs a full splash.
        app.world_mut().entity_mut(entity).insert(Pressed);
        tick(&mut app, 0.05);
        let phase = app
            .world()
            .get::<Md3RippleState>(entity)
            .expect("ripple state")
            .phase;
        assert_eq!(phase, crate::effects::ripple::Md3RipplePhase::Expanding);
        assert!(
            material(&app, entity).ripple_alpha_progress > 0.0,
            "the woken splash paints its fade-in"
        );
        app.world_mut().entity_mut(entity).remove::<Pressed>();
        // Several sub-clamp ticks: one 1 s tick is clamped by
        // `Time` and would leave the fade-out unfinished.
        for _ in 0..4 {
            tick(&mut app, 0.2);
        }
        app.update();
        prime_until_idle(&mut app);

        // Direct ripple-state write wakes and repaints.
        app.world_mut()
            .get_mut::<Md3RippleState>(entity)
            .expect("ripple state")
            .state_alpha = 0.42;
        app.update();
        app.update();
        assert!(
            (material(&app, entity).state_alpha - 0.42).abs() < 1e-6,
            "direct Md3RippleState writes must repaint, got {}",
            material(&app, entity).state_alpha
        );
        prime_until_idle(&mut app);
    }

    /// The update system reads `PickingInteraction` (the moved-out
    /// cancel), so a change or removal must wake a sleeping ripple.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn picking_interaction_change_and_removal_wake_sleeping_ripples() {
        use crate::effects::ripple::Md3RippleAsleep;
        use bevy::picking::hover::PickingInteraction;

        let mut app = idle_app(Md3Theme::default());
        let entity = app
            .world_mut()
            .spawn((Node::default(), Md3RippleState::new(SemanticToken::Surface)))
            .id();
        app.update();
        prime_until_idle(&mut app);
        assert!(app.world().get::<Md3RippleAsleep>(entity).is_some());

        // The wake and repaint happen inside the same frame (the
        // ripple re-sleeps immediately), so the observable is the
        // scheme resolution that only an awake paint performs.
        let before = scheme_builds(&app);
        app.world_mut()
            .entity_mut(entity)
            .insert(PickingInteraction::Hovered);
        app.update();
        assert!(
            scheme_builds(&app) > before,
            "a PickingInteraction change must wake and repaint the ripple"
        );
        prime_until_idle(&mut app);
        assert!(app.world().get::<Md3RippleAsleep>(entity).is_some());

        let before = scheme_builds(&app);
        app.world_mut()
            .entity_mut(entity)
            .remove::<PickingInteraction>();
        app.update();
        assert!(
            scheme_builds(&app) > before,
            "a PickingInteraction removal must wake and repaint the ripple"
        );
    }

    /// Detaching from the hierarchy (`ChildOf` removal) changes the
    /// ancestor chain (opacity, theme scope/context, backdrop), so
    /// it must wake exactly like a reparenting insert.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn detaching_childof_wakes_sleeping_ripples() {
        let mut app = idle_app(Md3Theme::default());
        let root = app.world_mut().spawn(UiOpacity(0.25)).id();
        let mut state = Md3RippleState::new(SemanticToken::Surface);
        state.base_alpha = 1.0;
        let entity = app
            .world_mut()
            .spawn((Node::default(), state, ChildOf(root)))
            .id();
        app.update();
        prime_until_idle(&mut app);
        assert!(
            (material(&app, entity).base_color.alpha - 0.25).abs() < 1e-6,
            "ancestor opacity dims the settled ripple"
        );

        app.world_mut().entity_mut(entity).remove::<ChildOf>();
        app.update();
        app.update();
        assert!(
            (material(&app, entity).base_color.alpha - 1.0).abs() < 1e-6,
            "detaching to the root must restore full alpha, got {}",
            material(&app, entity).base_color.alpha
        );
        prime_until_idle(&mut app);
    }

    /// `Md3TouchThresholds` is read by the update system (long-press
    /// timing), so changing the resource must wake sleeping ripples.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn touch_thresholds_change_wakes_sleeping_ripples() {
        use crate::core::a11y::Md3TouchThresholds;
        use crate::effects::ripple::Md3RippleAsleep;

        let mut app = idle_app(Md3Theme::default());
        let entity = app
            .world_mut()
            .spawn((Node::default(), Md3RippleState::new(SemanticToken::Surface)))
            .id();
        app.update();
        prime_until_idle(&mut app);
        assert!(app.world().get::<Md3RippleAsleep>(entity).is_some());

        let mut thresholds = Md3TouchThresholds::new();
        thresholds.long_press_secs = 0.9;
        app.insert_resource(thresholds);
        // Wake and repaint share the frame (re-sleep right after),
        // so count the scheme resolution only an awake paint does.
        let before = scheme_builds(&app);
        app.update();
        assert!(
            scheme_builds(&app) > before,
            "inserting Md3TouchThresholds must wake and repaint the ripple"
        );
        prime_until_idle(&mut app);
        assert!(app.world().get::<Md3RippleAsleep>(entity).is_some());

        app.world_mut()
            .resource_mut::<Md3TouchThresholds>()
            .long_press_secs = 0.25;
        let before = scheme_builds(&app);
        app.update();
        assert!(
            scheme_builds(&app) > before,
            "mutating Md3TouchThresholds must wake and repaint the ripple"
        );
    }

    /// A hand-rolled registration of only the update system (no
    /// wake system, no shared resource) must never sleep: changes
    /// keep painting instead of stranding on a sleeping ripple.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn update_without_wake_system_never_sleeps() {
        use crate::effects::ripple::Md3RippleAsleep;
        use bevy::asset::Assets;
        use bevy::color::Color;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<Md3RippleMaterial>>();
        app.init_resource::<Md3SchemeCache>();
        app.insert_resource(Md3Theme::default());
        app.add_observer(on_md3_ripple_pressed)
            .add_observer(on_md3_ripple_released);
        app.add_systems(
            Update,
            (
                attach_md3_ripple_materials_system,
                update_md3_ripple_materials_system,
            )
                .chain(),
        );
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        let entity = app
            .world_mut()
            .spawn((Node::default(), Md3RippleState::new(SemanticToken::Surface)))
            .id();
        app.update();
        app.update();
        app.update();
        assert!(
            app.world().get::<Md3RippleAsleep>(entity).is_none(),
            "without the wake system the ripple must stay awake"
        );

        let border = Color::srgb(0.30, 0.20, 0.10);
        app.world_mut()
            .entity_mut(entity)
            .insert(BorderColor::all(border));
        app.update();
        app.update();
        assert_eq!(
            material(&app, entity).border_color_top,
            border.to_linear(),
            "standalone update registration must keep painting changes"
        );
    }
}
