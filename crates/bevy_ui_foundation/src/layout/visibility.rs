//! `Offstage` and `Visibility`.

use crate::a11y::{BlockSemanticsNode, ExcludeSemanticsNode};
use crate::core::{AnyUiElement, IntoUiElement, MAX_ANCESTOR_WALK, ParentElement, Styled, UiStyle};
use crate::display::{EffectiveOpacity, UiOpacity};
use bevy::camera::visibility::Visibility as BevyVisibility;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::ui::{Display, Node, Val};
use bevy_a11y::AccessibilityNode;

/// Excludes the carrying subtree from keyboard focus (Flutter's
/// `ExcludeFocus`, `widgets/focus_scope.dart`).
///
/// This is the shared marker the indexed-stack runtime stamps on
/// non-selected children (`layout/runtime_stack.rs`, WP-8/C18 — Flutter
/// wraps hidden indexed children in `ExcludeFocus`,
/// `widgets/indexed_stack.dart:453`) and that [`Visibility`] stamps on
/// hidden subtrees without `maintain_focusability` (WP-21-3/C-06 —
/// Flutter wraps every hidden child in
/// `ExcludeFocus(excluding: !visible && !maintainFocusability)`,
/// `widgets/indexed_stack.dart:453`). Presence is the whole contract:
/// `sync_focus_excluded_system` (`input/focus_tree.rs`) makes the
/// foundation focus scope skip marked subtrees in traversal, refuses
/// their surfaces focus, and clears an `InputFocus` held inside one.
/// Bevy's native `TabNavigationPlugin` does not read the marker —
/// under it the scope stays a mirror and this sync clears the mirrored
/// pair (the documented boundary from WP-9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct FocusExcluded;

/// Flutter's `TickerMode` state for a subtree (WP-21-3/C-06; gated by
/// WP-26-4/C-L16, muted accrual WP-27-3/ANIM-15).
///
/// [`Visibility`] stamps this on its root in exactly the branch
/// Flutter wraps in `TickerMode(enabled: visible)` — `maintainState`
/// without `maintainSize` or `maintainAnimation`
/// (`widgets/indexed_stack.dart:464-468`) — with [`Self::enabled`]
/// carrying the `visible` flag. Hero flights stamp it on content
/// hidden in place while the shuttle flies, and overlay occlusion
/// stamps it on paused entries (`motion/step/switchers.rs`,
/// `input/portal/entries.rs`). Hosts can stamp it directly or spawn
/// the [`TickerMode`] widget, which carries the same marker.
///
/// The motion step systems gate on this marker via
/// [`TickerGate::allows`]: the effective mode of an entity is the
/// logical AND over the entity itself and every `TickerModeNode`
/// ancestor (Flutter's `TickerModeData.enabled`,
/// `widgets/ticker_provider.dart`) — a nested `enabled: true` never
/// re-enables ticking inside a disabled ancestor. While disabled
/// the gate mutes exactly like a Flutter ticker
/// (`widgets/ticker_provider.dart:42-44`, `scheduler/ticker.dart`):
/// elapsed time keeps accruing into every animated state
/// (controllers through `AnimationControllerState::muted`'s
/// buffer, timed curves through their muted accrual, springs
/// through their exact analytic step), but no property is written
/// and no completion/status event fires until re-enabled. The
/// resume step therefore jumps to the current wall-clock position
/// — or lands the run outright if the mute outlasted it — instead
/// of resuming a frozen intermediate. The gate precedes the
/// controller's own `muted` flag only in the sense that both feed
/// the same accrual buffer: time under a disabled gate accrues
/// even into a controller that is not itself muted, and a manually
/// muted controller under an enabled gate behaves identically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct TickerModeNode {
    /// Whether animations in the subtree may advance (`TickerMode.enabled`).
    pub enabled: bool,
}

