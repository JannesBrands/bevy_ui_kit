//! Display, Text & Media foundation samples (FND-D01 through FND-D18).

mod common;
mod effects;
mod media;
mod text;
mod text_style;

use crate::runtime::SampleContext;

/// Dispatches a foundation display route to its sample, returning whether the route matched.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "foundation-uitext" => text::uitext(cx),
        "foundation-uitextspan-richtext" => text::uitextspan_richtext(cx),
        "foundation-uiselectabletext-selectionhandle" => text::uiselectabletext(cx),
        "foundation-uitextlimits-overflow-truncation" => text::uitextlimits(cx),
        "foundation-textscaler" => text_style::textscaler(cx),
        "foundation-defaulttextstyle" => text_style::defaulttextstyle(cx),
        "foundation-uiicon-uiiconregistry" => media::uiicon(cx),
        "foundation-uiimage-uiimagefit" => media::uiimage(cx),
        "foundation-placeholder" => media::placeholder(cx),
        "foundation-divider" => media::divider(cx),
        "foundation-opacity" => effects::opacity(cx),
        "foundation-cliprect" => effects::cliprect(cx),
        "foundation-cliprrect" => effects::cliprrect(cx),
        "foundation-clipoval" => effects::clipoval(cx),
        "foundation-uibackdropfilter" => effects::backdrop_filter(cx),
        "foundation-transformbox" => effects::transformbox(cx),
        "foundation-fractionaltranslation" => effects::fractional_translation(cx),
        "foundation-text-layout-metrics" => text_style::text_layout_metrics(cx),
        _ => return false,
    }
    true
}
