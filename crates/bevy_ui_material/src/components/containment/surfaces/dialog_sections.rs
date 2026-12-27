//! `AlertDialog` section paddings and section spawns.
//!
//! Flutter's `AlertDialog` does not pad the dialog surface as a whole: each
//! section (icon, title, content, actions) carries its own padding inside
//! the surface column (`dialog.dart:798-895`), and the M3 actions padding
//! defaults to `EdgeInsets.only(left: 24, right: 24, bottom: 24)`
//! (`dialog.dart:1993`).
//!
//! Until WP-3 this crate instead padded the surface uniformly by 24 dp and
//! separated the sections with a 16 dp row gap, so a title-only dialog
//! ended 24 dp below the title instead of Flutter's 20 dp and the
//! content-to-actions distance was 16 dp instead of 24 dp.
//!
//! The paddings now live on per-section wrapper `Node`s, the surface
//! padding and gap are zero, and [`dialog_section_paddings`] is the single
//! pure table both spawns (string sections and custom content) read.
//!
//! The horizontal scale factor follows Flutter's `_scalePadding`
//! (`dialog.dart:1891-1896`): the text scale is clamped to `1.0..=2.0` and
//! the factor lerps from `1.0` down to `1/3`.
//!
//! Flutter applies it to the left/right edges of every section, to the
//! icon's top edge, to the title's top edge only when there is no icon
//! above it (so the pair keeps a fixed distance), and to the content's top
//! edge only when neither icon nor title precedes it. Bottom edges and the
//! actions padding are never scaled.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) helpers live in a private submodule and are consumed by the sibling dialog module"
)]

use crate::components::actions::buttons::{Md3ButtonIcon, md3_icon_glyph};
use crate::components::containment::{insets_to_rect, spawn_text};
use crate::core::assets::Md3IconId;
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::picking::Pickable;
use bevy::text::{FontSize, Justify, TextColor, TextFont, TextLayout};
use bevy::ui::widget::Text;
use bevy::ui::{AlignItems, FlexDirection, JustifyContent, Node, Val};

/// Dialog horizontal padding at text scale 1.0 (the `_scalePadding` base).
const SECTION_PADDING_DP: f32 = 24.0;

/// Returns Flutter's `_scalePadding` factor for an effective text scale
/// (`dialog.dart:1891-1896`): clamped to `1.0..=2.0`, then lerping from
/// `1.0` down to `1/3`, so 24 dp shrinks to 8 dp at text scale 2.0 and
/// stays there above. Non-finite scales collapse to the unscaled factor.
#[must_use]
pub(crate) const fn dialog_padding_scale_factor(text_scale: f32) -> f32 {
    let clamped = if text_scale.is_finite() {
        if text_scale < 1.0 {
            1.0
        } else if text_scale > 2.0 {
            2.0
        } else {
            text_scale
        }
    } else {
        1.0
    };
    f32::mul_add(-2.0 / 3.0, clamped - 1.0, 1.0)
}

/// Per-section padding overrides of one dialog surface, in dp.
///
/// Mirrors Flutter's `AlertDialog.iconPadding` / `titlePadding` /
/// `contentPadding` / `actionsPadding` (`dialog.dart:428-442,488-512`):
/// each `Some` replaces the corresponding default *before* the
/// `_scalePadding` rule of [`dialog_section_paddings`] runs, exactly like
/// Flutter's `effectivePadding = override ?? default` then per-edge
/// scaling (`dialog.dart:809-817,832-840,864-872`). A `None` edge set
/// keeps the Flutter default for that section.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Md3DialogPaddingOverrides {
    /// `AlertDialog.iconPadding` override.
    pub icon: Option<Md3EdgeInsets>,
    /// `AlertDialog.titlePadding` override.
    pub title: Option<Md3EdgeInsets>,
    /// `AlertDialog.contentPadding` override (the supporting-text
    /// section; an explicit override also pads custom
    /// `spawn_with_content` subtrees, while the unset Flutter `Dialog`
    /// child path stays unpadded).
    pub content: Option<Md3EdgeInsets>,
    /// `AlertDialog.actionsPadding` override (never scaled).
    pub actions: Option<Md3EdgeInsets>,
}