/// Whether motion may advance for `entity` under the `TickerMode`
/// gate (WP-26-4/C-L16): `false` iff the entity itself or any
/// `ChildOf` ancestor carries [`TickerModeNode`] with
/// `enabled == false` (the logical AND of Flutter's
/// `TickerModeData.enabled`); no marker anywhere means enabled, the
/// Flutter default. The walk is bounded by
/// [`MAX_ANCESTOR_WALK`](crate::core::MAX_ANCESTOR_WALK): a corrupt
/// hierarchy cycle (or a chain deeper than the bound) never reaches
/// a root, so it degrades to muted rather than enabled — a subtree
/// whose ancestry cannot be proven enabled does not tick
/// (WP-27-3/ANIM-15).
#[must_use]
fn ticker_mode_enabled_for(
    parents: &Query<&ChildOf>,
    tickers: &Query<&TickerModeNode>,
    entity: Entity,
) -> bool {
    let mut current = Some(entity);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            return true;
        };
        if tickers.get(entity).is_ok_and(|mode| !mode.enabled) {
            return false;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    // Reached only when the bound ran out mid-chain: the root was
    // not reached within the walk, so enabledness is unproven.
    // A chain of exactly the bound length ends with `current`
    // already `None` here and counts as reaching the root.
    current.is_none()
}

/// The two queries the `TickerMode` gate needs, as one system
/// parameter (WP-26-4/C-L16).
///
/// Bundling them keeps every motion step system one parameter wider
/// instead of two — `step_text_styles` already sits at Bevy's
/// system-parameter limit, where two extra queries would not
/// compile. Public because the host-registered
/// `step_animation_values_system` carries it; hosts adding that
/// system never need to name the type.
#[derive(bevy::ecs::system::SystemParam)]
pub struct TickerGate<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    tickers: Query<'w, 's, &'static TickerModeNode>,
}

impl TickerGate<'_, '_> {
    /// Whether motion may advance for `entity` (see the
    /// [`TickerModeNode`] gate docs).
    #[must_use]
    pub fn allows(&self, entity: Entity) -> bool {
        ticker_mode_enabled_for(&self.parents, &self.tickers, entity)
    }
}

/// Establishes the `TickerMode` for its subtree (Flutter's
/// `TickerMode`, `widgets/ticker_provider.dart:25-53`;
/// WP-27-3/C-L16, ANIM-15).
///
/// Spawns a root carrying [`TickerModeNode`] with the requested
/// `enabled` flag, so every motion step system mutes or unmutes the
/// wrapped subtree through [`TickerGate::allows`]: while disabled,
/// elapsed time keeps accruing into the wrapped animations but no
/// writes or completion/status events fire, and re-enabling jumps
/// each animation to its wall-clock position (Flutter's muted
/// ticker — animations are "not paused, they just don't call their
/// callbacks", `widgets/ticker_provider.dart:42-44`). The effective
/// mode is the logical AND over this widget and every `TickerMode`
/// ancestor (a nested `enabled: true` never re-enables inside a
/// disabled ancestor), matching `TickerModeData.enabled`. Toggling
/// is a runtime flip of the root's [`TickerModeNode`], not a
/// respawn.
///
/// `force_frames` mirrors Flutter's `TickerMode.forceFrames`
/// (tickers forcing frames even when none would be scheduled,
/// `ticker_provider.dart:47-53`) as a documented Bevy no-op: Bevy
/// drives `Update` every frame regardless of ticker activity, so
/// there is no idle scheduler to force frames into. The builder is
/// kept for API parity; the flag is accepted and ignored at spawn.
pub struct TickerMode {
    style: UiStyle,
    enabled: bool,
    force_frames: bool,
    children: Vec<AnyUiElement>,
}

impl TickerMode {
    /// Creates a ticker-mode scope requesting `enabled` for its
    /// subtree (Flutter's required `TickerMode.enabled`).
    #[must_use]
    pub fn new(enabled: bool) -> Self {
        Self {
            style: UiStyle::default(),
            enabled,
            force_frames: false,
            children: Vec::new(),
        }
    }

    /// Sets whether tickers in the subtree may tick (builder form of
    /// the [`Self::new`] flag).
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets `forceFrames` (Flutter's `TickerMode.forceFrames`):
    /// accepted for API parity and a documented no-op in Bevy (see
    /// the type docs).
    #[must_use]
    pub const fn force_frames(mut self, force_frames: bool) -> Self {
        self.force_frames = force_frames;
        self
    }
}

impl Default for TickerMode {
    fn default() -> Self {
        Self::new(true)
    }
}

impl Styled for TickerMode {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for TickerMode {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for TickerMode {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            enabled,
            force_frames,
            children,
        } = self;
        // Flutter's `forceFrames` asks the scheduler to run frames
        // even while idle; Bevy's `Update` runs unconditionally, so
        // the flag has no runtime effect here (documented no-op).
        let _ = force_frames;
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert(TickerModeNode { enabled });
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Hides its child without laying it out, equivalent to Flutter's `Offstage`.
///
/// `offstage == true` maps to [`Display::None`], which removes the subtree from
/// layout, painting, and hit-testing, and marks the root hidden for AccessKit
/// (mirroring [`Visibility`]'s hidden-subtree handling) so assistive
/// technology never announces the offstage content. Flutter's offstage
/// children still receive focus and run animations; Bevy systems continue to
/// run on the entities, but there is no layout-driven input handling while
/// hidden.
pub struct Offstage {
    style: UiStyle,
    hidden: bool,
    children: Vec<AnyUiElement>,
}

impl Offstage {
    /// Creates an offstage container that hides its child (Flutter's default).
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle::default(),
            hidden: true,
            children: Vec::new(),
        }
    }

