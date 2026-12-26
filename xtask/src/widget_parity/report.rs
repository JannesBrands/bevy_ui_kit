//! The HTML page that shows both pictures of every shot side by side.

use super::{Outcome, Shot};
use std::fmt::Write as _;
use std::path::Path;

/// Page header with the styles.
const HEAD: &str = "<!doctype html><meta charset=utf-8><title>Widget parity</title>\
<style>body{font:14px sans-serif;background:#ddd;margin:16px}\
section{background:#fff;padding:12px;margin-bottom:12px}h2{font-size:16px;margin:0 0 8px}\
figure{display:inline-block;margin:0 16px 0 0;position:relative}\
img{display:block}figcaption{color:#555}\
i{position:absolute;border:1px solid #e00;pointer-events:none}i.known{border-color:#fa0}\
</style>";

/// Builds the page. The pictures are linked, not embedded.
pub(super) fn html(shots: &[Shot], reference: &Path, kit: &Path) -> String {
    let mut page = String::from(HEAD);
    for shot in shots {
        let _ = write!(page, "<section><h2>{}/{}</h2>", shot.case, shot.name);
        for (side, folder) in [("Flutter", reference), ("kit", kit)] {
            let _ = write!(
                page,
                "<figure><figcaption>{side}</figcaption><div style=position:relative>\
                 <img src=\"file://{}/{}/{}.png\">",
                folder.display(),
                shot.case,
                shot.name
            );
            for (finding, outcome) in &shot.findings {
                let [left, top, right, bottom] = finding.area;
                let class = if matches!(outcome, Outcome::Known(_)) {
                    "known"
                } else {
                    ""
                };
                let _ = write!(
                    page,
                    "<i class=\"{class}\" style=\"left:{left}px;top:{top}px;\
                     width:{}px;height:{}px\"></i>",
                    right - left,
                    bottom - top
                );
            }
            page.push_str("</div></figure>");
        }
        page.push_str("<ul>");
        for (finding, outcome) in &shot.findings {
            let text = match outcome {
                Outcome::Known(reason) => format!("known: {}", escape(reason)),
                Outcome::New => "new".to_owned(),
            };
            let _ = write!(
                page,
                "<li>{text} (shape {}, tone {:.1}, hue {:.1}, {} px)",
                finding.shape, finding.tone, finding.hue, finding.pixels
            );
        }
        page.push_str("</ul></section>");
    }
    page
}

/// Escapes text for HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