/// Per-section paddings of one dialog surface, in dp.
///
/// A `None` edge set means the section is absent. The values are the
/// Flutter `AlertDialog` defaults (or the [`Md3DialogPaddingOverrides`]
/// replacements) with the `_scalePadding` factor already applied per
/// [`dialog_section_paddings`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Md3DialogSectionPaddings {
    /// Padding around the icon section (`dialog.dart:798-814`).
    pub icon: Option<Md3EdgeInsets>,
    /// Padding around the title section (`dialog.dart:817-844`).
    pub title: Option<Md3EdgeInsets>,
    /// Padding around the content section (`dialog.dart:847-864`); the
    /// 16 dp M3 top edge (M2 used 20 dp, `dialog.dart:849`).
    pub content: Option<Md3EdgeInsets>,
    /// Padding around the actions row (`dialog.dart:1993`): fixed
    /// left/right/bottom 24 dp, never scaled.
    pub actions: Option<Md3EdgeInsets>,
}

/// Resolves the section paddings for the sections a dialog actually has.
///
/// Mirrors the Flutter table (`dialog.dart:798-864,1993`):
///
/// * icon: L/R/T 24 dp (scaled), bottom 16 dp below a title, 0 dp above
///   content without a title, otherwise 24 dp (never scaled);
/// * title: L/R 24 dp (scaled), top 24 dp (scaled) only without an icon,
///   bottom 20 dp only without content;
/// * content: L/R 24 dp (scaled), top 16 dp scaled only when neither icon
///   nor title precedes it, bottom 24 dp;
/// * actions: L/R/B 24 dp, unscaled.
///
/// Full-screen dialogs keep the same table: this builder's full-screen
/// variant still hosts AlertDialog-style icon/title/content/actions
/// sections (the established crate API), while a Flutter
/// `Dialog.fullscreen` page supplied through `spawn_with_content`
/// receives no section padding at all because the host owns that subtree.
#[must_use]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the four independent section-presence flags are the Flutter table inputs (icon/title/content/actions can each be present or absent)"
)]
pub(crate) const fn dialog_section_paddings(
    has_icon: bool,
    has_title: bool,
    has_content: bool,
    has_actions: bool,
    text_scale: f32,
    overrides: Md3DialogPaddingOverrides,
) -> Md3DialogSectionPaddings {
    let scale = dialog_padding_scale_factor(text_scale);

    let icon = if has_icon {
        // `dialog.dart:798-817`: the effective padding (override or the
        // section-dependent default) scales on L/R/T; the bottom edge
        // that separates it from the section below never scales.
        let effective = match overrides.icon {
            Some(effective) => effective,
            None => Md3EdgeInsets::new(
                SECTION_PADDING_DP,
                SECTION_PADDING_DP,
                if has_title {
                    16.0
                } else if has_content {
                    0.0
                } else {
                    SECTION_PADDING_DP
                },
                SECTION_PADDING_DP,
            ),
        };
        Some(Md3EdgeInsets::new(
            effective.top * scale,
            effective.right * scale,
            effective.bottom,
            effective.left * scale,
        ))
    } else {
        None
    };

    let title = if has_title {
        // `dialog.dart:819-844`: L/R scale, the top edge scales only
        // without an icon above it (so the pair keeps a fixed distance),
        // the bottom edge never scales.
        let effective = match overrides.title {
            Some(effective) => effective,
            None => Md3EdgeInsets::new(
                if has_icon { 0.0 } else { SECTION_PADDING_DP },
                SECTION_PADDING_DP,
                if has_content { 0.0 } else { 20.0 },
                SECTION_PADDING_DP,
            ),
        };
        let top = if has_icon {
            effective.top
        } else {
            effective.top * scale
        };
        Some(Md3EdgeInsets::new(
            top,
            effective.right * scale,
            effective.bottom,
            effective.left * scale,
        ))
    } else {
        None
    };

    let content = if has_content {
        // `dialog.dart:847-872`: the M3 effective top edge is 16 dp
        // (`dialog.dart:849`); it scales only at the very top of the
        // stack (neither icon nor title above it), L/R always scale,
        // the bottom edge never does.
        let effective = match overrides.content {
            Some(effective) => effective,
            None => Md3EdgeInsets::new(
                16.0,
                SECTION_PADDING_DP,
                SECTION_PADDING_DP,
                SECTION_PADDING_DP,
            ),
        };
        let top = if has_title || has_icon {
            effective.top
        } else {
            effective.top * scale
        };
        Some(Md3EdgeInsets::new(
            top,
            effective.right * scale,
            effective.bottom,
            effective.left * scale,
        ))
    } else {
        None
    };

    let actions = if has_actions {
        // `dialog.dart:885-889,1993`: the actions padding is never
        // scaled; the override (or the theme's, already folded into the
        // override by the builder) replaces the M3 L/R/B-24 default.
        Some(match overrides.actions {
            Some(actions) => actions,
            None => Md3EdgeInsets::new(
                0.0,
                SECTION_PADDING_DP,
                SECTION_PADDING_DP,
                SECTION_PADDING_DP,
            ),
        })
    } else {
        None
    };

    Md3DialogSectionPaddings {
        icon,
        title,
        content,
        actions,
    }
}