    /// Sets whether the child is offstage.
    #[must_use]
    pub const fn offstage(mut self, offstage: bool) -> Self {
        self.hidden = offstage;
        self
    }
}

impl Default for Offstage {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Offstage {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Offstage {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Offstage {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            hidden,
            children,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        if hidden {
            // Flutter's `RenderOffstage` still participates in layout as a
            // zero-size item (`sizedByParent` yields the smallest
            // constraints), so flex spacing around it still applies; only
            // the subtree is removed from layout/paint. Mirror that with a
            // `Display::None` wrapper inside a normal root: the root sizes
            // to zero loose (and fills tight/stretched allocations), while
            // `Display::None` on the root itself would collapse flex gaps
            // around the slot.
            let wrapper = commands
                .spawn((
                    Node {
                        display: Display::None,
                        ..Node::default()
                    },
                    ChildOf(root),
                ))
                .id();
            // AccessKit drops hidden nodes together with their subtree,
            // matching Flutter's default of hiding offstage semantics (and
            // the `Visibility` path below).
            let mut accessibility = AccessibilityNode::default();
            accessibility.0.set_hidden();
            commands.entity(root).insert(accessibility);
            for child in children {
                child.spawn_into(commands, Some(wrapper));
            }
        } else {
            for child in children {
                child.spawn_into(commands, Some(root));
            }
        }
        root
    }
}

/// Controls whether a child is visible, mirroring Flutter's `Visibility`.
///
/// The `maintain_*` flags follow Flutter's semantics
/// (`widgets/indexed_stack.dart:246-276,452-476`; the flag hierarchy is
/// mirrored with debug asserts at spawn, WP-21-3/C-06):
/// - everything `false` (the default): an invisible child is replaced by
///   [`Self::replacement`] (a zero-sized box by default) and is not spawned at
///   all;
/// - `maintain_state`: the child stays alive but is removed from layout via
///   [`Display::None`] (Flutter's `Offstage` path); without
///   `maintain_animation` the root additionally carries a
///   [`TickerModeNode`] with `enabled == visible` (Flutter's
///   `TickerMode` wrap — the motion step systems gate on it, see the
///   marker's docs);
/// - `maintain_size`: the child keeps its layout slot and is made fully
///   transparent through [`UiOpacity`]; unless `maintain_interactivity`
///   is set the root also gets Bevy's `Visibility::Hidden` (the picking
///   backend skips inherited invisibility subtree-wide, like the
///   indexed stack — a root-level `Pickable::IGNORE` alone left
///   descendants clickable) and `Pickable::IGNORE`;
/// - `maintain_semantics`: a hidden but laid-out child keeps its accessibility
///   semantics; otherwise the hidden subtree is marked hidden for AccessKit;
/// - `maintain_focusability`: a hidden child keeps keyboard focusability;
///   otherwise the root carries [`FocusExcluded`] and the foundation
///   focus scope skips/clears the subtree (Flutter's `ExcludeFocus`).
///
/// In release builds the hierarchy asserts do not fire and
/// `maintain_size` coerces upward to animation and state instead, so
/// the render behavior of a lone `maintain_size(true)` is unchanged.
#[allow(
    clippy::struct_excessive_bools,
    reason = "the fields are independent flags mirroring Flutter's public state API; grouping them into enums would break downstream field access"
)]
pub struct Visibility {
    visible: bool,
    maintain_state: bool,
    maintain_animation: bool,
    maintain_size: bool,
    maintain_semantics: bool,
    maintain_interactivity: bool,
    maintain_focusability: bool,
    style: UiStyle,
    children: Vec<AnyUiElement>,
    replacement: Option<AnyUiElement>,
}

impl Visibility {
    /// Creates a visibility wrapper; `visible == true` renders the child normally.
    #[must_use]
    pub fn new(visible: bool) -> Self {
        Self {
            visible,
            maintain_state: false,
            maintain_animation: false,
            maintain_size: false,
            maintain_semantics: false,
            maintain_interactivity: false,
            maintain_focusability: false,
            style: UiStyle::default(),
            children: Vec::new(),
            replacement: None,
        }
    }

