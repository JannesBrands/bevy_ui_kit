//! Split buttons: a primary action beside a menu trigger, with the anchored
//! [`Md3Menu`](crate::components::selection::Md3Menu) the trigger toggles.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Query};
use bevy::prelude::{AlignItems, FlexDirection, Node, Val};

use crate::components::selection::{Md3Menu, Md3MenuItem, Md3MenuState};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::Md3IconId;
use crate::core::events::{Activate, Md3Toggled};
use crate::core::states::Md3Disabled;
use crate::foundations::theme::Md3Theme;

use crate::components::actions::buttons::{
    MIN_ACTION_TARGET_DP, Md3ActionPaintedSurface, Md3ButtonShape, Md3ButtonSize, Md3ButtonStyle,
    Md3ButtonVariant, Md3CommonButton, Md3IconButton, Md3IconButtonVariant,
};

/// Base size the split-label advance tables were measured at, in dp.
const SPLIT_LABEL_BASE_DP: f32 = 14.0;

/// Minimum width of the M3 baseline common button, in dp.
///
/// Mirrors `common_button_extent` in the buttons module (the gallery
/// reference keeps the baseline floor at 64 dp while every expressive
/// tier sizes down to the 48 dp target floor).
const SPLIT_BASELINE_MIN_WIDTH_DP: f32 = 64.0;

/// Linear (unhinted) Inter advances at weight 500, 14 sp base, in dp,
/// indexed by `code point - 32` for ASCII 32..=126 (<code>' '..='~'</code>).
///
/// Measured from the shipped `Inter-Variable.ttf` advances: Flutter's
/// `TextPainter` intrinsic width is the unhinted advance sum, while Bevy's
/// hinted text layout rounds every glyph advance up to the pixel grid,
/// inflating an auto-width common button by roughly 1-1.5 dp per label.
///
/// The weight-400 table below is the same measurement at regular weight (it
/// matches the segmented-button table, which was measured at that weight);
/// the 500 table covers the label/title tiers split buttons actually paint
/// with.
const SPLIT_LABEL_ADVANCE_W500_DP: [f32; 95] = [
    3.73, 4.26, 6.92, 8.94, 9.04, 13.90, 9.15, 4.38, 5.16, 5.16, 7.29, 9.34, 4.25, 6.47, 4.25,
    5.17, 9.04, 5.81, 8.63, 8.78, 9.19, 8.44, 8.82, 8.00, 8.81, 8.82, 4.25, 4.42, 9.34, 9.34, 9.34,
    7.38, 13.75, 9.93, 9.19, 10.27, 10.10, 8.44, 8.25, 10.47, 10.42, 3.81, 8.05, 9.62, 7.92, 12.78,
    10.59, 10.73, 8.98, 10.76, 9.07, 9.04, 9.14, 10.36, 9.93, 14.04, 9.81, 9.75, 8.97, 5.16, 5.17,
    5.16, 6.67, 6.48, 4.72, 7.95, 8.65, 8.08, 8.65, 8.22, 5.31, 8.67, 8.42, 3.53, 3.53, 7.83, 3.53,
    12.43, 8.42, 8.46, 8.65, 8.65, 5.41, 7.54, 4.76, 8.42, 8.05, 11.61, 7.80, 8.05, 7.83, 6.17,
    4.84, 6.17, 9.34,
];

/// Linear (unhinted) Inter advances at weight 400, 14 sp base, in dp.
/// See [`SPLIT_LABEL_ADVANCE_W500_DP`].
const SPLIT_LABEL_ADVANCE_W400_DP: [f32; 95] = [
    3.94, 4.03, 6.52, 8.87, 8.98, 13.75, 9.02, 4.20, 5.11, 5.11, 7.01, 9.26, 4.03, 6.44, 4.03,
    5.04, 8.83, 5.69, 8.54, 8.65, 9.04, 8.31, 8.68, 7.92, 8.66, 8.68, 4.03, 4.22, 9.26, 9.26, 9.26,
    7.16, 13.52, 9.66, 9.16, 10.23, 10.10, 8.42, 8.26, 10.45, 10.40, 3.76, 7.99, 9.41, 7.92, 12.65,
    10.55, 10.71, 8.94, 10.71, 9.01, 8.98, 9.04, 10.42, 9.66, 13.79, 9.55, 9.50, 8.80, 5.11, 5.04,
    5.11, 6.60, 6.38, 4.52, 7.86, 8.57, 8.00, 8.57, 8.16, 5.18, 8.59, 8.28, 3.39, 3.39, 7.68, 3.39,
    12.26, 8.27, 8.39, 8.57, 8.57, 5.27, 7.39, 4.58, 8.28, 7.87, 11.46, 7.64, 7.87, 7.73, 5.97,
    4.66, 5.97, 9.26,
];