/// Spawns the icon/title sections of a dialog surface, each in a wrapper
/// `Node` carrying its [`Md3DialogSectionPaddings`] entry.
///
/// The wrappers are plain `bevy_ui` nodes: the surface column stretches
/// them full-width and the padding inside each wrapper reproduces
/// Flutter's `Padding` widgets around the sections
/// (`dialog.dart:798-877`).
///
/// The icon wrapper centres its glyph, matching the centred icon above a
/// centred title in Flutter. Both wrappers are intrinsic
/// (`flex_shrink: 0`, WP-21-1/D3): when a height-capped basic dialog
/// shrinks, only the content section gives up height (Flutter's
/// `Flexible` content child, `dialog.dart:920-931`), never the header.
pub(crate) fn spawn_dialog_header_sections(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    icon: Option<Md3IconId>,
    title: Option<String>,
    paddings: Md3DialogSectionPaddings,
) {
    let has_icon = icon.is_some();
    if let Some(icon) = icon {
        // Flutter M3 icon section: `secondary` glyph at the default 24 dp
        // icon size, centred above the title (`dialog.dart` defaults).
        let padding = paddings.icon.unwrap_or_default();
        parent
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: insets_to_rect(padding),
                    flex_shrink: 0.0,
                    ..Node::default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|child| {
                child.spawn((
                    Text::new(md3_icon_glyph(&icon)),
                    // The icon font override only reaches text nodes
                    // carrying this marker; without it the glyph is drawn
                    // with the default text font (tofu box).
                    Md3ButtonIcon { icon },
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(24.0)),
                        ..TextFont::default()
                    },
                    TextColor(theme.color_scheme().color(SemanticToken::Secondary)),
                    Node {
                        width: Val::Px(24.0),
                        height: Val::Px(24.0),
                        flex_shrink: 0.0,
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                ));
            });
    }
    if let Some(title) = title {
        // Flutter centres the title only when an icon sits above it
        // (`textAlign: icon == null ? TextAlign.start : TextAlign.center`,
        // `dialog.dart:843-846`); the wrapper spans the dialog width so the
        // alignment actually has room to act.
        let padding = paddings.title.unwrap_or_default();
        parent
            .spawn(Node {
                padding: insets_to_rect(padding),
                flex_shrink: 0.0,
                justify_content: if has_icon {
                    JustifyContent::Center
                } else {
                    JustifyContent::FlexStart
                },
                ..Node::default()
            })
            .with_children(|child| {
                let text = spawn_text(
                    child,
                    theme,
                    title,
                    SemanticToken::OnSurface,
                    TypeScaleToken::HeadlineSmall,
                );
                if has_icon {
                    // Centre every line of a wrapped title, not only the
                    // text block (`TextAlign.center`).
                    child
                        .commands()
                        .entity(text)
                        .insert(TextLayout::justify(Justify::Center));
                }
            });
    }
}