    /// Creates a wrapper equivalent to `Visibility.maintain`: all flags set.
    #[must_use]
    pub fn maintain() -> Self {
        Self::new(true)
            .maintain_state(true)
            .maintain_animation(true)
            .maintain_size(true)
            .maintain_semantics(true)
            .maintain_interactivity(true)
            .maintain_focusability(true)
    }

    /// Sets whether the child is visible.
    #[must_use]
    pub const fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Sets whether the child stays alive while hidden.
    #[must_use]
    pub const fn maintain_state(mut self, maintain: bool) -> Self {
        self.maintain_state = maintain;
        self
    }

    /// Sets whether animations inside the hidden subtree keep running
    /// (Flutter's `maintainAnimation`, requires `maintain_state`).
    /// Without it the `maintain_state` path stamps a
    /// [`TickerModeNode`] with `enabled == visible` on the root and
    /// the motion step systems mute the subtree while it is
    /// disabled: time keeps accruing, writes/events wait, and the
    /// subtree jumps to its wall-clock state on re-show (see
    /// [`TickerModeNode`]).
    #[must_use]
    pub const fn maintain_animation(mut self, maintain: bool) -> Self {
        self.maintain_animation = maintain;
        self
    }

    /// Sets whether the hidden child keeps its layout slot.
    #[must_use]
    pub const fn maintain_size(mut self, maintain: bool) -> Self {
        self.maintain_size = maintain;
        self
    }

    /// Sets whether hidden semantics stay available.
    #[must_use]
    pub const fn maintain_semantics(mut self, maintain: bool) -> Self {
        self.maintain_semantics = maintain;
        self
    }

    /// Sets whether a hidden-but-laid-out child still receives pointer input.
    #[must_use]
    pub const fn maintain_interactivity(mut self, maintain: bool) -> Self {
        self.maintain_interactivity = maintain;
        self
    }

    /// Sets whether a hidden child keeps keyboard focusability
    /// (Flutter's `maintainFocusability`, requires `maintain_state`).
    /// Without it a hidden subtree's root carries [`FocusExcluded`]:
    /// the foundation focus scope skips it in traversal and clears a
    /// focus held inside it.
    #[must_use]
    pub const fn maintain_focusability(mut self, maintain: bool) -> Self {
        self.maintain_focusability = maintain;
        self
    }

    /// Sets the widget spawned in place of the child when it is hidden without
    /// `maintain_state`, mirroring `Visibility.replacement` (default
    /// `SizedBox.shrink`).
    #[must_use]
    pub fn replacement(mut self, replacement: impl IntoUiElement) -> Self {
        self.replacement = Some(AnyUiElement::new(replacement));
        self
    }
}

impl Default for Visibility {
    fn default() -> Self {
        Self::new(true)
    }
}

impl Styled for Visibility {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Visibility {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Visibility {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            visible,
            maintain_state,
            maintain_animation,
            maintain_size,
            maintain_semantics,
            maintain_interactivity,
            maintain_focusability,
            mut style,
            children,
            replacement,
        } = self;

        // Flutter's flag-hierarchy asserts (`indexed_stack.dart:257-276`),
        // mirrored in debug like the `Table` row asserts. Release builds
        // coerce upward instead (below), preserving the render behavior
        // of flag combinations written before the hierarchy was asserted.
        debug_assert!(
            maintain_state || !maintain_animation,
            "Cannot maintain animations if the state is not also maintained."
        );
        debug_assert!(
            maintain_animation || !maintain_size,
            "Cannot maintain size if animations are not maintained."
        );
        debug_assert!(
            maintain_size || !maintain_semantics,
            "Cannot maintain semantics if size is not maintained."
        );
        debug_assert!(
            maintain_size || !maintain_interactivity,
            "Cannot maintain interactivity if size is not maintained."
        );
        debug_assert!(
            maintain_state || !maintain_focusability,
            "Cannot maintain focusability if the state is not also maintained."
        );
        // Upward coercion: `maintain_size` implies animation and state
        // (Flutter's size branch never wraps `TickerMode`). A lone
        // `maintain_focusability` does not coerce state: like Flutter's
        // release build it keeps the replacement path (the debug assert
        // above is the signal to also set `maintain_state`).
        let maintain_animation = maintain_animation || maintain_size;
        let maintain_state = maintain_state || maintain_animation;

