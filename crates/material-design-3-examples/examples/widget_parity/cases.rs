//! Parsing and validation of the widget-parity case file (`cases.json`).

use std::collections::BTreeSet;

/// One case in `cases.json`: a canvas size and an ordered step list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CaseSpec {
    pub(crate) id: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) steps: Vec<Step>,
}

/// One step of a case. The names mirror the Flutter recorder's keys.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    /// `{"move": [x, y]}` — position the mouse pointer.
    Move([f32; 2]),
    /// `{"down": [x, y]}` — press the left mouse button.
    Down([f32; 2]),
    /// `{"up": [x, y]}` — release the left mouse button.
    Up([f32; 2]),
    /// `{"touch_down": [x, y]}` — begin a touch at the point.
    TouchDown([f32; 2]),
    /// `{"touch_move": [x, y]}` — move the active touch.
    TouchMove([f32; 2]),
    /// `{"touch_up": [x, y]}` — end the active touch.
    TouchUp([f32; 2]),
    /// `{"key": "Tab"}` — one full key press (`Tab` or `Enter`).
    Key(String),
    /// `{"type": "text"}` — type text as key presses.
    Type(String),
    /// `{"wait": ms}` — advance virtual time in 10 ms frames.
    Wait(u64),
    /// `{"shot": "name"}` — write `<out>/<case>/<name>.png`.
    Shot(String),
}

/// The widget ids this binary implements. The ids in `cases.json` must
/// match this list exactly, like the Flutter test asserts against
/// `widgetCases`.
pub(crate) const KNOWN_CASE_IDS: [&str; 7] = [
    "control_box",
    "control_text",
    "control_shadow",
    "button_filled",
    "button_filled_focus",
    "button_elevated",
    "tabs_primary",
];

/// 10 ms frames needed for a `wait` of `ms` milliseconds, matching the
/// Flutter recorder's `for (ms = 0; ms < wait; ms += 10)` loop.
pub(crate) const fn wait_ticks(ms: u64) -> u32 {
    let ticks = ms.div_ceil(10);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "wait values come from the case file and are sanity-checked below"
    )]
    {
        ticks as u32
    }
}

/// Parses the whole `cases.json` document and validates it against
/// [`KNOWN_CASE_IDS`].
pub(crate) fn parse_cases(text: &str) -> Result<Vec<CaseSpec>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("cases file is not JSON: {error}"))?;
    let entries = value
        .as_object()
        .and_then(|root| root.get("cases"))
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "cases file has no \"cases\" array".to_owned())?;
    let mut cases = Vec::with_capacity(entries.len());
    for entry in entries {
        cases.push(parse_case(entry)?);
    }
    let mut seen = BTreeSet::new();
    for case in &cases {
        if !seen.insert(case.id.clone()) {
            return Err(format!("duplicate case id {:?}", case.id));
        }
    }
    let known: BTreeSet<&str> = KNOWN_CASE_IDS.iter().copied().collect();
    let named: BTreeSet<&str> = cases.iter().map(|case| case.id.as_str()).collect();
    if named != known {
        let missing: Vec<&str> = known.difference(&named).copied().collect();
        let extra: Vec<&str> = named.difference(&known).copied().collect();
        return Err(format!(
            "case ids in the cases file and in the code differ (missing: {missing:?}, unknown: {extra:?})"
        ));
    }
    Ok(cases)
}

/// Parses one case object.
fn parse_case(entry: &serde_json::Value) -> Result<CaseSpec, String> {
    let object = entry
        .as_object()
        .ok_or_else(|| "case entry is not an object".to_owned())?;
    let string_field = |name: &str| {
        object
            .get(name)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("case has no string \"{name}\""))
    };
    let id = string_field("id")?.to_owned();
    let size = object
        .get("size")
        .and_then(serde_json::Value::as_array)
        .filter(|size| size.len() == 2)
        .ok_or_else(|| format!("case {id:?} size is not a pair"))?;
    let dimension = |value: &serde_json::Value| {
        value
            .as_u64()
            .and_then(|dimension| u32::try_from(dimension).ok())
            .filter(|dimension| *dimension > 0)
    };
    let (Some(width), Some(height)) = (
        size.first().and_then(dimension),
        size.get(1).and_then(dimension),
    ) else {
        return Err(format!("case {id:?} size is not two positive integers"));
    };
    let raw_steps = object
        .get("steps")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("case {id:?} has no \"steps\" array"))?;
    let mut steps = Vec::with_capacity(raw_steps.len());
    for raw in raw_steps {
        steps.push(parse_step(&id, raw)?);
    }
    Ok(CaseSpec {
        id,
        width,
        height,
        steps,
    })
}

