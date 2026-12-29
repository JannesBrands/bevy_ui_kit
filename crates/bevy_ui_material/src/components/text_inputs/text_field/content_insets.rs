//! Content-row and footer insets of the text field (split out of
//! `mod.rs` for the line limit): Flutter's `inputGap` past the
//! `contentPadding`, on the input row and on the supporting-text
//! footer below the container.

use bevy::color::Color;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::text::{EditableText, FontSize, LetterSpacing, LineHeight, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{AlignItems, Display, FlexDirection, JustifyContent, Node, UiRect, Val};

use crate::foundations::color::SemanticToken;
use crate::foundations::theme::ThemeTextColor;

use super::super::decoration::{Md3InputBorder, input_gap_dp};
use super::super::markers::{
    Md3TextFieldCounterText, Md3TextFieldFooterRow, Md3TextFieldSupportingText,
};
use super::super::motion::{BODY_SMALL_LINE_HEIGHT_FACTOR, body_small_letter_spacing};
use super::super::text_state::{native_editable_text, seed_editor_letter_tracking};

/// Padding of the content row in physical sides (left, right).
///
/// Flutter's `inputGap` (4 dp past the 12 dp `contentPadding`):
/// the input, or a prefix text or widget slot before it, starts at
/// `contentPadding.start + inputGap` (`input_decorator.dart:1508-1527,
/// 2636-2640`).
/// A prefix icon replaces `contentPadding.start`: its box is flush
/// with the container's start edge and the input follows at
/// `prefixIconSize.width + prefixToInputGap`
/// (`input_decorator.dart:1515-1519, 743`); the suffix icon mirrors
/// this at the end edge (`:1541-1545`). The container padding on an
/// icon side already carries the icon width (spawn), so the row
/// insets pull the icon boxes back to the outer edges by
/// `border + padding` on that side. Physical sides swap under RTL,
/// where the row runs in reverse.
///
/// Bevy insets the content box by the border width while Flutter
/// measures `contentPadding` from the container's outer edge (the
/// border paints inside it), so an outlined field's insets shrink
/// by the border width — the same compensation the outlined
/// label/notch apply (`outlined_sync`).
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the flags are independent spawn facts (decoration on/off, filled, affixes present, RTL) mirroring the Flutter decoration inputs; grouping them would invent a throwaway config type used once"
)]
#[allow(
    clippy::too_many_arguments,
    reason = "the insets derive from the border, the shell padding, and the two icon-presence facts; grouping them would invent a throwaway config type used once"
)]
pub(super) fn content_row_padding(
    decoration: bool,
    filled: bool,
    border_type: Md3InputBorder,
    border: UiRect,
    shell_padding: UiRect,
    prefix_icon_present: bool,
    suffix_icon_present: bool,
    rtl: bool,
) -> UiRect {
    let input_gap = if decoration {
        input_gap_dp(filled, border_type)
    } else {
        0.0
    };
    let px_of = |side: Val| match side {
        Val::Px(px) => px,
        _ => 0.0,
    };
    let (border_start, border_end, pad_start, pad_end) = if rtl {
        (
            px_of(border.right),
            px_of(border.left),
            px_of(shell_padding.right),
            px_of(shell_padding.left),
        )
    } else {
        (
            px_of(border.left),
            px_of(border.right),
            px_of(shell_padding.left),
            px_of(shell_padding.right),
        )
    };
    let start_inset = if prefix_icon_present {
        -(border_start + pad_start)
    } else {
        (input_gap - border_start).max(0.0)
    };
    let end_inset = if suffix_icon_present {
        -(border_end + pad_end)
    } else {
        (input_gap - border_end).max(0.0)
    };
    let (left, right) = if rtl {
        (end_inset, start_inset)
    } else {
        (start_inset, end_inset)
    };
    UiRect::new(Val::Px(left), Val::Px(right), Val::Px(0.0), Val::Px(0.0))
}

/// Padding of the supporting-text footer row: the supporting text
/// starts at `contentPadding.start + inputGap` and the counter ends
/// at the mirrored end inset (`input_decorator.dart:1432-1443`, RTL
/// mirror `:1445-1455`) — 16 dp from each container edge with the
/// default 12 dp padding. The footer is a sibling of the padded
/// container, so it carries the insets itself.
pub(super) fn footer_padding(
    shell_padding: UiRect,
    filled: bool,
    border_type: Md3InputBorder,
) -> UiRect {
    let px_of = |value: Val| match value {
        Val::Px(px) => px,
        _ => 0.0,
    };
    let gap = input_gap_dp(filled, border_type);
    UiRect::new(
        Val::Px(px_of(shell_padding.left) + gap),
        Val::Px(px_of(shell_padding.right) + gap),
        Val::Px(0.0),
        Val::Px(0.0),
    )
}

