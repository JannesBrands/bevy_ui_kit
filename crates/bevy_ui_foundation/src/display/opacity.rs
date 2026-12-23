//! Hierarchical opacity components and propagation.

use super::dim_color;
use crate::core::{
    AnyUiElement, IntoUiElement, MAX_ANCESTOR_WALK, ParentElement, Styled, UiStyle,
    self_and_ancestors,
};
use crate::motion::helpers::spawn_children;
use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges as _, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Changed, Or, QueryData, With};
use bevy::ecs::schedule::SystemSet;
use bevy::ecs::system::{Commands, Local, ParamSet, Query};
use bevy::text::TextColor;
use bevy::ui::widget::ImageNode;
use bevy::ui::{BackgroundColor, BorderColor, BoxShadow, Outline, ShadowStyle};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// Local opacity requested for a node, clamped into `0.0..=1.0`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(EffectiveOpacity)]
pub struct UiOpacity(
    /// Requested local opacity in `0.0..=1.0`.
    pub f32,
);

impl Default for UiOpacity {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Hierarchical opacity resolved as `parent.EffectiveOpacity * local.UiOpacity`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct EffectiveOpacity(
    /// Resolved opacity in `0.0..=1.0`.
    pub f32,
);

impl Default for EffectiveOpacity {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Authored background color captured before opacity multiplication.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BaseBackgroundColor(
    /// Authored background color.
    pub Color,
);

/// Authored border colors captured before opacity multiplication.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BaseBorderColor(
    /// Authored border colors.
    pub BorderColor,
);

/// Authored text color captured before opacity multiplication.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BaseTextColor(
    /// Authored text color.
    pub Color,
);

/// Authored [`ImageNode`] tint captured before opacity multiplication.
///
/// [`ImageNode::color`] multiplies every texel, so dimming it is the image
/// equivalent of dimming a background color.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BaseImageColor(
    /// Authored image tint.
    pub Color,
);

/// Authored outline captured before opacity multiplication.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct BaseOutlineColor(
    /// Authored outline (geometry undimmed, colour multiplied by the factor).
    pub Outline,
);

/// Authored box shadows captured before opacity multiplication.
///
/// Each shadow layer keeps its authored geometry (`x_offset`, `y_offset`,
/// `spread_radius`, `blur_radius`); only the per-layer colours are dimmed.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct BaseBoxShadow(
    /// Authored shadow layers.
    pub BoxShadow,
);

/// What the last opacity pass did to the colours of an entity.
///
/// A system that paints an authored colour has to compare it through this
/// item. The opacity pass dims the colour of a faded element, so the plain
/// comparison always differs: the system would write the full colour on every
/// frame, and the pass would dim it again.
#[derive(QueryData)]
pub struct DimmedColors {
    /// Factor of the last opacity pass.
    effective: Option<&'static EffectiveOpacity>,
    /// Captured background colour.
    background: Option<&'static BaseBackgroundColor>,
    /// Captured border colours.
    border: Option<&'static BaseBorderColor>,
    /// Captured text colour.
    text: Option<&'static BaseTextColor>,
}

impl DimmedColorsItem<'_, '_> {
    /// Returns whether `current` is `authored`, dimmed or not.
    fn shows(&self, current: Color, authored: Color, base: Option<Color>) -> bool {
        current == authored
            || base == Some(authored)
                && self
                    .effective
                    .is_some_and(|factor| current == dim_color(authored, factor.0))
    }

    /// Returns whether the background already shows `authored`.
    #[must_use]
    pub fn shows_background(&self, current: &BackgroundColor, authored: Color) -> bool {
        self.shows(current.0, authored, self.background.map(|base| base.0))
    }

    /// Returns whether every side of the border already shows `authored`.
    #[must_use]
    pub fn shows_border(&self, current: &BorderColor, authored: &BorderColor) -> bool {
        let sides = |color: &BorderColor| [color.top, color.right, color.bottom, color.left];
        let base = self.border.map(|base| sides(&base.0));
        sides(current)
            .into_iter()
            .zip(sides(authored))
            .enumerate()
            .all(|(side, (current, authored))| {
                self.shows(current, authored, base.map(|base| base[side]))
            })
    }

    /// Returns whether the text already shows `authored`.
    #[must_use]
    pub fn shows_text(&self, current: &TextColor, authored: Color) -> bool {
        self.shows(current.0, authored, self.text.map(|base| base.0))
    }
}

