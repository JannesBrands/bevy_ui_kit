//! Compares pictures of kit widgets with pictures of the same Flutter widgets.
//!
//! `tools/widget_parity/README.md` describes the test, `compare` how two
//! pictures are compared. Every finding has to be listed in `known.toml`,
//! and every entry there has to match a finding, so the list stays exact.

mod compare;
mod known;
mod picture;
mod report;

use compare::{Finding, compare};
use known::KnownDifferences;
use picture::Picture;
use serde::Deserialize;
use std::fs;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Mutex, PoisonError};
use std::{panic, thread};

const USAGE: &str = "Usage: cargo run --quiet -p xtask -- widget-parity <kit-dir> \
     [--report <file.html>] [--case <id>]...";
/// Cases that draw plain shapes. They prove that the comparison itself
/// works, so they must not differ at all.
const CONTROL_PREFIX: &str = "control_";

/// The part of `cases.json` that names the pictures.
#[derive(Debug, Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

/// One case and its steps.
#[derive(Debug, Deserialize)]
struct Case {
    id: String,
    /// The Flutter builder, if it is not the one of the id.
    widget: Option<String>,
    /// Pixels per logical pixel of the pictures.
    #[serde(default = "default_ratio")]
    dpr: usize,
    steps: Vec<Step>,
}

const fn default_ratio() -> usize {
    2
}

/// A step; only `shot` matters here.
#[derive(Debug, Deserialize)]
struct Step {
    shot: Option<String>,
}

/// The comparison of one pair of pictures.
#[derive(Debug)]
struct Shot {
    case: String,
    name: String,
    ratio: usize,
    findings: Vec<(Finding, Outcome)>,
}

/// How a finding is judged.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// Not in the list.
    New,
    /// In the list, with its reason.
    Known(String),
}

/// The command line of `widget-parity`.
#[derive(Debug, PartialEq, Eq)]
struct Options {
    kit: PathBuf,
    report: Option<PathBuf>,
    /// The cases to compare; all if empty.
    cases: Vec<String>,
}

impl Options {
    fn parse(args: &[String]) -> Option<Self> {
        let (kit, rest) = args.split_first()?;
        let mut options = Self {
            kit: PathBuf::from(kit),
            report: None,
            cases: Vec::new(),
        };
        let mut rest = rest.iter();
        while let Some(flag) = rest.next() {
            let value = rest.next()?;
            match flag.as_str() {
                "--report" => options.report = Some(PathBuf::from(value)),
                "--case" => options.cases.push(value.clone()),
                _ => return None,
            }
        }
        Some(options)
    }

    fn selects(&self, case: &str) -> bool {
        self.cases.is_empty() || self.cases.iter().any(|selected| selected == case)
    }
}

/// Runs the `widget-parity` command.
#[allow(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::redundant_pub_crate,
    reason = "CLI tool: the result is its output; only `main` calls it"
)]
pub(super) fn run(args: &[String]) -> ExitCode {
    let Some(options) = Options::parse(args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match check(&data_dir(), &options) {
        Ok(problems) if problems.is_empty() => {
            println!("widget-parity: ok");
            ExitCode::SUCCESS
        }
        Ok(problems) => {
            for problem in &problems {
                println!("{problem}\n");
            }
            println!("widget-parity: {} problem(s)", problems.len());
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("widget-parity: {error}");
            ExitCode::from(2)
        }
    }
}

/// `tools/widget_parity` of this repository; both design systems
/// (Material and Cupertino cases) share the one data directory.
fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/widget_parity")
}