/// Inputs for [`spawn_footer`]: the footer row's visibility and
/// insets plus both texts' content, type, and theme bindings.
pub(super) struct FooterInputs<'a> {
    /// Whether supporting/error/counter text exists at spawn.
    pub(super) present: bool,
    /// Whether the row runs right-to-left.
    pub(super) rtl: bool,
    /// Row justification (`SpaceBetween` with text, else `End`).
    pub(super) justify: JustifyContent,
    /// Subtext insets from [`footer_padding`].
    pub(super) padding: UiRect,
    /// Top margin below the container (scaled dp).
    pub(super) margin_top: f32,
    /// Row minimum height (scaled dp).
    pub(super) min_height: f32,
    /// Supporting/error text to spawn, when the footer owns one.
    pub(super) supporting: Option<&'a str>,
    /// Supporting text size.
    pub(super) supporting_font_size: f32,
    /// Supporting text colour.
    pub(super) supporting_color: Color,
    /// Scheme binding for the supporting text, when unthemed.
    pub(super) supporting_token: Option<SemanticToken>,
    /// Counter text, when a limit is configured.
    pub(super) counter: Option<&'a str>,
    /// Counter size.
    pub(super) counter_font_size: f32,
    /// Counter colour.
    pub(super) counter_color: Color,
    /// Scheme binding for the counter, when unthemed.
    pub(super) counter_token: Option<SemanticToken>,
}

/// Spawns the footer row (supporting/error text + counter) below the
/// decorated container, inside the field's column wrapper.
pub(super) fn spawn_footer(wrap: &mut ChildSpawnerCommands<'_>, inputs: FooterInputs<'_>) {
    let FooterInputs {
        present,
        rtl,
        justify,
        padding,
        margin_top,
        min_height,
        supporting,
        supporting_font_size,
        supporting_color,
        supporting_token,
        counter,
        counter_font_size,
        counter_color,
        counter_token,
    } = inputs;
    wrap.spawn((
        Md3TextFieldFooterRow,
        Node {
            // Hidden until supporting/error/counter text exists
            // (B25-05 always-spawn seam); the decoration sync owns
            // the toggle.
            display: if present {
                Display::Flex
            } else {
                Display::None
            },
            width: Val::Percent(100.0),
            flex_direction: if rtl {
                FlexDirection::RowReverse
            } else {
                FlexDirection::Row
            },
            align_items: AlignItems::Center,
            justify_content: justify,
            padding,
            column_gap: Val::Px(8.0),
            margin: UiRect::top(Val::Px(margin_top)),
            min_height: Val::Px(min_height),
            ..Node::default()
        },
    ))
    .with_children(|row| {
        if let Some(supporting) = supporting {
            // Helper/error style is `bodySmall`
            // (`input_decorator.dart:6085-6097`), whose line box is
            // `12 * 1.33` (`typography.dart:2111`): the explicit line
            // height puts the glyphs at Flutter's baseline offset
            // inside the footer row instead of Bevy's default 1.2.
            let entity = row
                .spawn((
                    Md3TextFieldSupportingText,
                    Text::new(supporting),
                    TextFont {
                        font_size: FontSize::Px(supporting_font_size),
                        ..TextFont::default()
                    },
                    LineHeight::RelativeToFont(BODY_SMALL_LINE_HEIGHT_FACTOR),
                    LetterSpacing::Px(body_small_letter_spacing(supporting_font_size)),
                    TextColor(supporting_color),
                ))
                .id();
            if let Some(token) = supporting_token {
                row.commands()
                    .entity(entity)
                    .insert(ThemeTextColor::new(token));
            }
        }
        if let Some(counter) = counter {
            // The counter merges the helper (`bodySmall`) style
            // (`input_decorator.dart:2559-2562`), line height included.
            let entity = row
                .spawn((
                    Md3TextFieldCounterText,
                    Text::new(counter),
                    TextFont {
                        font_size: FontSize::Px(counter_font_size),
                        ..TextFont::default()
                    },
                    LineHeight::RelativeToFont(BODY_SMALL_LINE_HEIGHT_FACTOR),
                    LetterSpacing::Px(body_small_letter_spacing(counter_font_size)),
                    TextColor(counter_color),
                ))
                .id();
            if let Some(token) = counter_token {
                row.commands()
                    .entity(entity)
                    .insert(ThemeTextColor::new(token));
            }
        }
    });
}

/// The native editor buffer for the value, with the `bodyLarge`
/// tracking seeded into the editor style set: Bevy syncs the editor
/// styles from `TextFont` without the tracking component, so the
/// native-pipeline render would otherwise lose it (see
/// `seed_editor_letter_tracking`).
pub(super) fn tracked_native_editable_text(
    value: &str,
    max_chars: Option<usize>,
    multiline: bool,
    tracking_px: f32,
) -> EditableText {
    let mut editable = native_editable_text(value, max_chars, multiline);
    seed_editor_letter_tracking(&mut editable, tracking_px);
    editable
}