/// Resolves the opacity factor applying to `entity`.
///
/// The factor multiplies the [`UiOpacity`] of the entity itself and every
/// ancestor, walking [`ChildOf`] links upwards for at most
/// [`MAX_ANCESTOR_WALK`] steps. A corrupted hierarchy cycle therefore
/// degrades to a bounded partial product instead of looping.
///
/// This is the read side of the `MaterialNode` alpha contract.
/// [`propagate_opacity_system`] dims the native colour channels (background,
/// border, text, image tint, outline, and box shadows) from their captured
/// bases, but it cannot rewrite arbitrary `UiMaterial` uniforms.
///
/// Material update systems therefore read this factor once per frame and
/// multiply their material alpha(s) from *undimmed* source values (theme
/// tokens, authored state) -- never by accumulating onto the previous
/// frame's already-dimmed material, which would compound the factor every
/// frame.
///
/// The walk reads the live [`UiOpacity`] chain instead of the cached
/// [`EffectiveOpacity`], so the result is correct even when the material
/// system runs before propagation in the same frame. Entities without any
/// [`UiOpacity`] ancestor resolve to `1.0`.
#[must_use]
pub fn effective_opacity_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    opacities: &Query<&UiOpacity>,
) -> f32 {
    self_and_ancestors(entity, parents)
        .filter_map(|cursor| opacities.get(cursor).ok())
        .fold(1.0, |factor, local| {
            factor * UiStyle::sanitize_opacity(local.0)
        })
}

/// Opacity container mirroring Flutter's `Opacity` widget.
pub struct Opacity {
    /// Local opacity clamped into `0.0..=1.0`.
    value: f32,
    /// Layout and visual style of the opacity node.
    style: UiStyle,
    /// Queued children rendered under the opacity node.
    children: Vec<AnyUiElement>,
}

