//! Scrolling, Virtualization & Slivers sample category (FND-S01..FND-S23).

use crate::runtime::SampleContext;

mod common;
mod effects;
mod slivers;
mod snap_nested;
mod view;

/// Route handler signature shared by the scroll sample dispatch table.
type Handler = for<'a, 'b, 'c> fn(&mut SampleContext<'a, 'b, 'c>);

/// Maps a sample route to its handler, or `None` when the route is not ours.
fn handler_for(route: &str) -> Option<Handler> {
    Some(match route {
        "foundation-scrollview" => view::scrollview,
        "foundation-scrollconfig-physics-scrollbehavior" => {
            view::scrollconfig_physics_scrollbehavior
        }
        "foundation-scrollbarvisibility" => view::scrollbarvisibility,
        "foundation-scrollcontroller-primaryscrollcontroller" => {
            view::scrollcontroller_primaryscrollcontroller
        }
        "foundation-scrollnotification-metrics" => view::scrollnotification_metrics,
        "foundation-ensurevisible" => view::ensurevisible,
        "foundation-pagesnap-pageview-pattern" => snap_nested::pagesnap_pageview_pattern,
        "foundation-fixedextentsnap" => snap_nested::fixedextentsnap,
        "foundation-nestedscrollcoordinator" => snap_nested::nestedscrollcoordinator,
        "foundation-twodimensionalscrollview" => snap_nested::twodimensionalscrollview,
        "foundation-virtuallistview" => snap_nested::virtuallistview,
        "foundation-virtualgridview" => snap_nested::virtualgridview,
        "foundation-customscrollview" => slivers::customscrollview,
        "foundation-slivertoboxadapter" => slivers::slivertoboxadapter,
        "foundation-sliverpadding" => slivers::sliverpadding,
        "foundation-sliverlist" => slivers::sliverlist,
        "foundation-sliverfixedextentlist" => slivers::sliverfixedextentlist,
        "foundation-slivergrid" => slivers::slivergrid,
        "foundation-slivermeasuredlist" => slivers::slivermeasuredlist,
        "foundation-sliverpersistentheader" => slivers::sliverpersistentheader,
        "foundation-overscrollindicator" => effects::overscrollindicator,
        "foundation-collapselink" => effects::collapselink,
        "foundation-scroll-restoration" => effects::scroll_restoration,
        _ => return None,
    })
}

/// Runs the sample registered for `route`, returning false for unknown routes.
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

    const ROUTES: [&str; 23] = [
        "foundation-scrollview",
        "foundation-scrollconfig-physics-scrollbehavior",
        "foundation-scrollbarvisibility",
        "foundation-scrollcontroller-primaryscrollcontroller",
        "foundation-scrollnotification-metrics",
        "foundation-ensurevisible",
        "foundation-pagesnap-pageview-pattern",
        "foundation-fixedextentsnap",
        "foundation-nestedscrollcoordinator",
        "foundation-twodimensionalscrollview",
        "foundation-virtuallistview",
        "foundation-virtualgridview",
        "foundation-customscrollview",
        "foundation-slivertoboxadapter",
        "foundation-sliverpadding",
        "foundation-sliverlist",
        "foundation-sliverfixedextentlist",
        "foundation-slivergrid",
        "foundation-slivermeasuredlist",
        "foundation-sliverpersistentheader",
        "foundation-overscrollindicator",
        "foundation-collapselink",
        "foundation-scroll-restoration",
    ];

    #[test]
    fn all_scroll_routes_have_handlers() {
        assert_eq!(ROUTES.len(), 23);
        for route in ROUTES {
            assert!(handler_for(route).is_some(), "missing handler for {route}");
        }
        assert!(handler_for("foundation-unknown").is_none());
    }
}