/// Unhinted advance of one glyph at the 14 sp base size, in dp.
fn split_label_advance_dp(ch: char, weight500: bool) -> f32 {
    let code = ch as u32;
    if (32..=126).contains(&code) {
        let index = (code - 32) as usize;
        return if weight500 {
            SPLIT_LABEL_ADVANCE_W500_DP[index]
        } else {
            SPLIT_LABEL_ADVANCE_W400_DP[index]
        };
    }
    super::segmented::segmented_fallback_advance_em(ch) * SPLIT_LABEL_BASE_DP
}

/// Unhinted width of a split-button label at `label_size` dp.
///
/// Button labels carry no letter-spacing in the gallery styles this
/// mirrors (the Flutter `TextStyle` sets family/size/weight only), so
/// the width is the plain advance sum scaled from the 14 sp base —
/// the same intrinsic width Flutter's `TextPainter` reports.
fn split_label_width_dp(label: &str, label_size: f32, weight500: bool) -> f32 {
    let base: f32 = label
        .chars()
        .map(|ch| split_label_advance_dp(ch, weight500))
        .sum();
    base * label_size / SPLIT_LABEL_BASE_DP
}

/// Explicit painted width of a split-button primary half, in dp.
///
/// Flutter sizes the primary to its intrinsic width (unhinted text advances
/// plus horizontal padding, the 1 dp outline sitting inside that padding), so
/// the width is fractional.
///
/// Bevy layout snaps node sizes to whole pixels, so the closest
/// representation is the same fractional width: it rounds to the nearest
/// pixel instead of the hinted measurement's round-up, which otherwise
/// accumulates about a pixel per button across a wrap row of split buttons.
/// The minimum-width floor mirrors `common_button_extent`.
fn split_primary_width_dp(
    theme: &Md3Theme,
    size: Md3ButtonSize,
    label: &str,
    has_icon: bool,
) -> f32 {
    let style = size.label_token().style();
    let label_size = theme.scaled_sp(style.size_sp);
    let mut content = split_label_width_dp(label, label_size, style.weight >= 500);
    if has_icon {
        content += size.icon_size_dp() + size.icon_label_gap_dp();
    }
    let min_width = if matches!(size, Md3ButtonSize::Baseline) {
        SPLIT_BASELINE_MIN_WIDTH_DP
    } else {
        MIN_ACTION_TARGET_DP
    };
    f32::mul_add(2.0, size.horizontal_padding_dp(), content).max(min_width)
}

/// Pins an action root's *painted* width to `width_dp`, deferred so the
/// spawned subtree keeps every other surface/live-sync field untouched.
/// Since md-buttons WP-2 the pickable root is only the tap-target
/// footprint and hugs the painted box, so pinning the root would leave
/// the painted surface at its auto width.
fn pin_painted_width(commands: &mut Commands, root: Entity, width_dp: f32) {
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        let painted = world
            .get::<Md3ActionPaintedSurface>(root)
            .map_or(root, |marker| marker.painted);
        if let Some(mut node) = world.get_mut::<Node>(painted) {
            node.width = Val::Px(width_dp);
        }
    });
}

/// The open/closed state of a [`SplitButton`] menu.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SplitButtonState {
    /// Whether the anchored menu is open.
    pub menu_open: bool,
}

/// A button with a primary action and an adjacent menu trigger.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct SplitButton {
    /// Visual emphasis shared by both halves.
    pub variant: Md3ButtonVariant,
    /// Size tier.
    pub size: Md3ButtonSize,
    /// The primary action entity.
    pub primary: Entity,
    /// The menu trigger entity.
    pub trigger: Entity,
    /// The anchored menu entity, when the split button spawned one.
    pub menu: Option<Entity>,
    /// Whether both halves ignore activation.
    pub disabled: bool,
}

/// Fluent builder for [`SplitButton`].
#[derive(Debug, Clone, PartialEq)]
pub struct Md3SplitButton {
    /// The component produced by the builder.
    pub spec: SplitButton,
    minimum_height_dp: Option<f32>,
    label: Option<String>,
    icon: Option<Md3IconId>,
    menu_open: bool,
    items: Vec<Md3MenuItem>,
}