impl Opacity {
    /// Creates an opacity container with the given local opacity.
    #[must_use]
    pub fn new(opacity: f32) -> Self {
        Self {
            value: UiStyle::sanitize_opacity(opacity),
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }
}

impl Styled for Opacity {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Opacity {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Opacity {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            value,
            style,
            children,
        } = self;
        let local = style
            .opacity
            .map_or(value, |extra| (value * extra).clamp(0.0, 1.0));
        let entity = style.spawn_node_entity(commands, parent);
        commands
            .entity(entity)
            .insert((UiOpacity(local), EffectiveOpacity(local)));
        spawn_children(children, commands, entity);
        entity
    }
}

/// Decides the authored value of one colour element for this pass.
///
/// Precedence, in order:
///
/// * an explicit base write wins: the captured `Base*` component changed
///   since the last pass, and its stored value is not the one this system
///   inserted on the previous pass. A host or widget sync deliberately
///   seeded a new base (as the `Md3` tooltip surface does), so the base is
///   trusted verbatim;
/// * otherwise, a current value that differs from the base dimmed by the
///   *previous* factor cannot be this system's own last write. An external
///   writer (theme sync, focus-ring paint, animated colour) authored it, so
///   recapture it as the new base. Otherwise the stale captured colour
///   freezes what a theme change just resolved;
/// * otherwise (the current value is exactly our own dimmed write, or no
///   previous factor exists yet) the captured base stays authoritative.
///
/// Tracking the self-inserted values is what keeps a press-release repaint
/// landing in the very next frame recapturable instead of frozen under the
/// stale captured base; without it, the self-insert would read as an
/// explicit seed.
///
/// Composite channels (border sides, shadow layers, the outline colour)
/// resolve element by element through this helper, so a writer that only
/// touched one element does not recapture the still-dimmed siblings as if
/// they were authored.
///
/// Callers insert the refreshed `Base*` only when the resolved authored
/// value differs from the stored base (or none exists).
fn resolve_authored_color(
    current: Color,
    base: Option<Color>,
    base_changed: bool,
    previous_factor: Option<f32>,
) -> Color {
    base.map_or(current, |base| {
        let diverged = !base_changed
            && previous_factor.is_some_and(|factor| dim_color(base, factor) != current);
        if diverged { current } else { base }
    })
}

/// Base values this system itself inserted on the previous pass.
///
/// Tracked per channel: a self-inserted base must not read as an explicit
/// host seed on the next pass (see the precedence rules on
/// [`resolve_authored_color`]). Carried in `Local` scratch state, consumed
/// (taken) at the start of each pass, and refilled by that pass's own
/// inserts.
#[derive(Clone, Default, PartialEq)]
pub struct InsertedBases {
    background: Option<Color>,
    border: Option<BorderColor>,
    text: Option<Color>,
    image: Option<Color>,
    outline: Option<Outline>,
    shadow: Option<BoxShadow>,
}

/// Returns `shadow` with every layer colour dimmed by `factor`; geometry is
/// copied verbatim, so an elevation shadow keeps its offsets and radii.
fn dim_box_shadow(shadow: &BoxShadow, factor: f32) -> BoxShadow {
    BoxShadow(
        shadow
            .0
            .iter()
            .map(|layer| ShadowStyle {
                color: dim_color(layer.color, factor),
                ..*layer
            })
            .collect(),
    )
}

/// Propagates [`UiOpacity`] down the UI hierarchy and dims background, border,
/// text, image tint, outline, and box-shadow colors without accumulating the
/// factor across frames.
///
/// Authored colors are captured into [`BaseBackgroundColor`],
/// [`BaseBorderColor`], [`BaseTextColor`], [`BaseImageColor`],
/// [`BaseOutlineColor`], and [`BaseBoxShadow`], so the resolved alpha is
/// always `base_alpha * effective_opacity`.
///
/// This mirrors Flutter's `Opacity` compositing layer
/// (`rendering/proxy_box.dart:886`), which fades every descendant paint --
/// including `Image` widgets, outlines, and shadows.
///
/// When an external writer (typically a design-system theme sync) rewrites a
/// channel with a new authored value, the capture is refreshed from that
/// value instead of dimming the stale base over it. See the precedence rules
/// on the internal authored-value resolution. Direct writes to a `Base*`
/// component are trusted as explicit new bases.
///
/// `MaterialNode` paints are out of this system's reach: their materials
/// must apply [`effective_opacity_of`] themselves once per frame (see that
/// helper for the contract), exactly as the `Md3` ripple/shape-morph material
/// updates do.
///
/// Design-system plugins additionally order this system after their
/// theme-colour sync (via [`OpacityPropagationSet`]), so a first-frame
/// capture already observes the theme-resolved colour rather than a
/// spawn-time seed.
///
/// The pass is change-gated: it runs only when a [`UiOpacity`] value was
/// added/changed/removed, a visual or base-color component changed, an
/// [`EffectiveOpacity`] changed, or the hierarchy changed (spawn/reparent).
///
/// It also runs on the first run and on the transition to having no
/// [`UiOpacity`] entities. Descendants then reset to `1.0` with their
/// authored colors restored, exactly as an unconditional pass would do.
///
/// Ancestor walks and subtree walks are capped at [`MAX_ANCESTOR_WALK`]
/// steps/depth, so a corrupted hierarchy cycle degrades to a bounded partial
/// resolution instead of looping forever.
///
/// Scratch state lives in a `Local` tuple -- `(local, effective, resolved,
/// subtree stack, visited, (initialized, had_opacity))` -- cleared and reused
/// every pass instead of allocating fresh maps.
#[allow(
    clippy::cognitive_complexity,
    reason = "one gated pass: dirty-signal selection, ancestor/subtree resolution, and base-color dimming share the resolved-factor map"
)]
#[allow(
    clippy::too_many_lines,
    reason = "keeping the gating, resolution, and dimming phases together avoids re-borrowing the ParamSet queries between helper systems"
)]
#[allow(
    clippy::type_complexity,
    reason = "the ParamSet bundles the read-only dirty-signal queries with the mutable visuals query so they can coexist in one system"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the Local buffer tuple is concrete per-system scratch state, not a caller-facing hasher-generic API"
)]
pub fn propagate_opacity_system(
    mut commands: Commands,
    mut removed_opacity: RemovedComponents<UiOpacity>,
    mut removed_parent: RemovedComponents<ChildOf>,
    mut buffers: Local<(
        HashMap<Entity, f32>,
        HashMap<Entity, f32>,
        HashMap<Entity, f32>,
        Vec<(Entity, f32, usize)>,
        HashSet<Entity>,
        (bool, bool),
        HashMap<Entity, InsertedBases>,
    )>,
    mut queries: ParamSet<(
        Query<(Entity, &UiOpacity)>,
        Query<(), Changed<UiOpacity>>,
        Query<
            (
                Entity,
                Option<&mut EffectiveOpacity>,
                Option<&mut BackgroundColor>,
                Option<&mut BorderColor>,
                Option<&mut TextColor>,
                Option<&mut ImageNode>,
                Option<&mut Outline>,
                Option<&mut BoxShadow>,
                Option<Ref<BaseBackgroundColor>>,
                Option<Ref<BaseBorderColor>>,
                Option<Ref<BaseTextColor>>,
                Option<Ref<BaseImageColor>>,
                Option<Ref<BaseOutlineColor>>,
                Option<Ref<BaseBoxShadow>>,
            ),
            Or<(
                With<UiOpacity>,
                With<EffectiveOpacity>,
                With<BackgroundColor>,
                With<BorderColor>,
                With<TextColor>,
                With<ImageNode>,
                With<Outline>,
                With<BoxShadow>,
            )>,
        >,
        Query<
            (),
            Or<(
                Changed<BackgroundColor>,
                Changed<BorderColor>,
                Changed<TextColor>,
                Changed<ImageNode>,
                Changed<Outline>,
                Changed<BoxShadow>,
            )>,
        >,
        Query<
            (),
            Or<(
                Changed<BaseBackgroundColor>,
                Changed<BaseBorderColor>,
                Changed<BaseTextColor>,
                Changed<BaseImageColor>,
                Changed<BaseOutlineColor>,
                Changed<BaseBoxShadow>,
            )>,
        >,
        Query<(), Or<(Changed<EffectiveOpacity>, Added<ChildOf>, Changed<ChildOf>)>>,
        Query<&ChildOf>,
        Query<&Children>,
    )>,
) {
    let removed_any = removed_opacity.read().count() > 0 || removed_parent.read().count() > 0;
    let has_opacity = !queries.p0().is_empty();
    let dirty = removed_any
        || queries.p1().iter().next().is_some()
        || queries.p3().iter().next().is_some()
        || queries.p4().iter().next().is_some()
        || queries.p5().iter().next().is_some();
    let (local_buf, effective_buf, resolved_buf, stack, visited, flags, inserted_buf) =
        &mut *buffers;
    if flags.0 && !dirty && has_opacity == flags.1 {
        return;
    }
    *flags = (true, has_opacity);
    // Self-inserted bases from the previous pass: consumed here so a
    // base this system inserted itself does not read as an explicit
    // host seed below (see `InsertedBases`); this pass's own inserts
    // refill the buffer at the end.
    let inserted = std::mem::take(inserted_buf);
    let mut new_inserted: HashMap<Entity, InsertedBases> = HashMap::new();

    local_buf.clear();
    effective_buf.clear();
    resolved_buf.clear();
    for (entity, opacity) in queries.p0().iter() {
        local_buf.insert(entity, UiStyle::sanitize_opacity(opacity.0));
    }

    // The maps are taken out of the buffers so ancestor lookups can borrow
    // them immutably while the resolved maps are filled; both maps are put
    // back afterwards so their capacity is reused next pass.
    let local = std::mem::take(local_buf);
    resolve_effective_factors(&local, &queries.p6(), effective_buf);
    *local_buf = local;

    // Walk each opacity subtree down so descendants without their own `UiOpacity`
    // inherit the resolved factor. Entities that carry their own precomputed value
    // keep it, which already includes every ancestor. The visited set and the
    // depth cap keep a cyclic hierarchy finite, and a root already resolved by
    // an ancestor's walk (with its own effective value) is not re-walked.
    let effective = std::mem::take(effective_buf);
    propagate_subtree_factors(&effective, resolved_buf, stack, visited, &queries.p7());
    *effective_buf = effective;

    for (
        entity,
        effective_opacity,
        background,
        border,
        text_color,
        image,
        outline,
        box_shadow,
        base_background,
        base_border,
        base_text,
        base_image,
        base_outline,
        base_shadow,
    ) in queries.p2().iter_mut()
    {
        let computed = resolved_buf.get(&entity).copied();
        if computed.is_none() && effective_opacity.is_none() {
            continue;
        }
        let factor = computed.unwrap_or(1.0);
        // The factor this entity was dimmed with last pass: authored-value
        // resolution compares the live channel against the base dimmed by
        // it to tell our own write apart from an external rewrite. Snapshotted
        // before the effective value below is overwritten with `factor`.
        let previous_factor = effective_opacity.as_deref().map(|current| current.0);

        match effective_opacity {
            Some(mut current) if current.0.total_cmp(&factor) != Ordering::Equal => {
                current.0 = factor;
            }
            Some(_) => {}
            None => {
                commands.entity(entity).insert(EffectiveOpacity(factor));
            }
        }

        if let Some(mut fill) = background {
            let base_changed = base_background.as_ref().is_some_and(|stored| {
                stored.is_changed()
                    && inserted.get(&entity).and_then(|b| b.background) != Some(stored.0)
            });
            let authored = resolve_authored_color(
                fill.0,
                base_background.as_ref().map(|stored| stored.0),
                base_changed,
                previous_factor,
            );
            if base_background
                .as_ref()
                .is_none_or(|stored| stored.0 != authored)
            {
                commands
                    .entity(entity)
                    .insert(BaseBackgroundColor(authored));
                new_inserted.entry(entity).or_default().background = Some(authored);
            }
            let next = dim_color(authored, factor);
            if fill.0 != next {
                fill.0 = next;
            }
        }

        if let Some(mut colors) = border {
            let base_changed = base_border.as_ref().is_some_and(|stored| {
                stored.is_changed()
                    && inserted.get(&entity).and_then(|b| b.border) != Some(stored.0)
            });
            let base = base_border.as_ref().map(|stored| stored.0);
            let authored = BorderColor {
                top: resolve_authored_color(
                    colors.top,
                    base.map(|stored| stored.top),
                    base_changed,
                    previous_factor,
                ),
                right: resolve_authored_color(
                    colors.right,
                    base.map(|stored| stored.right),
                    base_changed,
                    previous_factor,
                ),
                bottom: resolve_authored_color(
                    colors.bottom,
                    base.map(|stored| stored.bottom),
                    base_changed,
                    previous_factor,
                ),
                left: resolve_authored_color(
                    colors.left,
                    base.map(|stored| stored.left),
                    base_changed,
                    previous_factor,
                ),
            };
            if base_border
                .as_ref()
                .is_none_or(|stored| stored.0 != authored)
            {
                commands.entity(entity).insert(BaseBorderColor(authored));
                new_inserted.entry(entity).or_default().border = Some(authored);
            }
            let next = BorderColor {
                top: dim_color(authored.top, factor),
                right: dim_color(authored.right, factor),
                bottom: dim_color(authored.bottom, factor),
                left: dim_color(authored.left, factor),
            };
            if *colors != next {
                *colors = next;
            }
        }

        if let Some(mut color) = text_color {
            let base_changed = base_text.as_ref().is_some_and(|stored| {
                stored.is_changed() && inserted.get(&entity).and_then(|b| b.text) != Some(stored.0)
            });
            let authored = resolve_authored_color(
                color.0,
                base_text.as_ref().map(|stored| stored.0),
                base_changed,
                previous_factor,
            );
            if base_text.as_ref().is_none_or(|stored| stored.0 != authored) {
                commands.entity(entity).insert(BaseTextColor(authored));
                new_inserted.entry(entity).or_default().text = Some(authored);
            }
            let next = dim_color(authored, factor);
            if color.0 != next {
                color.0 = next;
            }
        }

        if let Some(mut image) = image {
            let base_changed = base_image.as_ref().is_some_and(|stored| {
                stored.is_changed() && inserted.get(&entity).and_then(|b| b.image) != Some(stored.0)
            });
            let authored = resolve_authored_color(
                image.color,
                base_image.as_ref().map(|stored| stored.0),
                base_changed,
                previous_factor,
            );
            if base_image
                .as_ref()
                .is_none_or(|stored| stored.0 != authored)
            {
                commands.entity(entity).insert(BaseImageColor(authored));
                new_inserted.entry(entity).or_default().image = Some(authored);
            }
            let next = dim_color(authored, factor);
            if image.color != next {
                image.color = next;
            }
        }

        if let Some(mut outline) = outline {
            // Geometry is never dimmed, so the live width/offset are the
            // authored geometry; only the colour goes through base capture.
            let base_changed = base_outline.as_ref().is_some_and(|stored| {
                stored.is_changed()
                    && inserted.get(&entity).and_then(|b| b.outline) != Some(stored.0)
            });
            let authored = Outline::new(
                outline.width,
                outline.offset,
                resolve_authored_color(
                    outline.color,
                    base_outline.as_ref().map(|stored| stored.0.color),
                    base_changed,
                    previous_factor,
                ),
            );
            if base_outline
                .as_ref()
                .is_none_or(|stored| stored.0 != authored)
            {
                commands.entity(entity).insert(BaseOutlineColor(authored));
                new_inserted.entry(entity).or_default().outline = Some(authored);
            }
            let next = Outline::new(
                authored.width,
                authored.offset,
                dim_color(authored.color, factor),
            );
            if *outline != next {
                *outline = next;
            }
        }

        if let Some(mut shadow) = box_shadow {
            // Layers resolve element by element (see `resolve_authored_color`):
            // a writer that rebuilt only one layer must not recapture the
            // still-dimmed sibling layers as authored. An explicit base
            // write is authoritative for the whole layer list. Layer colours
            // are resolved per layer; a diverged layer's live geometry is
            // its authored geometry, a trusted layer keeps the base geometry.
            let base_changed = base_shadow.as_ref().is_some_and(|stored| {
                stored.is_changed()
                    && inserted.get(&entity).and_then(|b| b.shadow.as_ref()) != Some(&stored.0)
            });
            let authored = match base_shadow.as_ref() {
                Some(stored) if base_changed => stored.0.clone(),
                Some(stored) => BoxShadow(
                    shadow
                        .0
                        .iter()
                        .enumerate()
                        .map(|(index, layer)| {
                            stored.0.0.get(index).map_or(*layer, |base_layer| {
                                let diverged = previous_factor.is_some_and(|previous| {
                                    dim_color(base_layer.color, previous) != layer.color
                                });
                                if diverged {
                                    *layer
                                } else {
                                    ShadowStyle {
                                        color: base_layer.color,
                                        ..*layer
                                    }
                                }
                            })
                        })
                        .collect(),
                ),
                None => (*shadow).clone(),
            };
            if base_shadow
                .as_ref()
                .is_none_or(|stored| stored.0 != authored)
            {
                commands
                    .entity(entity)
                    .insert(BaseBoxShadow(authored.clone()));
                new_inserted.entry(entity).or_default().shadow = Some(authored.clone());
            }
            let next = dim_box_shadow(&authored, factor);
            if *shadow != next {
                *shadow = next;
            }
        }
    }
    *inserted_buf = new_inserted;
}