/// Compares all shots and returns everything that has to be fixed or listed.
fn check(data: &Path, options: &Options) -> Result<Vec<String>, String> {
    let mut known = KnownDifferences::load(&data.join("known.toml"))?;
    let reference = data.join("reference");
    let kit = options.kit.as_path();
    let mut names = shot_names(&data.join("cases.json"))?;
    if let Some(unknown) = options
        .cases
        .iter()
        .find(|case| !names.iter().any(|shot| shot.case == **case))
    {
        return Err(format!("unknown case {unknown}"));
    }
    names.retain(|shot| options.selects(&shot.case));
    known
        .difference
        .retain(|entry| options.selects(&entry.case));
    let shots = in_parallel(&names, |shot| {
        let file = format!("{}/{}.png", shot.case, shot.name);
        let findings = compare(
            &Picture::load(&reference.join(&file))?,
            &Picture::load(&kit.join(&file))?,
        )
        .map_err(|error| format!("{file}: {error}"))?;
        Ok(judge(
            shot.case.clone(),
            shot.name.clone(),
            shot.ratio,
            findings,
            &known,
        ))
    })
    .into_iter()
    .collect::<Result<Vec<_>, String>>()?;
    if let Some(report) = &options.report {
        let absolute = |path: &Path| fs::canonicalize(path).map_err(|error| format!("{error}"));
        fs::write(
            report,
            report::html(&shots, &absolute(&reference)?, &absolute(kit)?),
        )
        .map_err(|error| format!("{}: {error}", report.display()))?;
    }
    Ok(problems(&shots, &known))
}

/// `work` on every item, spread over all cores; the results keep their order.
fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = thread::available_parallelism().map_or(1, NonZero::get);
    // Small batches: pictures differ a lot in size.
    let size = items.len().div_ceil(threads * 8).max(1);
    let batches = Mutex::new(items.chunks(size).enumerate());
    let mut done: Vec<(usize, Vec<R>)> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        // Taken in its own statement so the lock is free
                        // while the batch is worked on.
                        let batch = batches
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .next();
                        let Some((index, batch)) = batch else {
                            break done;
                        };
                        done.push((index, batch.iter().map(&work).collect()));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|payload| panic::resume_unwind(payload))
            })
            .collect()
    });
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().flat_map(|(_, results)| results).collect()
}

/// One shot of `cases.json`.
#[derive(Debug)]
struct ShotName {
    case: String,
    name: String,
    /// The Flutter builder of the case.
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests read it"))]
    widget: String,
    ratio: usize,
}

/// Every shot in `cases.json`.
fn shot_names(path: &Path) -> Result<Vec<ShotName>, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let cases: Cases =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(cases
        .cases
        .into_iter()
        .flat_map(|case| {
            let Case {
                id,
                widget,
                dpr,
                steps,
            } = case;
            let widget = widget.unwrap_or_else(|| id.clone());
            steps
                .into_iter()
                .filter_map(|step| step.shot)
                .map(move |name| ShotName {
                    case: id.clone(),
                    name,
                    widget: widget.clone(),
                    ratio: dpr,
                })
        })
        .collect())
}

/// Looks up every finding in the list.
fn judge(
    case: String,
    name: String,
    ratio: usize,
    findings: Vec<Finding>,
    known: &KnownDifferences,
) -> Shot {
    let findings = findings
        .into_iter()
        .filter_map(|finding| {
            let outcome = known
                .difference
                .iter()
                .find(|entry| entry.covers(&case, &name, ratio, &finding))
                .map(|entry| Outcome::Known(entry.reason.clone()))
                .or_else(|| (!finding.marginal).then_some(Outcome::New))?;
            Some((finding, outcome))
        })
        .collect();
    Shot {
        case,
        name,
        ratio,
        findings,
    }
}