impl Md3SplitButton {
    /// Starts a filled split button labelled `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            spec: SplitButton {
                variant: Md3ButtonVariant::Filled,
                size: Md3ButtonSize::Medium,
                primary: Entity::PLACEHOLDER,
                trigger: Entity::PLACEHOLDER,
                menu: None,
                disabled: false,
            },
            minimum_height_dp: None,
            label: Some(label.into()),
            icon: None,
            menu_open: false,
            items: Vec::new(),
        }
    }

    /// Sets the visual emphasis.
    #[must_use]
    pub const fn variant(mut self, variant: Md3ButtonVariant) -> Self {
        self.spec.variant = variant;
        self
    }

    /// Sets the size tier.
    #[must_use]
    pub const fn size(mut self, size: Md3ButtonSize) -> Self {
        self.spec.size = size;
        self
    }

    /// Overrides the primary half's painted height in logical pixels,
    /// mirroring a Flutter `ButtonStyle.minimumSize` height (the gallery
    /// split-button demo paints at the 48 dp-clamped hit height). The
    /// trigger keeps its hit-target-sized icon-button box.
    #[must_use]
    pub const fn minimum_height_dp(mut self, height_dp: f32) -> Self {
        self.minimum_height_dp = Some(height_dp);
        self
    }

    /// Sets the leading icon of the primary action.
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the initial menu state.
    #[must_use]
    pub const fn menu_open(mut self, open: bool) -> Self {
        self.menu_open = open;
        self
    }

    /// Adds one entry to the anchored menu the trigger toggles.
    #[must_use]
    pub fn item(mut self, item: Md3MenuItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds several entries to the anchored menu.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = Md3MenuItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Sets the disabled state for both halves.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.spec.disabled = disabled;
        self
    }

    /// Spawns the split button under `parent` and returns the container.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let variant = self.spec.variant;
        let size = self.spec.size;
        let disabled = self.spec.disabled;
        let minimum_height_dp = self.minimum_height_dp;
        // The primary half rounds against its painted height; the icon
        // trigger rounds against its hit-target-sized box.
        let primary_radius = minimum_height_dp.map_or_else(
            || Md3ButtonShape::Round.corner_radius_dp(size),
            |height| height * 0.5,
        );
        let trigger_radius = Md3ButtonShape::Round.icon_button_corner_radius_dp(size);

        let root = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(2.0),
                    ..Node::default()
                },
                Md3SplitButtonState {
                    menu_open: self.menu_open,
                },
                Md3A11yMeta::new(Md3A11yRole::Generic),
                // The primary action carries the visible label and its own
                // `ThemeElevation`; the container is a semantic grouping only.
                // Flutter's split button raises only the `ElevatedButton` half,
                // so the container and the trigger stay flat (the elevated
                // trigger still paints the primary's container colour so
                // the two halves dock onto one surface, see below).
                ChildOf(parent),
            ))
            .id();

        // The primary paints at its Flutter intrinsic width (see
        // `split_primary_width_dp`), applied to the spawned button's
        // node below; computing it here keeps the label borrow ahead
        // of the builder's move.
        let primary_width_dp = split_primary_width_dp(
            theme,
            size,
            self.label.as_deref().unwrap_or_default(),
            self.icon.is_some(),
        );
        let mut primary_builder = Md3CommonButton::new(self.label.unwrap_or_default())
            .variant(variant)
            .size(size)
            .disabled(disabled);
        if let Some(height) = minimum_height_dp {
            primary_builder = primary_builder.minimum_height_dp(height);
        }
        if let Some(icon) = self.icon {
            primary_builder = primary_builder.icon(icon);
        }
        let primary = primary_builder.spawn_with_layout(
            commands,
            root,
            theme,
            [primary_radius, 0.0, 0.0, primary_radius],
        );
        // Pin the primary to its intrinsic fractional width (see
        // `split_primary_width_dp`): the auto width would come from
        // the hinted text measurement and round every split button
        // up by over a pixel.
        pin_painted_width(commands, primary, primary_width_dp);

        let trigger_variant = match variant {
            Md3ButtonVariant::Filled => Md3IconButtonVariant::Filled,
            Md3ButtonVariant::Tonal => Md3IconButtonVariant::Tonal,
            Md3ButtonVariant::Outlined => Md3IconButtonVariant::Outlined,
            Md3ButtonVariant::Elevated | Md3ButtonVariant::Text => Md3IconButtonVariant::Standard,
        };
        // The Dart trigger style is an explicit fixed size, not the
        // framework icon-button default: `minimumSize`/`fixedSize`
        // `Size(48, hitHeight)` with zero padding (`actions.dart` ›
        // `_SplitButton.triggerStyle`), so the trigger paints the full hit
        // height at 48 dp wide and rounds at half the hit height
        // (`trigger_radius` above). The standard trigger used for the
        // elevated/text variants keeps the same hit-target box, matching
        // the Dart style applied to a plain `IconButton` there — but it
        // docks onto the primary half with a painted container instead of
        // floating transparently (audit A08-1): elevated triggers paint
        // the primary's `surfaceContainerLow` container, text triggers
        // paint `secondaryContainer`, both flat (level 0) like the Dart
        // trigger. A disabled trigger carries no tooltip (audit A08-2):
        // hovering it must not promise the menu activation the disabled
        // state ignores.
        let scheme = theme.color_scheme();
        let mut trigger_builder = Md3IconButton::new(Md3IconId::ArrowDropDown)
            .variant(trigger_variant)
            .size(size)
            .painted_height_dp(size.hit_target_dp())
            .painted_width_dp(48.0)
            .label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::OpenMenu))
            .disabled(disabled);
        if !disabled {
            trigger_builder = trigger_builder
                .tooltip(md3_builtin_label(&theme.locale, Md3BuiltInLabel::OpenMenu));
            let docking_color = match variant {
                Md3ButtonVariant::Elevated => Some(
                    scheme.color(crate::foundations::color::SemanticToken::SurfaceContainerLow),
                ),
                Md3ButtonVariant::Text => {
                    Some(scheme.color(crate::foundations::color::SemanticToken::SecondaryContainer))
                }
                Md3ButtonVariant::Filled | Md3ButtonVariant::Tonal | Md3ButtonVariant::Outlined => {
                    None
                }
            };
            if let Some(docking_color) = docking_color {
                trigger_builder =
                    trigger_builder.style(Md3ButtonStyle::empty().background_color(docking_color));
            }
        }
        let trigger = trigger_builder.spawn_with_layout(
            commands,
            root,
            theme,
            [0.0, trigger_radius, trigger_radius, 0.0],
        );
        commands
            .entity(trigger)
            .observe(on_split_menu_trigger_activate);

        // The anchored menu the trigger toggles: spawned hidden (or open when
        // the builder asked for it) exactly like a dropdown's menu, and kept
        // in sync with `Md3SplitButtonState` by the trigger observer and
        // `sync_split_button_system`.
        let mut menu_builder = Md3Menu::new().items(self.items).dropdown(trigger);
        if self.menu_open {
            menu_builder = menu_builder.opened();
        }
        if disabled {
            menu_builder = menu_builder.disabled();
        }
        let menu = menu_builder.spawn(commands, root, theme);
        // Mirror the initial open state onto the trigger's accessibility
        // `expanded` property (the spawn-time meta carried no expansion).
        let mut trigger_a11y = Md3A11yMeta::new(Md3A11yRole::Button)
            .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::OpenMenu))
            .with_expanded(self.menu_open);
        if disabled {
            trigger_a11y = trigger_a11y.with_disabled();
        }
        commands.entity(trigger).insert(trigger_a11y);

        commands.entity(root).insert(SplitButton {
            primary,
            trigger,
            menu: Some(menu),
            ..self.spec
        });
        if disabled {
            commands.entity(root).insert(Md3Disabled);
        }
        root
    }
}

