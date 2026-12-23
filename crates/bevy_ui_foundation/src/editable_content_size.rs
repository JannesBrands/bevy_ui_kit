//! Restores Bevy's `EditableText` visible-size measure after text
//! measurement.
//!
//! Bevy 0.20 marks `update_editable_text_content_size` and
//! `measure_text_system` ambiguous in `UiSystems::Content`. A UI
//! `Text` + `EditableText` node with `visible_lines`/`visible_width`
//! set needs the editable custom measure to win, while an ordinary
//! field (neither value set) needs the text measure to win.
//!
//! The foundation serialises the editable pass before text measurement
//! (so an ordinary field never loses its `ContentSize`), and this
//! post-measure pass re-applies the custom measure for visible-size
//! fields, mirroring Bevy's own height/width calculation.

use bevy::asset::Assets;
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::text::{EditableText, Font, FontCx, LineHeight, RemSize, TextFont};
use bevy::ui::{
    AvailableSpace, ComputedUiRenderTargetInfo, ContentSize, Measure, MeasureArgs, NodeMeasure,
};
use parley::fontique::{Attributes, QueryFamily, QueryStatus};
use parley::{FontFamily, FontFamilyName};
use swash::FontRef;

/// Custom measure carrying the physical visible-size bounds of an
/// `EditableText` node, matching Bevy's `TextInputMeasure` contract.
struct VisibleEditableMeasure {
    width: Option<f32>,
    height: Option<f32>,
}

impl Measure for VisibleEditableMeasure {
    fn measure(&mut self, measure_args: MeasureArgs<'_>) -> Vec2 {
        let width = measure_args.resolve_width();
        let height = measure_args.resolve_height();

        let x = maybe_clamp(
            width.effective.unwrap_or_else(|| {
                self.width.unwrap_or(match measure_args.available_width {
                    AvailableSpace::Definite(x) => x,
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => 0.0,
                })
            }),
            width.min,
            width.max,
        );
        let y = maybe_clamp(
            height.effective.unwrap_or_else(|| {
                self.height.unwrap_or(match measure_args.available_height {
                    AvailableSpace::Definite(y) => y,
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => 0.0,
                })
            }),
            height.min,
            height.max,
        );

        Vec2::new(x, y).ceil()
    }
}

/// Applies an optional min/max clamp in taffy's `maybe_clamp` order.
const fn maybe_clamp(mut value: f32, min: Option<f32>, max: Option<f32>) -> f32 {
    if let Some(min) = min {
        value = value.max(min);
    }
    if let Some(max) = max {
        value = value.min(max);
    }
    value
}

/// Converts a parley `FontFamilyName` into the `QueryFamily` a font
/// collection query takes, borrowing the family name for the query.
fn query_family<'a>(family: &'a FontFamilyName<'_>) -> QueryFamily<'a> {
    match family {
        FontFamilyName::Named(name) => QueryFamily::Named(name.as_ref()),
        FontFamilyName::Generic(generic) => QueryFamily::Generic(*generic),
    }
}

/// Re-applies the `visible_lines`/`visible_width` custom content size
/// after `measure_text_system` for fields that opt into Bevy's
/// visible-size contract (WP-30/MAT-33+TXT-30).
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered from the crate root; the module itself stays private"
)]
pub(crate) fn restore_visible_editable_content_size_system(
    query: Query<(
        Ref<EditableText>,
        Ref<TextFont>,
        Ref<LineHeight>,
        Ref<ComputedUiRenderTargetInfo>,
        &mut ContentSize,
    )>,
    fonts: Option<Res<Assets<Font>>>,
    mut font_cx: Option<ResMut<FontCx>>,
    rem_size: Option<Res<RemSize>>,
) {
    let (Some(fonts), Some(font_cx), Some(rem_size)) = (fonts, font_cx.as_deref_mut(), rem_size)
    else {
        return;
    };
    let rem_size_changed = rem_size.is_changed();
    for (editable_text, text_font, line_height, target, mut content_size) in query {
        if editable_text.visible_lines.is_none() && editable_text.visible_width.is_none() {
            continue;
        }
        if !(content_size.is_changed()
            || editable_text.is_changed()
            || text_font.is_changed()
            || line_height.is_changed()
            || target.is_changed()
            || rem_size_changed)
        {
            continue;
        }

        let font_size = text_font.font_size.eval(target.logical_size(), *rem_size);

        let width = editable_text.visible_width.and_then(|visible_width| {
            let font_context = &mut font_cx.context;
            let mut query = font_context
                .collection
                .query(&mut font_context.source_cache);

            match text_font.font.resolve_font_family(fonts.as_ref()).ok()? {
                FontFamily::Source(source) => {
                    query.set_families(
                        FontFamilyName::parse_css_list(&source)
                            .map_while(Result::ok)
                            .collect::<Vec<_>>()
                            .iter()
                            .map(query_family),
                    );
                }
                FontFamily::Single(family) => {
                    query.set_families([query_family(&family)]);
                }
                FontFamily::List(families) => {
                    query.set_families(families.iter().map(query_family));
                }
            }
            query.set_attributes(Attributes::new(
                text_font.width.into(),
                text_font.style.into(),
                text_font.weight.into(),
            ));

            let mut width = None;
            query.matches_with(|query_font| {
                let Some((glyph_id, font_ref)) = query_font
                    .charmap()
                    .and_then(|char_map| char_map.map('0'))
                    .and_then(|glyph_id| u16::try_from(glyph_id).ok())
                    .zip(FontRef::from_index(
                        query_font.blob.as_ref(),
                        query_font.index as usize,
                    ))
                else {
                    return QueryStatus::Continue;
                };

                let advance = font_ref
                    .glyph_metrics(&[])
                    .scale(font_size)
                    .advance_width(glyph_id);
                if advance.is_finite() {
                    width = Some(advance.max(0.0));
                    QueryStatus::Stop
                } else {
                    QueryStatus::Continue
                }
            });

            width.map(|width| width * visible_width * target.scale_factor())
        });

        let height = editable_text.visible_lines.map(|visible_lines| {
            let logical_line_height = match *line_height {
                LineHeight::Px(px) => px,
                LineHeight::RelativeToFont(scale) => scale * font_size,
            };
            visible_lines * logical_line_height * target.scale_factor()
        });

        if width.is_some() || height.is_some() {
            content_size.set(NodeMeasure::Custom(Box::new(VisibleEditableMeasure {
                width,
                height,
            })));
        } else {
            content_size.clear();
        }
    }
}