/// Resolve phase of [`propagate_opacity_system`].
///
/// Each local opacity is multiplied by every ancestor's local opacity (walk
/// capped at [`MAX_ANCESTOR_WALK`]) into `effective_buf`. `local` is passed
/// separately, taken out of its `Local` buffer by the caller, so ancestor
/// lookups can borrow it immutably while the effective map is filled.
fn resolve_effective_factors(
    local: &HashMap<Entity, f32>,
    parents: &Query<&ChildOf>,
    effective_buf: &mut HashMap<Entity, f32>,
) {
    for (&entity, &own) in local {
        let mut value = own;
        for ancestor in self_and_ancestors(entity, parents).skip(1) {
            if let Some(&ancestor_value) = local.get(&ancestor) {
                value *= ancestor_value;
            }
        }
        effective_buf.insert(entity, value);
    }
}

/// Subtree phase of [`propagate_opacity_system`].
///
/// Walks each opacity subtree down so descendants without their own
/// `UiOpacity` inherit the resolved factor into `resolved_buf`. Entities
/// that carry their own precomputed value keep it, which already includes
/// every ancestor.
///
/// The visited set and the depth cap keep a cyclic hierarchy finite, and a
/// root already resolved by an ancestor's walk (with its own effective
/// value) is not re-walked.
fn propagate_subtree_factors(
    effective: &HashMap<Entity, f32>,
    resolved_buf: &mut HashMap<Entity, f32>,
    stack: &mut Vec<(Entity, f32, usize)>,
    visited: &mut HashSet<Entity>,
    hierarchy: &Query<&Children>,
) {
    for (&root, &value) in effective {
        if resolved_buf.get(&root) == Some(&value) {
            continue;
        }
        visited.clear();
        stack.clear();
        stack.push((root, value, 0));
        while let Some((entity, inherited, depth)) = stack.pop() {
            if !visited.insert(entity) {
                continue;
            }
            resolved_buf.insert(entity, inherited);
            if depth >= MAX_ANCESTOR_WALK {
                continue;
            }
            if let Ok(children) = hierarchy.get(entity) {
                for &child in children {
                    let child_value = effective.get(&child).copied().unwrap_or(inherited);
                    stack.push((child, child_value, depth + 1));
                }
            }
        }
    }
}