/// Entity-scoped observer that toggles the split-button menu state.
///
/// Flips [`Md3SplitButtonState::menu_open`], mirrors it into the anchored
/// menu's own open state (visibility follows through the menu display sync)
/// and the trigger's accessibility `expanded` property, then emits
/// [`Md3Toggled`].
fn on_split_menu_trigger_activate(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    split_buttons: Query<&SplitButton>,
    mut states: Query<&mut Md3SplitButtonState>,
    mut menus: Query<&mut Md3MenuState>,
    mut a11ys: Query<&mut Md3A11yMeta>,
    mut commands: Commands,
) {
    let Ok(parent) = parents.get(activate.entity) else {
        return;
    };
    let root = parent.parent();
    let Ok(split) = split_buttons.get(root) else {
        return;
    };
    if split.disabled {
        return;
    }
    let (trigger, menu) = (split.trigger, split.menu);
    let Ok(mut state) = states.get_mut(root) else {
        return;
    };
    state.menu_open.toggle();
    let open = state.menu_open;
    if let Some(menu) = menu
        && let Ok(mut menu_state) = menus.get_mut(menu)
    {
        if open {
            menu_state.open();
        } else {
            menu_state.close();
        }
    }
    if let Ok(mut a11y) = a11ys.get_mut(trigger) {
        a11y.expanded = Some(open);
    }
    commands.trigger(Md3Toggled {
        entity: root,
        selected: open,
    });
}