/// New findings, and entries of the list that are no longer true.
fn problems(shots: &[Shot], known: &KnownDifferences) -> Vec<String> {
    let mut problems = Vec::new();
    for shot in shots {
        for (finding, outcome) in &shot.findings {
            if *outcome == Outcome::New {
                problems.push(format!(
                    "new difference in {}/{}:\n{}",
                    shot.case,
                    shot.name,
                    known::entry(&shot.case, &shot.name, shot.ratio, finding)
                ));
            }
        }
    }
    for entry in &known.difference {
        let title = format!("{}/{} {:?}", entry.case, entry.shot, entry.area);
        if entry.case.starts_with(CONTROL_PREFIX) {
            problems.push(format!(
                "{title}: control cases must not have known differences"
            ));
        }
        let found = shots.iter().any(|shot| {
            shot.findings
                .iter()
                .any(|(finding, _)| entry.covers(&shot.case, &shot.name, shot.ratio, finding))
        });
        if !found && !entry.may_stay_away() {
            problems.push(format!(
                "{title}: this difference is gone, remove it from known.toml"
            ));
        }
    }
    problems
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a failing helper is a failing test"
)]
mod tests {
    use super::compare::{Finding, compare};
    use super::known::{KnownDifference, KnownDifferences};
    use super::picture::Picture;
    use super::{Options, ShotName, data_dir, in_parallel, judge, problems, shot_names};
    use std::fs;
    use std::path::{Path, PathBuf};

    fn children(path: &Path) -> Vec<PathBuf> {
        let mut children: Vec<PathBuf> = fs::read_dir(path)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        children.sort();
        children
    }

    /// The comparison is only worth something if it finds mistakes.
    #[test]
    fn every_deliberate_mistake_is_found() {
        let data = data_dir();
        let mut faults = Vec::new();
        for case in children(&data.join("faults")) {
            for shot in children(&case) {
                let reference = data
                    .join("reference")
                    .join(shot.strip_prefix(data.join("faults")).unwrap())
                    .with_extension("png");
                for fault in children(&shot) {
                    faults.push((reference.clone(), fault));
                }
            }
        }
        in_parallel(&faults, |(reference, fault)| {
            let reference = Picture::load(reference).unwrap();
            let findings = compare(&reference, &Picture::load(fault).unwrap()).unwrap();
            assert!(
                findings.iter().any(|finding| !finding.marginal),
                "missed {}",
                fault.display()
            );
        });
        let count = faults.len();
        assert!(count >= 21, "only {count} deliberate mistakes");
    }

    #[test]
    fn equal_pictures_have_no_findings() {
        let data = data_dir();
        let shots = shot_names(&data.join("cases.json")).unwrap();
        in_parallel(&shots, |ShotName { case, name, .. }| {
            let path = data.join(format!("reference/{case}/{name}.png"));
            let picture = Picture::load(&path).unwrap();
            assert_eq!(compare(&picture, &picture).unwrap(), []);
        });
    }

    #[test]
    fn results_keep_the_order_of_the_items() {
        let items: Vec<usize> = (0..1000).collect();
        assert_eq!(in_parallel(&items, |item| *item), items);
        assert_eq!(in_parallel(&[] as &[usize], |item| *item), [] as [usize; 0]);
    }

    #[test]
    fn cases_can_be_selected() {
        let parse = |args: &[&str]| {
            Options::parse(&args.iter().map(ToString::to_string).collect::<Vec<_>>())
        };
        let options = parse(&["out", "--case", "a", "--case", "b"]).unwrap();
        assert!(options.selects("a") && options.selects("b") && !options.selects("c"));
        assert!(parse(&["out"]).unwrap().selects("c"));
        assert_eq!(parse(&["out", "--case"]), None);
        assert_eq!(parse(&[]), None);
    }

    /// CI compares committed pictures and never compiles the Dart side, so
    /// this is what notices a builder that is missing from the recorder.
    #[test]
    fn every_case_has_a_flutter_builder() {
        let data = data_dir();
        // Material builders live in `cases.dart`, Cupertino builders
        // in `cupertino_cases.dart`.
        let recorder = fs::read_to_string(data.join("flutter/lib/cases.dart")).unwrap()
            + &fs::read_to_string(data.join("flutter/lib/cupertino_cases.dart")).unwrap();
        for ShotName { widget: case, .. } in shot_names(&data.join("cases.json")).unwrap() {
            assert!(
                recorder.contains(&format!("'{case}':")),
                "cases.dart/cupertino_cases.dart has no builder for {case}"
            );
        }
    }

