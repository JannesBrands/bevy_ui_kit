//! Layout & Structure sample category (FND-L01..FND-L45).

use crate::runtime::SampleContext;

mod boxes;
mod common;
mod flex;
mod runtime;
mod structure;

/// A sample handler that spawns one layout demo page.
type Handler = for<'a, 'b, 'c> fn(&mut SampleContext<'a, 'b, 'c>);

/// Returns the sample handler for `route`, or `None` when the route is unknown.
fn handler_for(route: &str) -> Option<Handler> {
    Some(match route {
        "foundation-row" => flex::sample_row,
        "foundation-column" => flex::sample_column,
        "foundation-flex" => flex::sample_flex,
        "foundation-expanded" => flex::sample_expanded,
        "foundation-flexible" => flex::sample_flexible,
        "foundation-spacer" => flex::sample_spacer,
        "foundation-stack" => flex::sample_stack,
        "foundation-positioned" => flex::sample_positioned,
        "foundation-indexedstack" => flex::sample_indexedstack,
        "foundation-wrap" => flex::sample_wrap,
        "foundation-overflowbar" => flex::sample_overflowbar,
        "foundation-grid" => flex::sample_grid,
        "foundation-table" => boxes::sample_table,
        "foundation-container" => boxes::sample_container,
        "foundation-padding" => boxes::sample_padding,
        "foundation-center" => boxes::sample_center,
        "foundation-align" => boxes::sample_align,
        "foundation-sizedbox" => boxes::sample_sizedbox,
        "foundation-constrainedbox" => boxes::sample_constrainedbox,
        "foundation-limitedbox" => boxes::sample_limitedbox,
        "foundation-fractionallysizedbox" => boxes::sample_fractionallysizedbox,
        "foundation-aspectratio" => boxes::sample_aspectratio,
        "foundation-fittedbox" => boxes::sample_fittedbox,
        "foundation-intrinsicwidth" => boxes::sample_intrinsicwidth,
        "foundation-intrinsicheight" => boxes::sample_intrinsicheight,
        "foundation-baseline" => boxes::sample_baseline,
        "foundation-ignorebaseline" => runtime::sample_ignorebaseline,
        "foundation-flow" => runtime::sample_flow,
        "foundation-custommultichildlayout" => runtime::sample_custommultichildlayout,
        "foundation-layoutbuilder" => runtime::sample_layoutbuilder,
        "foundation-orientationbuilder" => runtime::sample_orientationbuilder,
        "foundation-deviceorientationbuilder" => runtime::sample_deviceorientationbuilder,
        "foundation-overflowbox" => runtime::sample_overflowbox,
        "foundation-sizedoverflowbox" => runtime::sample_sizedoverflowbox,
        "foundation-unconstrainedbox" => runtime::sample_unconstrainedbox,
        "foundation-constraintstransformbox" => runtime::sample_constraintstransformbox,
        "foundation-offstage" => structure::sample_offstage,
        "foundation-visibility" => structure::sample_visibility,
        "foundation-safearea" => structure::sample_safearea,
        "foundation-displayfeaturesubscreen" => structure::sample_displayfeaturesubscreen,
        "foundation-directionality" => structure::sample_directionality,
        "foundation-view" => structure::sample_view,
        "foundation-viewanchor-viewcollection" => structure::sample_viewanchor_viewcollection,
        "foundation-tickermode" => structure::sample_tickermode,
        "foundation-mediaquery" => structure::sample_mediaquery,
        _ => return None,
    })
}

/// Spawns the layout sample for `route` and reports whether a handler existed.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    let Some(handler) = handler_for(route) else {
        return false;
    };
    handler(cx);
    true
}

#[cfg(test)]
mod tests {
    use super::handler_for;

    const ROUTES: [&str; 45] = [
        "foundation-row",
        "foundation-column",
        "foundation-flex",
        "foundation-expanded",
        "foundation-flexible",
        "foundation-spacer",
        "foundation-stack",
        "foundation-positioned",
        "foundation-indexedstack",
        "foundation-wrap",
        "foundation-overflowbar",
        "foundation-grid",
        "foundation-table",
        "foundation-container",
        "foundation-padding",
        "foundation-center",
        "foundation-align",
        "foundation-sizedbox",
        "foundation-constrainedbox",
        "foundation-limitedbox",
        "foundation-fractionallysizedbox",
        "foundation-aspectratio",
        "foundation-fittedbox",
        "foundation-intrinsicwidth",
        "foundation-intrinsicheight",
        "foundation-baseline",
        "foundation-ignorebaseline",
        "foundation-flow",
        "foundation-custommultichildlayout",
        "foundation-layoutbuilder",
        "foundation-orientationbuilder",
        "foundation-deviceorientationbuilder",
        "foundation-overflowbox",
        "foundation-sizedoverflowbox",
        "foundation-unconstrainedbox",
        "foundation-constraintstransformbox",
        "foundation-offstage",
        "foundation-visibility",
        "foundation-safearea",
        "foundation-displayfeaturesubscreen",
        "foundation-directionality",
        "foundation-view",
        "foundation-viewanchor-viewcollection",
        "foundation-tickermode",
        "foundation-mediaquery",
    ];

    #[test]
    fn all_layout_routes_have_handlers() {
        assert_eq!(ROUTES.len(), 45);
        for route in ROUTES {
            assert!(handler_for(route).is_some(), "missing handler for {route}");
        }
        assert!(handler_for("foundation-unknown").is_none());
    }
}