/// Keeps the anchored menu and trigger `expanded` in sync when
/// [`Md3SplitButtonState`] was mutated directly.
///
/// Registered lazily by `ensure_action_sync_runtime`; the trigger observer
/// writes land here too, so applying the same open state twice is harmless
/// (the menu state is only rewritten when it actually differs).
pub(crate) fn sync_split_button_system(
    changed: Query<(Entity, &Md3SplitButtonState, &SplitButton), Changed<Md3SplitButtonState>>,
    mut menus: Query<&mut Md3MenuState>,
    mut a11ys: Query<&mut Md3A11yMeta>,
) {
    let pending: Vec<(bool, Option<Entity>, Entity)> = changed
        .iter()
        .map(|(_, state, split)| (state.menu_open, split.menu, split.trigger))
        .collect();
    for (open, menu, trigger) in pending {
        if let Some(menu) = menu
            && let Ok(mut menu_state) = menus.get_mut(menu)
            && menu_state.open != open
        {
            if open {
                menu_state.open();
            } else {
                menu_state.close();
            }
        }
        if let Ok(mut a11y) = a11ys.get_mut(trigger)
            && a11y.expanded != Some(open)
        {
            a11y.expanded = Some(open);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{split_label_width_dp, split_primary_width_dp};
    use crate::components::actions::buttons::Md3ButtonSize;
    use crate::foundations::theme::Md3Theme;

    fn assert_close(actual: f32, expected: f32, tolerance: f32, what: &str) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "{what}: expected {expected} +/- {tolerance}, got {actual}"
        );
    }

    #[test]
    fn split_label_widths_match_unhinted_inter_advances() {
        // Unhinted Inter sums (the widths Flutter's TextPainter
        // reports for the gallery's split labels): no kerning pairs
        // in these words, so the table sums are exact.
        assert_close(
            split_label_width_dp("Split", 16.0, true),
            33.73,
            0.1,
            "Split@16w500",
        );
        assert_close(
            split_label_width_dp("Disabled", 16.0, true),
            66.49,
            0.1,
            "Disabled@16w500",
        );
        assert_close(
            split_label_width_dp("Small", 14.0, true),
            36.48,
            0.1,
            "Small@14w500",
        );
        assert_close(
            split_label_width_dp("Medium", 16.0, true),
            61.76,
            0.1,
            "Medium@16w500",
        );
        // Headline tier paints at weight 400 (24 sp).
        assert_close(
            split_label_width_dp("Large", 24.0, false),
            64.8,
            0.25,
            "Large@24w400",
        );
    }

    #[test]
    fn split_primary_widths_match_flutter_intrinsics() {
        let theme = Md3Theme::default();
        // Medium tier (24 dp padding per side): the gallery's
        // variant-row primaries.
        assert_close(
            split_primary_width_dp(&theme, Md3ButtonSize::Medium, "Split", false),
            81.73,
            0.15,
            "medium Split",
        );
        assert_close(
            split_primary_width_dp(&theme, Md3ButtonSize::Medium, "Disabled", false),
            114.49,
            0.15,
            "medium Disabled",
        );
        // Size tiers: small (16 dp padding, 14 sp) and large
        // (48 dp padding, 24 sp at weight 400; the singles sum
        // over-reads the kerned word by ~0.4 dp).
        assert_close(
            split_primary_width_dp(&theme, Md3ButtonSize::Small, "Small", false),
            68.48,
            0.15,
            "small Small",
        );
        assert_close(
            split_primary_width_dp(&theme, Md3ButtonSize::Large, "Large", false),
            160.8,
            0.25,
            "large Large",
        );
        // An icon widens the content box by icon size plus gap
        // (24 + 8 at the medium tier).
        assert_close(
            split_primary_width_dp(&theme, Md3ButtonSize::Medium, "Split", true),
            81.73 + 32.0,
            0.15,
            "medium Split with icon",
        );
        // The minimum-width floor wins for empty labels.
        assert_close(
            split_primary_width_dp(&theme, Md3ButtonSize::Baseline, "", false),
            64.0,
            0.01,
            "baseline floor",
        );
        assert_close(
            split_primary_width_dp(&theme, Md3ButtonSize::Medium, "", false),
            48.0,
            0.01,
            "medium floor",
        );
    }
}