/// Parses one single-key step object.
fn parse_step(case_id: &str, raw: &serde_json::Value) -> Result<Step, String> {
    let object = raw
        .as_object()
        .filter(|object| object.len() == 1)
        .ok_or_else(|| format!("case {case_id:?} has a step that is not a single-key object"))?;
    let (key, value) = object.iter().next().ok_or("empty step")?;
    let point =
        |value: &serde_json::Value| -> Result<[f32; 2], String> {
            let pair = value
                .as_array()
                .filter(|pair| pair.len() == 2)
                .ok_or_else(|| format!("case {case_id:?} step {key:?} is not a point pair"))?;
            let coordinate =
                |value: &serde_json::Value| {
                    value.as_f64().filter(|number| number.is_finite()).map(|number| {
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "canvas coordinates are small; the cast only narrows the range"
                )]
                {
                    number as f32
                }
            })
                };
            let (Some(x), Some(y)) = (
                pair.first().and_then(coordinate),
                pair.get(1).and_then(coordinate),
            ) else {
                return Err(format!(
                    "case {case_id:?} step {key:?} has a non-numeric coordinate"
                ));
            };
            Ok([x, y])
        };
    match key.as_str() {
        "move" => Ok(Step::Move(point(value)?)),
        "down" => Ok(Step::Down(point(value)?)),
        "up" => Ok(Step::Up(point(value)?)),
        "touch_down" => Ok(Step::TouchDown(point(value)?)),
        "touch_move" => Ok(Step::TouchMove(point(value)?)),
        "touch_up" => Ok(Step::TouchUp(point(value)?)),
        "key" => {
            let name = value
                .as_str()
                .filter(|name| matches!(*name, "Tab" | "Enter"))
                .ok_or_else(|| format!("case {case_id:?} has unknown key {value:?}"))?;
            Ok(Step::Key(name.to_owned()))
        }
        "type" => value
            .as_str()
            .map(|text| Step::Type(text.to_owned()))
            .ok_or_else(|| format!("case {case_id:?} type step is not a string")),
        "wait" => value
            .as_u64()
            .filter(|ms| *ms <= 600_000)
            .map(Step::Wait)
            .ok_or_else(|| format!("case {case_id:?} wait step is not a millisecond count")),
        "shot" => {
            let name = value
                .as_str()
                .filter(|name| {
                    !name.is_empty() && *name != "." && *name != ".." && !name.contains(['/', '\\'])
                })
                .ok_or_else(|| format!("case {case_id:?} has an unusable shot name {value:?}"))?;
            Ok(Step::Shot(name.to_owned()))
        }
        other => Err(format!("case {case_id:?} has unknown step {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{CaseSpec, Step, parse_cases, wait_ticks};

    const SAMPLE: &str = r#"{"cases":[
        {"id":"control_box","size":[160,96],"steps":[{"shot":"rest"}]},
        {"id":"control_text","size":[240,96],"steps":[{"shot":"rest"}]},
        {"id":"control_shadow","size":[160,96],"steps":[{"shot":"rest"}]},
        {"id":"button_filled","size":[176,96],"steps":[
            {"shot":"rest"},{"move":[72,48]},{"wait":500},{"shot":"hover"}]},
        {"id":"button_filled_focus","size":[176,96],"steps":[
            {"key":"Tab"},{"wait":500},{"shot":"focus"}]},
        {"id":"button_elevated","size":[176,96],"steps":[{"shot":"rest"}]},
        {"id":"tabs_primary","size":[360,96],"steps":[
            {"touch_down":[180,48]},{"touch_up":[180,48]},{"wait":100},{"shot":"selected"}]}
    ]}"#;

    fn sample_cases() -> Vec<CaseSpec> {
        parse_cases(SAMPLE).expect("sample document parses")
    }

    #[test]
    fn parses_every_step_kind() {
        let cases = sample_cases();
        assert_eq!(cases.len(), 7);
        let filled = &cases[3];
        assert_eq!(filled.id, "button_filled");
        assert_eq!((filled.width, filled.height), (176, 96));
        assert_eq!(
            filled.steps,
            vec![
                Step::Shot("rest".to_owned()),
                Step::Move([72.0, 48.0]),
                Step::Wait(500),
                Step::Shot("hover".to_owned()),
            ]
        );
        assert_eq!(
            cases[4].steps[0],
            Step::Key("Tab".to_owned()),
            "the key step keeps its name"
        );
        assert_eq!(
            cases[6].steps[0],
            Step::TouchDown([180.0, 48.0]),
            "the touch step keeps its point"
        );
    }

    #[test]
    fn wait_ticks_round_up_like_the_flutter_loop() {
        assert_eq!(wait_ticks(0), 0);
        assert_eq!(wait_ticks(1), 1);
        assert_eq!(wait_ticks(10), 1);
        assert_eq!(wait_ticks(11), 2);
        assert_eq!(wait_ticks(100), 10);
        assert_eq!(wait_ticks(500), 50);
        assert_eq!(wait_ticks(1000), 100);
    }

    #[test]
    fn unknown_step_is_an_error() {
        let text = SAMPLE.replace("\"move\"", "\"teleport\"");
        let error = parse_cases(&text).expect_err("unknown step must fail");
        assert!(
            error.contains("unknown step"),
            "error names the problem: {error}"
        );
    }

    #[test]
    fn unknown_key_is_an_error() {
        let text = SAMPLE.replace("\"Tab\"", "\"F1\"");
        let error = parse_cases(&text).expect_err("unknown key must fail");
        assert!(
            error.contains("unknown key"),
            "error names the problem: {error}"
        );
    }

    #[test]
    fn ids_must_match_the_code() {
        let text = SAMPLE.replace("control_box", "mystery_box");
        let error = parse_cases(&text).expect_err("id mismatch must fail");
        assert!(error.contains("differ"), "error names the problem: {error}");
    }

    #[test]
    fn shot_names_cannot_escape_the_output_dir() {
        let text = SAMPLE.replace("\"rest\"", "\"../escape\"");
        let error = parse_cases(&text).expect_err("escaping shot name must fail");
        assert!(
            error.contains("shot name"),
            "error names the problem: {error}"
        );
    }

    #[test]
    fn duplicate_ids_are_an_error() {
        let text = SAMPLE.replace("control_text", "control_box");
        let error = parse_cases(&text).expect_err("duplicate id must fail");
        assert!(
            error.contains("duplicate"),
            "error names the problem: {error}"
        );
    }
}