    fn finding(shape: u8) -> Finding {
        Finding {
            area: [40, 40, 80, 60],
            pixels: 100,
            shape,
            tone: 10.0,
            hue: 0.0,
            gap: 0,
            marginal: false,
        }
    }

    fn list(case: &str, area: [usize; 4]) -> KnownDifferences {
        KnownDifferences {
            difference: vec![KnownDifference {
                case: case.to_owned(),
                shot: "rest".to_owned(),
                area,
                shape: 70,
                tone: 10.0,
                hue: 0.0,
                gap: 0,
                reason: "test".to_owned(),
            }],
        }
    }

    fn check(known: &KnownDifferences, findings: Vec<Finding>) -> usize {
        let shot = judge("button".to_owned(), "rest".to_owned(), 2, findings, known);
        problems(&[shot], known).len()
    }

    #[test]
    fn a_known_difference_is_accepted_until_it_grows_or_goes_away() {
        let known = list("button", [20, 20, 40, 30]);
        assert_eq!(check(&known, vec![finding(70)]), 0);
        // Stronger than before: a new difference, and the entry is stale.
        assert_eq!(check(&known, vec![finding(90)]), 2);
        assert_eq!(check(&known, vec![]), 1);
        // Another place.
        let elsewhere = list("button", [0, 0, 10, 10]);
        assert_eq!(check(&elsewhere, vec![finding(70)]), 2);
    }

    #[test]
    fn a_marginal_finding_neither_fails_nor_has_to_appear() {
        let marginal = Finding {
            shape: 4,
            tone: 4.2,
            marginal: true,
            ..finding(0)
        };
        let elsewhere = list("button", [0, 0, 10, 10]);
        // Not listed: no new difference, only the unrelated entry is stale.
        assert_eq!(check(&elsewhere, vec![marginal]), 1);
        let mut known = list("button", [20, 20, 40, 30]);
        known.difference[0].shape = 4;
        known.difference[0].tone = 4.2;
        assert_eq!(check(&known, vec![marginal]), 0);
        assert_eq!(check(&known, vec![]), 0);
        // A clear one still has to be listed.
        let clear = Finding {
            marginal: false,
            ..marginal
        };
        assert_eq!(check(&elsewhere, vec![clear]), 2);
    }

    /// A square with a faint line through it: neither shape nor tone sees
    /// it, the gap measure does.
    #[test]
    fn a_hairline_through_an_even_area_is_a_gap() {
        let square = |seam: u8| Picture {
            width: 40,
            height: 40,
            pixels: (0..1600)
                .map(|index| {
                    if index % 40 == 20 {
                        [seam; 3]
                    } else {
                        [100; 3]
                    }
                })
                .collect(),
        };
        let findings = compare(&square(100), &square(130)).unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].gap, 30);
        assert!(findings[0].shape <= super::compare::SHAPE_LIMIT);
        assert_eq!(compare(&square(100), &square(115)).unwrap(), []);
    }

    #[test]
    fn a_gap_needs_its_own_entry() {
        let gap = Finding {
            gap: 30,
            ..finding(20)
        };
        let mut known = list("button", [20, 20, 40, 30]);
        assert_eq!(check(&known, vec![gap]), 2);
        known.difference[0].shape = 20;
        known.difference[0].gap = 30;
        assert_eq!(check(&known, vec![gap]), 0);
    }

    #[test]
    fn a_control_case_cannot_be_listed() {
        let known = list("control_box", [20, 20, 40, 30]);
        let shot = judge(
            "control_box".to_owned(),
            "rest".to_owned(),
            2,
            vec![finding(70)],
            &known,
        );
        assert_eq!(problems(&[shot], &known).len(), 1);
    }
}
