//! Flutter-style display and visual-effect primitives (`Text`, `Icon`, `Image`, clip
//! shapes, opacity, transforms, dividers, and placeholders).
//!
//! Every builder in this module implements [`crate::IntoUiElement`] so it can be used as a
//! standalone root or composed through [`crate::ParentElement::child`].
//!
//! Register [`sync_ui_icons_system`] and [`propagate_opacity_system`] with the host
//! application to keep icon glyphs and hierarchical opacity in sync:
//!
//! ```ignore
//! app.init_resource::<UiIconRegistry>()
//!     .add_systems(Update, (sync_ui_icons_system, propagate_opacity_system));
//! ```
//!
//! [`UiImage::fill`](UiImage::fill) needs no manual registration
//! either: the [`UiFoundationPlugin`](crate::UiFoundationPlugin)
//! registers [`sync_fill_image_content_size_system`] in `PostUpdate`
//! after Bevy's image sizing.
//!
//! That registration gives fill-fitted nodes the intrinsic measure
//! Bevy only installs for `NodeImageMode::Auto` (without it, an
//! unsized fill image collapses to 0x0). Hosts that skip the plugin
//! register it the same way.
//!
//! [`UiTextLimits`] needs no manual registration: the
//! [`UiFoundationPlugin`](crate::UiFoundationPlugin) registers
//! [`apply_ui_text_limits_system`] in `PostUpdate` after Bevy's UI
//! text layout, which rewrites overflowing [`UiText`] content per
//! its overflow policy.
//!
//! The same plugin registers [`sync_ui_text_scaler_system`] before
//! Bevy's text layout phase, so a [`TextScaler`] change re-sizes
//! `UiText` roots and spans live.
//!
//! It registers [`sync_ui_text_style_system`] immediately before
//! the scaler sync, so ancestor [`UiDefaultTextStyle`] values,
//! [`UiDirectionality`] changes, and the media-query text
//! overrides (`boldText`, spacing overrides) re-drive `UiText`
//! roots and spans with no respawn.
//!
//! It also registers [`apply_proportional_leading_system`] in
//! `UiSystems::PostLayout` after Bevy's text layout, which shifts
//! [`UiProportionalLeading`]-marked texts from Parley's half-split
//! leading to Flutter's proportional baseline distribution
//! (issue #345; Material 3 theme styles are `even` in Flutter and
//! stay unmarked).

mod backdrop;
mod clip;
mod decoration;
mod default_text_style;
mod icon;
mod opacity;
mod selectable_text;
mod selection_handles;
mod shadow;
mod text;
mod text_align;
mod text_direction;
mod text_hit;
mod text_layout_metrics;
mod text_leading;
mod text_limits;
mod text_rich;
mod text_scaler;
mod text_scaler_sync;
mod transform;

pub use backdrop::{IDENTITY_COLOR_MATRIX, UiBackdropFilter};
pub use clip::{
    CLIP_CORNER_WGSL, ClipCornerMaterial, ClipCornerOccluder, ClipOval, ClipRRect, ClipRect,
    UiClipBehavior, register_clip_corner_shader, spawn_shape_clip_occluders,
    sync_clip_corner_materials_system,
};
pub use decoration::{
    DIVIDER_M3_SPACE_DP, DIVIDER_M3_THICKNESS_DP, Divider, DividerAxis, PLACEHOLDER_DEFAULT_COLOR,
    PLACEHOLDER_DEFAULT_FALLBACK, PLACEHOLDER_DEFAULT_STROKE_WIDTH, Placeholder,
};
pub use default_text_style::{
    DefaultTextStyle, UiDefaultTextStyle, UiTextBaseStyle, UiTextLocale,
    nearest_ui_default_text_style, sync_ui_text_style_system,
};
pub use icon::{
    FALLBACK_GLYPH, UiIcon, UiIconGlyphOverride, UiIconMarker, UiIconRegistry, UiImage,
    UiImageFillMarker, UiImageFit, center_icon_glyph, sync_fill_image_content_size_system,
    sync_ui_icons_system,
};
pub use opacity::{
    BaseBackgroundColor, BaseBorderColor, BaseBoxShadow, BaseImageColor, BaseOutlineColor,
    BaseTextColor, DimmedColors, EffectiveOpacity, Opacity, OpacityPropagationSet, UiOpacity,
    effective_opacity_of, propagate_opacity_system,
};
pub use selectable_text::{
    DEFAULT_SELECTABLE_SELECTION_COLOR, SELECTABLE_TEXT_TOOLBAR_GAP_DP,
    SELECTABLE_TEXT_TOOLBAR_SURFACE_COLOR, SELECTION_TOOLBAR_Z_INDEX, SelectableTextCopyRequested,
    SelectableTextState, SelectableTextToolbarAction, SelectableTextToolbarButton,
    SelectableTextToolbarPortal, UiSelectableText, copy_selectable_selection,
    sync_selectable_text_paint_system, sync_selectable_text_position_system,
};
pub use selection_handles::{
    SELECTION_HANDLE_DEFAULT_COLOR, SELECTION_HANDLE_SIZE_DP, SelectionHandle,
    SelectionHandlePosition, SelectionHandleSide, is_selection_handle, selection_handle_insets,
    selection_handle_position, spawn_selection_handles,
};
pub use shadow::{flutter_box_shadow, flutter_draw_shadow};
pub use text::{
    DEFAULT_TEXT_FONT_SIZE, UiPinnedTextFont, UiText, UiTextAlign, UiTextWidthBasis, spawn_text,
};
pub use text_align::align_unwrapped_text_system;
pub use text_direction::{UiDirectionality, nearest_ui_directionality};
pub use text_hit::{
    TextGlyphHit, grapheme_hit_at_pointer, grapheme_hit_from_glyphs, grapheme_index_from_glyphs,
    text_layout_pointer_position,
};
pub use text_layout_metrics::{
    TextLayoutCaretPosition, TextLayoutCluster, TextLayoutLine, TextLayoutMetrics,
    TextLayoutSelectionRect, minimal_caret_scroll_offset_x, minimal_caret_scroll_offset_y,
};
pub use text_leading::{
    UiProportionalLeading, apply_proportional_leading_system, proportional_leading_delta,
};
pub use text_limits::{
    UiEllipsisAdvanceCache, UiTextLimits, UiTextOverflow, UiTextSectionState,
    UiTextTruncationState, apply_ui_text_limits_system,
};
pub use text_rich::UiTextSpan;
pub use text_scaler::{
    MAX_TEXT_SCALER_DEPTH, TextScaler, compose_text_scale, nearest_text_scaler,
    sanitize_text_scale_bounds, sanitize_text_scale_factor,
};
pub use text_scaler_sync::{UiTextBaseFontSize, sync_ui_text_scaler_system};
pub use transform::{FractionalTranslation, TransformBox};

use bevy::color::{Alpha as _, Color};

/// Returns `value` clamped to `>= 0.0`; `NaN` maps to `0.0`.
const fn non_negative(value: f32) -> f32 {
    value.max(0.0)
}

/// Returns `Some(value)` for finite values and `None` otherwise.
fn finite(value: f32) -> Option<f32> {
    value.is_finite().then_some(value)
}

/// Multiplies the alpha channel of `color` by `factor`, clamping the result into
/// `0.0..=1.0`.
fn dim_color(color: Color, factor: f32) -> Color {
    color.with_alpha((color.alpha() * factor).clamp(0.0, 1.0))
}