/// Spawns the supporting-text (content) section in its padded wrapper.
///
/// With `shrinkable` the wrapper is the dialog's flexible content child
/// (WP-21-1/D3, Flutter `Flexible(child: contentWidget)`,
/// `dialog.dart:920-931`): `flex_shrink: 1` with `min_height: 0` lets a
/// height-capped non-scrollable dialog shrink the content instead of
/// pushing the actions off-screen.
///
/// Without it (the scrollable viewport and historical paths) the wrapper
/// keeps the default minimum size.
pub(crate) fn spawn_dialog_supporting_section(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    supporting: Option<String>,
    paddings: Md3DialogSectionPaddings,
    shrinkable: bool,
) {
    if let Some(supporting) = supporting {
        let padding = paddings.content.unwrap_or_default();
        parent
            .spawn(Node {
                padding: insets_to_rect(padding),
                flex_shrink: 1.0,
                min_height: if shrinkable { Val::Px(0.0) } else { Val::Auto },
                ..Node::default()
            })
            .with_children(|child| {
                // Flutter's M3 `contentTextStyle` is `textTheme.bodyMedium`
                // with no colour change (`dialog_defaults_m3.g.dart:42`);
                // the light typography's body colour is `onSurface`
                // (`typography.dart:231-238`), not `onSurfaceVariant`.
                spawn_text(
                    child,
                    theme,
                    supporting,
                    SemanticToken::OnSurface,
                    TypeScaleToken::BodyMedium,
                );
            });
    }
}

/// Spawns the host's custom `spawn_with_content` subtree.
///
/// Flutter's `AlertDialog` pads every `content` widget (`dialog.dart:856-878`):
/// with an explicit `content_padding` override and mounted custom content the
/// subtree rides in the same flexible padded wrapper the supporting-text
/// section uses (`padding` is `Some`; WP-29-1/F39 keeps the wrapper flexible
/// on the full-screen path too, mirroring `Flexible(child: contentWidget)`,
/// `dialog.dart:917-920`).
///
/// Without an override the historical unpadded `Dialog(child:)` path stays
/// (a full-screen page or `SimpleDialog`'s own scroll padding must not be
/// doubled).
pub(crate) fn spawn_dialog_custom_content_section<F>(
    parent: &mut ChildSpawnerCommands<'_>,
    padding: Option<Md3EdgeInsets>,
    flexible: bool,
    content: F,
) where
    F: FnOnce(&mut ChildSpawnerCommands<'_>),
{
    if let Some(padding) = padding {
        parent
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                padding: insets_to_rect(padding),
                flex_shrink: if flexible { 1.0 } else { 0.0 },
                min_height: if flexible { Val::Px(0.0) } else { Val::Auto },
                ..Node::default()
            })
            .with_children(move |section| content(section));
    } else {
        content(parent);
    }
}

/// Spawns all string sections (icon/title/supporting) in order.
///
/// Composition of [`spawn_dialog_header_sections`] and
/// [`spawn_dialog_supporting_section`] with a non-shrinkable content
/// wrapper, for parents that own their own scrolling (the scrollable
/// dialog viewport).
pub(crate) fn spawn_dialog_text_sections(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    icon: Option<Md3IconId>,
    title: Option<String>,
    supporting: Option<String>,
    paddings: Md3DialogSectionPaddings,
) {
    spawn_dialog_header_sections(parent, theme, icon, title, paddings);
    spawn_dialog_supporting_section(parent, theme, supporting, paddings, false);
}

#[cfg(test)]
mod tests {
    use super::{Md3DialogPaddingOverrides, dialog_padding_scale_factor, dialog_section_paddings};
    use crate::core::layout::Md3EdgeInsets;

    const fn insets(top: f32, right: f32, bottom: f32, left: f32) -> Md3EdgeInsets {
        Md3EdgeInsets::new(top, right, bottom, left)
    }

    /// Scaled edges come out of the ⅓ lerp as `7.9999995`, not exactly
    /// `8.0` — compare those with a small tolerance.
    fn assert_insets_close(actual: Option<Md3EdgeInsets>, expected: Md3EdgeInsets) {
        assert!(
            actual.is_some_and(|actual| {
                (actual.top - expected.top).abs() < 1e-4
                    && (actual.right - expected.right).abs() < 1e-4
                    && (actual.bottom - expected.bottom).abs() < 1e-4
                    && (actual.left - expected.left).abs() < 1e-4
            }),
            "got {actual:?}, want Some({expected:?})"
        );
    }