        if !visible && !maintain_state {
            // Replacement path: the child is not spawned; Flutter swaps in
            // `replacement` (a zero-sized box by default).
            if let Some(replacement) = replacement {
                return replacement.spawn_into(commands, parent);
            }
            style.width = Val::Px(0.0);
            style.height = Val::Px(0.0);
            return style.spawn_node_entity(commands, parent);
        }
        let root = style.spawn_node_entity(commands, parent);
        // `maintain_state` without `maintain_size` mirrors Flutter's
        // Offstage path: the wrapper stays a zero-size layout participant
        // (flex spacing around it still applies) while the subtree is
        // removed from layout via a `Display::None` inner wrapper.
        let hidden_wrapper = (!visible && !maintain_size).then(|| {
            commands
                .spawn((
                    Node {
                        display: Display::None,
                        ..Node::default()
                    },
                    ChildOf(root),
                ))
                .id()
        });
        if maintain_state && !maintain_size && !maintain_animation {
            // Flutter's `TickerMode(enabled: visible)` wrap for the
            // state-only path (`indexed_stack.dart:465-467`).
            commands
                .entity(root)
                .insert(TickerModeNode { enabled: visible });
        }
        if !visible && !maintain_focusability {
            // Flutter's `ExcludeFocus(excluding: !visible &&
            // !maintainFocusability)` wrap (`indexed_stack.dart:453`):
            // the foundation focus sync skips marked subtrees and
            // clears a focus held inside one.
            commands.entity(root).insert(FocusExcluded);
        }
        if !visible && maintain_size {
            commands
                .entity(root)
                .insert((UiOpacity(0.0), EffectiveOpacity(0.0)));
            if !maintain_interactivity {
                // `IgnorePointer` for the whole subtree: Bevy picking
                // skips inherited `Visibility::Hidden` (layout still
                // runs, as with the indexed stack), which a root-only
                // `Pickable::IGNORE` cannot express for descendants.
                commands
                    .entity(root)
                    .insert((BevyVisibility::Hidden, Pickable::IGNORE));
            }
        }
        if !visible && !maintain_semantics {
            // AccessKit drops hidden nodes together with their subtree, which
            // matches Flutter's default of hiding semantics from assistive
            // technology while `maintainSemantics` keeps them available.
            let mut accessibility = AccessibilityNode::default();
            accessibility.0.set_hidden();
            commands.entity(root).insert(accessibility);
        }
        let parent = hidden_wrapper.unwrap_or(root);
        for child in children {
            child.spawn_into(commands, Some(parent));
        }
        root
    }
}

/// Excludes its subtree from semantics (Flutter's `ExcludeSemantics`).
///
/// The root node is marked hidden for AccessKit — which drops the whole
/// subtree from the presented tree — while layout, painting, and
/// hit-testing are left completely untouched (unlike [`Offstage`], which
/// also removes the subtree from layout via [`Display::None`]).
///
/// The root also carries an [`ExcludeSemanticsNode`] component, so the
/// exclusion is a runtime toggle (WP-16/SEM-04): flipping or removing
/// the component shows/hides the subtree without a respawn, and the
/// merge sync prunes excluded subtrees instead of merging them.
///
/// [`sync_semantics_properties_system`](crate::a11y::sync_semantics_properties_system)
/// preserves the hidden marker across property rewrites, so descendants
/// carrying `SemanticsProperties` stay excluded.
pub struct ExcludeSemantics {
    style: UiStyle,
    excluding: bool,
    children: Vec<AnyUiElement>,
}

impl ExcludeSemantics {
    /// Creates a wrapper that excludes its child from semantics (Flutter's
    /// default).
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle::default(),
            excluding: true,
            children: Vec::new(),
        }
    }

    /// Sets whether the subtree is excluded from semantics.
    #[must_use]
    pub const fn excluding(mut self, excluding: bool) -> Self {
        self.excluding = excluding;
        self
    }
}