/// System set holding [`propagate_opacity_system`] (the single registration
/// in `UiFoundationPlugin`'s `Update` chain).
///
/// Design-system plugins whose theme sync rewrites the native colour
/// channels must order this set after their sync so propagation (and its
/// base capture) observes theme-resolved colours instead of spawn-time
/// seeds:
///
/// ```ignore
/// app.configure_sets(
///     Update,
///     OpacityPropagationSet.after(sync_theme_colors_system),
/// );
/// ```
///
/// The `Md3` and Cupertino core/theme plugins register exactly that edge for
/// their own sync systems. Hosts that register their own theme-colour sync
/// alongside `UiFoundationPlugin` should add the same edge.
#[derive(Debug, Hash, PartialEq, Eq, Clone, SystemSet)]
pub struct OpacityPropagationSet;

#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "inline tests assert on the fixture entities they spawned"
)]
#[cfg(test)]
mod tests {
    use super::{
        BaseBoxShadow, BaseOutlineColor, EffectiveOpacity, Opacity, UiOpacity,
        effective_opacity_of, propagate_opacity_system,
    };
    use crate::core::IntoUiElement as _;
    use bevy::MinimalPlugins;
    use bevy::app::{App, Update};
    use bevy::color::Color;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::system::Query;
    use bevy::ui::{BackgroundColor, BoxShadow, Outline, ShadowStyle, Val};
    use std::sync::{Arc, Mutex};