    #[test]
    fn scale_factor_matches_flutter_scale_padding() {
        // `_scalePadding` (`dialog.dart:1891-1896`): clamp 1..2, lerp 1→⅓.
        assert_eq!(dialog_padding_scale_factor(0.5), 1.0);
        assert_eq!(dialog_padding_scale_factor(1.0), 1.0);
        assert!((dialog_padding_scale_factor(1.5) - 2.0 / 3.0).abs() < 1e-6);
        assert!((dialog_padding_scale_factor(2.0) - 1.0 / 3.0).abs() < 1e-6);
        assert!((dialog_padding_scale_factor(3.0) - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(dialog_padding_scale_factor(f32::NAN), 1.0);
    }

    #[test]
    fn icon_only_gets_full_padding_with_unscaled_bottom() {
        // `dialog.dart:798-807`: bottom falls back to 24 without title or
        // content; at text scale 2 only L/R/T shrink (24 → 8).
        let paddings = dialog_section_paddings(
            true,
            false,
            false,
            false,
            1.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_eq!(paddings.icon, Some(insets(24.0, 24.0, 24.0, 24.0)));
        assert_eq!(paddings.title, None);
        assert_eq!(paddings.content, None);
        assert_eq!(paddings.actions, None);

        let scaled = dialog_section_paddings(
            true,
            false,
            false,
            false,
            2.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_insets_close(scaled.icon, insets(8.0, 8.0, 24.0, 8.0));
    }

    #[test]
    fn icon_and_title_stack_without_top_padding_on_title() {
        // `dialog.dart:800-805,825-829`: icon bottom 16, title top 0,
        // title bottom 20 (no content yet).
        let paddings = dialog_section_paddings(
            true,
            true,
            false,
            false,
            1.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_eq!(paddings.icon, Some(insets(24.0, 24.0, 16.0, 24.0)));
        assert_eq!(paddings.title, Some(insets(0.0, 24.0, 20.0, 24.0)));
    }

    #[test]
    fn title_only_scales_the_top_edge() {
        // `dialog.dart:825-832`: without an icon the title owns the scaled
        // 24 dp top edge; bottom is 20 dp with no content.
        let paddings = dialog_section_paddings(
            false,
            true,
            false,
            false,
            1.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_eq!(paddings.title, Some(insets(24.0, 24.0, 20.0, 24.0)));
        let scaled = dialog_section_paddings(
            false,
            true,
            false,
            false,
            2.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_insets_close(scaled.title, insets(8.0, 8.0, 20.0, 8.0));
    }

    #[test]
    fn content_only_scales_its_16dp_top_edge() {
        // `dialog.dart:847-864` (M3): top 16 dp, scaled only when it is the
        // first section; bottom always 24 dp.
        let paddings = dialog_section_paddings(
            false,
            false,
            true,
            false,
            1.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_eq!(paddings.content, Some(insets(16.0, 24.0, 24.0, 24.0)));
        let scaled = dialog_section_paddings(
            false,
            false,
            true,
            false,
            2.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_insets_close(scaled.content, insets(16.0 / 3.0, 8.0, 24.0, 8.0));
    }

    #[test]
    fn all_sections_match_the_flutter_table() {
        // Icon + title + content + actions (`dialog.dart:798-864,1993`):
        // every inter-section distance comes from the section above's
        // bottom or the section below's (unscaled) top edge.
        let paddings = dialog_section_paddings(
            true,
            true,
            true,
            true,
            1.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_eq!(paddings.icon, Some(insets(24.0, 24.0, 16.0, 24.0)));
        assert_eq!(paddings.title, Some(insets(0.0, 24.0, 0.0, 24.0)));
        assert_eq!(paddings.content, Some(insets(16.0, 24.0, 24.0, 24.0)));
        assert_eq!(paddings.actions, Some(insets(0.0, 24.0, 24.0, 24.0)));

        // Actions padding never scales (`dialog.dart:1993`).
        let scaled = dialog_section_paddings(
            true,
            true,
            true,
            true,
            2.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_eq!(scaled.actions, Some(insets(0.0, 24.0, 24.0, 24.0)));
        // Title top stays 0 under an icon even when scaled.
        assert!(scaled.title.is_some_and(|title| title.top.abs() < 1e-6));
        // Content top stays 16 behind a title even when scaled.
        assert!(
            scaled
                .content
                .is_some_and(|content| (content.top - 16.0).abs() < 1e-6)
        );
    }

    #[test]
    fn icon_above_content_without_title_zeroes_icon_bottom() {
        // `dialog.dart:800-805`: belowIsContent with no title → icon
        // bottom 0, content top unscaled 16.
        let paddings = dialog_section_paddings(
            true,
            false,
            true,
            false,
            2.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_insets_close(paddings.icon, insets(8.0, 8.0, 0.0, 8.0));
        assert_insets_close(paddings.content, insets(16.0, 8.0, 24.0, 8.0));
    }

    #[test]
    fn actions_only_and_empty_dialogs() {
        let actions_only = dialog_section_paddings(
            false,
            false,
            false,
            true,
            1.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_eq!(
            actions_only.actions,
            Some(insets(0.0, 24.0, 24.0, 24.0)),
            "M3 actionsPadding is L/R/B 24 (`dialog.dart:1993`)"
        );
        assert_eq!(actions_only.icon, None);
        assert_eq!(actions_only.title, None);
        assert_eq!(actions_only.content, None);

        let empty = dialog_section_paddings(
            false,
            false,
            false,
            false,
            1.0,
            Md3DialogPaddingOverrides::default(),
        );
        assert_eq!(empty, super::Md3DialogSectionPaddings::default());
    }

    #[test]
    fn overrides_replace_defaults_before_scaling() {
        // Flutter applies the override first, then the per-edge
        // `_scalePadding` rules (`dialog.dart:809-872`): at text scale
        // 2.0 (factor ⅓) the icon L/R/T shrink, its bottom never does;
        // the title top stays unscaled under an icon; the content top
        // stays unscaled behind a title.
        let overrides = Md3DialogPaddingOverrides {
            icon: Some(insets(30.0, 21.0, 9.0, 12.0)),
            title: Some(insets(6.0, 24.0, 3.0, 18.0)),
            content: Some(insets(15.0, 24.0, 27.0, 24.0)),
            actions: Some(insets(4.0, 8.0, 12.0, 16.0)),
        };
        let paddings = dialog_section_paddings(true, true, true, true, 2.0, overrides);
        assert_insets_close(paddings.icon, insets(10.0, 7.0, 9.0, 4.0));
        assert_insets_close(paddings.title, insets(6.0, 8.0, 3.0, 6.0));
        assert_insets_close(paddings.content, insets(15.0, 8.0, 27.0, 8.0));
        assert_eq!(paddings.actions, Some(insets(4.0, 8.0, 12.0, 16.0)));

        // Without the sections above them, title/content tops scale too.
        let lone = dialog_section_paddings(false, true, true, false, 2.0, overrides);
        assert_insets_close(lone.title, insets(2.0, 8.0, 3.0, 6.0));
        assert_insets_close(lone.content, insets(15.0, 8.0, 27.0, 8.0));
        let content_only = dialog_section_paddings(false, false, true, false, 2.0, overrides);
        assert_insets_close(content_only.content, insets(5.0, 8.0, 27.0, 8.0));

        // At text scale 1 the override lands verbatim on every edge.
        let plain = dialog_section_paddings(true, true, true, true, 1.0, overrides);
        assert_eq!(plain.icon, Some(insets(30.0, 21.0, 9.0, 12.0)));
        assert_eq!(plain.title, Some(insets(6.0, 24.0, 3.0, 18.0)));
        assert_eq!(plain.content, Some(insets(15.0, 24.0, 27.0, 24.0)));
        assert_eq!(plain.actions, Some(insets(4.0, 8.0, 12.0, 16.0)));
    }
}