impl Default for ExcludeSemantics {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for ExcludeSemantics {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for ExcludeSemantics {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for ExcludeSemantics {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            excluding,
            children,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        // Runtime toggle component (WP-16/SEM-04): the sync owns the
        // hidden flag from here on; hosts flip `excluding` in place.
        commands
            .entity(root)
            .insert(ExcludeSemanticsNode::new(excluding));
        if excluding {
            // Hidden-marker only: no `Display::None` wrapper, so the
            // subtree keeps its layout slot, painting, and picking.
            let mut accessibility = AccessibilityNode::default();
            accessibility.0.set_hidden();
            commands.entity(root).insert(accessibility);
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Blocks semantics painted before it in the same semantic container.
///
/// Flutter's `BlockSemantics` (`basic.dart:8067-8103`) — the
/// modal-barrier case: an open dialog must hide everything behind it
/// from assistive technology while staying interactive itself.
///
/// Spawns a root carrying a [`BlockSemanticsNode`] component; while
/// `blocking` is true the sync hides every semantic entity painted
/// before it in the `Children`-order depth-first paint order of its
/// nearest semantics boundary container (or topmost ancestor), including
/// cousins in earlier sibling subtrees, stopping at the blocker
/// (Flutter `proxy_box.dart:4244-4275`; WP-16/SEM-04 + WP-29-1/SEM-05).
/// Layout, painting, and picking are untouched, and the blocker itself
/// stays exposed. Toggling `blocking` (or removing the component)
/// restores exactly the nodes the blocker hid.
pub struct BlockSemantics {
    style: UiStyle,
    blocking: bool,
    children: Vec<AnyUiElement>,
}

impl BlockSemantics {
    /// Creates a blocker that hides earlier-painted siblings from
    /// assistive technology (Flutter's `blocking = true` default).
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle::default(),
            blocking: true,
            children: Vec::new(),
        }
    }

    /// Sets whether earlier-painted siblings are blocked.
    #[must_use]
    pub const fn blocking(mut self, blocking: bool) -> Self {
        self.blocking = blocking;
        self
    }
}

impl Default for BlockSemantics {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for BlockSemantics {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for BlockSemantics {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for BlockSemantics {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            blocking,
            children,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        commands
            .entity(root)
            .insert(BlockSemanticsNode::new(blocking));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::{ExcludeSemantics, IntoUiElement, Offstage, ParentElement};
    use bevy::app::App;
    use bevy::ui::{Display, Node};
    use bevy_a11y::AccessibilityNode;

    #[test]
    fn offstage_hidden_marks_root_accessibility_hidden() {
        let mut app = App::new();
        let (hidden, visible) = {
            let mut commands = app.world_mut().commands();
            let hidden = Offstage::new().spawn_into(&mut commands, None);
            let visible = Offstage::new()
                .offstage(false)
                .spawn_into(&mut commands, None);
            app.world_mut().flush();
            (hidden, visible)
        };
        assert!(
            app.world()
                .get::<AccessibilityNode>(hidden)
                .is_some_and(|node| node.is_hidden()),
            "an offstage subtree must be hidden from assistive technology"
        );
        assert!(
            app.world()
                .get::<AccessibilityNode>(visible)
                .is_none_or(|node| !node.is_hidden()),
            "an onstage subtree stays exposed to assistive technology"
        );
    }

    #[test]
    fn exclude_semantics_hides_node_without_layout_change() {
        let mut app = App::new();
        let (root, included) = {
            let mut commands = app.world_mut().commands();
            let root = ExcludeSemantics::new()
                .child(Offstage::new().offstage(false))
                .spawn_into(&mut commands, None);
            let included = ExcludeSemantics::new()
                .excluding(false)
                .spawn_into(&mut commands, None);
            app.world_mut().flush();
            (root, included)
        };
        assert!(
            app.world()
                .get::<AccessibilityNode>(root)
                .is_some_and(|node| node.is_hidden()),
            "an excluded subtree root must be hidden from assistive technology"
        );
        assert!(
            app.world()
                .get::<AccessibilityNode>(included)
                .is_none_or(|node| !node.is_hidden()),
            "excluding=false keeps the subtree exposed"
        );
        // Layout is untouched: the root stays a normal flex node (no
        // `Display::None`) and still carries its child.
        assert!(
            app.world()
                .get::<Node>(root)
                .is_some_and(|node| node.display != Display::None),
            "ExcludeSemantics must not remove the subtree from layout"
        );
        assert!(
            app.world()
                .get::<bevy::ecs::hierarchy::Children>(root)
                .is_some_and(|children| !children.is_empty()),
            "the excluded child stays spawned under the root"
        );
    }
}