    fn opacity_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(Update, propagate_opacity_system);
        app
    }

    fn background_alpha(app: &App, entity: Entity) -> f32 {
        app.world()
            .get::<BackgroundColor>(entity)
            .expect("background")
            .0
            .to_srgba()
            .alpha
    }

    fn set_opacity(app: &mut App, entity: Entity, value: f32) {
        let mut entity_mut = app.world_mut().entity_mut(entity);
        let mut opacity = entity_mut.get_mut::<UiOpacity>().expect("root opacity");
        opacity.0 = value;
    }

    fn effective(app: &App, entity: Entity) -> f32 {
        app.world()
            .get::<EffectiveOpacity>(entity)
            .expect("effective opacity")
            .0
    }

    #[test]
    fn propagation_dims_added_descendants_and_reset_restores_authored_colors() {
        let mut app = opacity_app();
        let (root, child) = {
            let mut commands = app.world_mut().commands();
            let root = Opacity::new(0.5).spawn_into(&mut commands, None);
            let child = commands
                .spawn((
                    BackgroundColor(Color::srgba(0.0, 0.0, 1.0, 1.0)),
                    ChildOf(root),
                ))
                .id();
            app.world_mut().flush();
            (root, child)
        };

        // Repeated frames must not attenuate twice (base capture), and the
        // change-gated pass must settle without undoing the dimming.
        for _ in 0..3 {
            app.update();
        }
        assert!((background_alpha(&app, child) - 0.5).abs() < 1e-4);
        assert!((effective(&app, child) - 0.5).abs() < 1e-4);
        assert!(
            app.world()
                .get::<super::BaseBackgroundColor>(child)
                .is_some(),
            "the authored colour is captured before dimming"
        );

        // A descendant added after the pass has settled is dimmed on the
        // next frame (hierarchy/visual addition is a dirty signal).
        let late_child = {
            let mut commands = app.world_mut().commands();
            let child = commands
                .spawn((
                    BackgroundColor(Color::srgba(1.0, 0.0, 0.0, 1.0)),
                    ChildOf(root),
                ))
                .id();
            app.world_mut().flush();
            child
        };
        app.update();
        assert!((background_alpha(&app, late_child) - 0.5).abs() < 1e-4);

        // Resetting the root to 1.0 restores the authored colours.
        set_opacity(&mut app, root, 1.0);
        app.update();
        assert!((background_alpha(&app, child) - 1.0).abs() < 1e-4);
        assert!((effective(&app, child) - 1.0).abs() < 1e-4);

        // Removing UiOpacity entirely also resets descendants on one final
        // pass, even though no UiOpacity entities remain afterwards.
        set_opacity(&mut app, root, 0.25);
        app.update();
        assert!((background_alpha(&app, child) - 0.25).abs() < 1e-4);
        app.world_mut().entity_mut(root).remove::<UiOpacity>();
        app.update();
        assert!((background_alpha(&app, child) - 1.0).abs() < 1e-4);
        assert!((effective(&app, child) - 1.0).abs() < 1e-4);
        // And stays reset on later (early-out) frames.
        app.update();
        assert!((background_alpha(&app, child) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn external_rewrite_right_after_capture_recaptures_instead_of_freezing() {
        // Regression (WP-5/A-07 fallout): propagation inserts its
        // `Base*` capture via `Commands`, so that insert reads as
        // changed on the next pass. An external repaint landing in
        // exactly that frame (a press/release pair painting on
        // consecutive frames) must recapture — otherwise the first
        // captured colour freezes over every later repaint.
        let mut app = opacity_app();
        let (_root, child) = {
            let mut commands = app.world_mut().commands();
            let root = Opacity::new(1.0).spawn_into(&mut commands, None);
            let child = commands
                .spawn((
                    BackgroundColor(Color::srgba(0.0, 0.0, 1.0, 1.0)),
                    ChildOf(root),
                ))
                .id();
            app.world_mut().flush();
            (root, child)
        };
        let paint = |app: &mut App, color: Color| {
            app.world_mut()
                .get_mut::<BackgroundColor>(child)
                .expect("child background")
                .0 = color;
        };
        // Press frame: recapture to red (the capture insert lands here).
        paint(&mut app, Color::srgba(1.0, 0.0, 0.0, 1.0));
        app.update();
        assert!((background_alpha(&app, child) - 1.0).abs() < 1e-4);
        // Release frame: the repaint writes green in the very next
        // frame after the capture insert — it must win, not freeze red.
        paint(&mut app, Color::srgba(0.0, 1.0, 0.0, 1.0));
        app.update();
        let green = app
            .world()
            .get::<BackgroundColor>(child)
            .expect("child background")
            .0
            .to_srgba();
        assert!(
            (green.green - 1.0).abs() < 1e-4 && green.red.abs() < 1e-4,
            "release repaint recaptured, got {green:?}"
        );
        // And it stays recaptured on later frames.
        app.update();
        assert!((background_alpha(&app, child) - 1.0).abs() < 1e-4);
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one sequential scenario: dim, external authored rewrite, and removal restore share the spawned fixture"
    )]
    fn outline_and_box_shadow_dim_per_layer_and_restore_on_removal() {
        // Flutter's `RenderOpacity` (`rendering/proxy_box.dart:886`) fades
        // the whole subtree layer, shadows and outlines included; the
        // propagation must therefore dim every shadow layer colour (and
        // the outline colour) while leaving all geometry untouched, and
        // restore the authored paint when the factor returns to 1.
        let mut app = opacity_app();
        let authored_outline =
            Outline::new(Val::Px(2.0), Val::Px(1.0), Color::srgba(0.0, 1.0, 0.0, 1.0));
        let authored_shadow = BoxShadow(vec![
            ShadowStyle {
                color: Color::srgba(0.0, 0.0, 0.0, 0.8),
                x_offset: Val::Px(1.0),
                y_offset: Val::Px(2.0),
                spread_radius: Val::Px(3.0),
                blur_radius: Val::Px(4.0),
            },
            ShadowStyle {
                color: Color::srgba(1.0, 0.0, 0.0, 0.4),
                x_offset: Val::Px(0.0),
                y_offset: Val::Px(0.0),
                spread_radius: Val::ZERO,
                blur_radius: Val::Px(8.0),
            },
        ]);
        let (root, child) = {
            let mut commands = app.world_mut().commands();
            let root = Opacity::new(0.5).spawn_into(&mut commands, None);
            let child = commands
                .spawn((
                    BackgroundColor(Color::srgba(0.0, 0.0, 1.0, 1.0)),
                    authored_outline,
                    authored_shadow.clone(),
                    ChildOf(root),
                ))
                .id();
            app.world_mut().flush();
            (root, child)
        };

        for _ in 0..3 {
            app.update();
        }
        assert!((background_alpha(&app, child) - 0.5).abs() < 1e-4);

        let outline = *app.world().get::<Outline>(child).expect("dimmed outline");
        assert!((outline.color.to_srgba().alpha - 0.5).abs() < 1e-4);
        assert!((outline.color.to_srgba().green - 1.0).abs() < 1e-4);
        assert_eq!(outline.width, Val::Px(2.0), "outline width is not dimmed");
        assert_eq!(outline.offset, Val::Px(1.0), "outline offset is not dimmed");
        assert_eq!(
            app.world().get::<BaseOutlineColor>(child),
            Some(&BaseOutlineColor(authored_outline)),
            "the authored outline is captured before dimming"
        );

        let shadow = app
            .world()
            .get::<BoxShadow>(child)
            .expect("dimmed shadow")
            .clone();
        assert_eq!(shadow.0.len(), 2);
        let first = shadow.0.first().expect("first shadow layer");
        let second = shadow.0.get(1).expect("second shadow layer");
        assert!((first.color.to_srgba().alpha - 0.4).abs() < 1e-4);
        assert!((second.color.to_srgba().alpha - 0.2).abs() < 1e-4);
        assert_eq!(first.x_offset, Val::Px(1.0));
        assert_eq!(first.y_offset, Val::Px(2.0));
        assert_eq!(first.spread_radius, Val::Px(3.0));
        assert_eq!(first.blur_radius, Val::Px(4.0));
        assert_eq!(second.blur_radius, Val::Px(8.0));
        assert_eq!(
            app.world().get::<BaseBoxShadow>(child),
            Some(&BaseBoxShadow(authored_shadow)),
            "the authored shadow layers are captured before dimming"
        );

        // An external rewrite (a theme sync re-resolving the authored
        // colours) must recapture the base instead of being overwritten
        // by the stale dimmed paint.
        {
            app.world_mut()
                .get_mut::<BackgroundColor>(child)
                .expect("background")
                .0 = Color::srgba(1.0, 0.0, 0.0, 1.0);
            app.world_mut()
                .get_mut::<Outline>(child)
                .expect("outline")
                .color = Color::srgba(0.0, 0.0, 1.0, 1.0);
            let mut shadow = app.world_mut().get_mut::<BoxShadow>(child).expect("shadow");
            if let Some(layer) = shadow.0.first_mut() {
                layer.color = Color::srgba(1.0, 1.0, 0.0, 0.8);
            }
        }
        for _ in 0..2 {
            app.update();
        }
        let background = app
            .world()
            .get::<BackgroundColor>(child)
            .expect("background")
            .0
            .to_srgba();
        assert!((background.alpha - 0.5).abs() < 1e-4);
        assert!(
            (background.red - 1.0).abs() < 1e-4,
            "new authored red, dimmed"
        );
        let outline = *app.world().get::<Outline>(child).expect("outline");
        assert!((outline.color.to_srgba().alpha - 0.5).abs() < 1e-4);
        assert!(
            (outline.color.to_srgba().blue - 1.0).abs() < 1e-4,
            "new authored blue outline, dimmed"
        );
        let shadow = app.world().get::<BoxShadow>(child).expect("shadow").clone();
        let first = shadow.0.first().expect("first shadow layer");
        assert!((first.color.to_srgba().alpha - 0.4).abs() < 1e-4);
        assert!((first.color.to_srgba().red - 1.0).abs() < 1e-4);
        assert!((first.color.to_srgba().green - 1.0).abs() < 1e-4);
        assert_eq!(
            app.world()
                .get::<BaseOutlineColor>(child)
                .expect("recaptured outline base")
                .0
                .color,
            Color::srgba(0.0, 0.0, 1.0, 1.0),
            "the base follows the external authored rewrite"
        );

        // Removing UiOpacity restores the latest authored paints fully.
        app.world_mut().entity_mut(root).remove::<UiOpacity>();
        app.update();
        assert!((background_alpha(&app, child) - 1.0).abs() < 1e-4);
        let outline = *app.world().get::<Outline>(child).expect("outline");
        assert!((outline.color.to_srgba().alpha - 1.0).abs() < 1e-4);
        assert!((outline.color.to_srgba().blue - 1.0).abs() < 1e-4);
        let shadow = app.world().get::<BoxShadow>(child).expect("shadow").clone();
        let first = shadow.0.first().expect("first shadow layer");
        assert!((first.color.to_srgba().alpha - 0.8).abs() < 1e-4);
        let second = shadow.0.get(1).expect("second shadow layer");
        assert!((second.color.to_srgba().alpha - 0.4).abs() < 1e-4);
    }

    #[test]
    fn effective_opacity_of_multiplies_the_ancestor_chain() {
        // Nested `RenderOpacity` layers composite multiplicatively
        // (`rendering/proxy_box.dart:886`): 0.5 inside 0.4 resolves to 0.2,
        // and a subtree without any `UiOpacity` ancestor stays at 1.0.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let (leaf, plain_child) = {
            let mut commands = app.world_mut().commands();
            let root = commands.spawn(UiOpacity(0.5)).id();
            let mid = commands.spawn((UiOpacity(0.4), ChildOf(root))).id();
            let leaf = commands.spawn(ChildOf(mid)).id();
            let plain_root = commands.spawn_empty().id();
            let plain_child = commands.spawn(ChildOf(plain_root)).id();
            app.world_mut().flush();
            (leaf, plain_child)
        };

        let results = Arc::new(Mutex::new((0.0_f32, 0.0_f32)));
        let sink = Arc::clone(&results);
        app.add_systems(
            Update,
            move |parents: Query<&ChildOf>, opacities: Query<&UiOpacity>| {
                let leaf_factor = effective_opacity_of(leaf, &parents, &opacities);
                let plain_factor = effective_opacity_of(plain_child, &parents, &opacities);
                *sink.lock().expect("result slot") = (leaf_factor, plain_factor);
            },
        );
        app.update();

        let (leaf_factor, plain_factor) = *results.lock().expect("result slot");
        assert!((leaf_factor - 0.2).abs() < 1e-4, "0.5 * 0.4 = 0.2");
        assert!((plain_factor - 1.0).abs() < 1e-4, "no opacity ancestor");
    }
}
