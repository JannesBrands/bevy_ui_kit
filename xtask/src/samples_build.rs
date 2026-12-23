//! `samples-build` subcommand: builds the widget sample site for one family
//! (or all three sequentially) with Trunk.
//!
//! Defaults match the docs deployment layout: each family is built from
//! `crates/widget_samples` with `--no-default-features --features
//! family-<family>`, a dist directory of `dist/demo/<family>` relative to the
//! workspace root, and a public URL of `/demo/<family>/`. Both the dist
//! directory and public URL can be overridden for single-family builds.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const FAMILIES: [&str; 3] = ["foundation", "material", "cupertino"];
const USAGE: &str = "Usage: cargo run --quiet -p xtask -- samples-build \
                     (--family <foundation|material|cupertino> [--public-url <url>] \
                     [--release] [--dist <dir>] | --all)";

/// Parsed options for one `samples-build` run.
#[derive(Debug)]
struct BuildOptions {
    families: Vec<String>,
    public_url: Option<String>,
    release: bool,
    dist: Option<PathBuf>,
}

/// Entry point for the `samples-build` subcommand; `args` excludes the
/// subcommand name.
#[allow(
    clippy::redundant_pub_crate,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "unreachable_pub deny; CLI progress and errors go to stdout/stderr"
)]
pub(super) fn run(args: &[String]) -> ExitCode {
    let options = match parse_args(args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("samples-build: {error}");
            return ExitCode::from(2);
        }
    };
    let current_dir = match env::current_dir() {
        Ok(dir) => dir,
        Err(error) => {
            eprintln!("samples-build: failed to determine current directory: {error}");
            return ExitCode::FAILURE;
        }
    };
    let Some(root) = crate::find_samples_root(&current_dir) else {
        eprintln!(
            "samples-build: could not find `samples/manifest.toml` or `loc-limit.toml` at or \
             above {}; run xtask from the workspace root",
            current_dir.display()
        );
        return ExitCode::FAILURE;
    };
    for family in &options.families {
        if let Err(error) = build_family(&root, &options, family) {
            eprintln!("samples-build: FAILED: {error}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// Parses `samples-build` arguments; `Ok(None)` means `--help` was
/// requested.
fn parse_args(args: &[String]) -> Result<Option<BuildOptions>, String> {
    if args.len() == 1 && matches!(args[0].as_str(), "--help" | "-h" | "help") {
        return Ok(None);
    }
    let mut family: Option<String> = None;
    let mut all = false;
    let mut public_url: Option<String> = None;
    let mut release = false;
    let mut dist: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--family" {
            let value = next_value(args, &mut index, "--family")?;
            set_once(&mut family, value.to_owned(), "--family")?;
        } else if let Some(value) = arg.strip_prefix("--family=") {
            set_once(&mut family, value.to_owned(), "--family")?;
        } else if arg == "--all" {
            all = true;
        } else if arg == "--release" {
            release = true;
        } else if arg == "--public-url" {
            let value = next_value(args, &mut index, "--public-url")?;
            set_once(&mut public_url, value.to_owned(), "--public-url")?;
        } else if let Some(value) = arg.strip_prefix("--public-url=") {
            set_once(&mut public_url, value.to_owned(), "--public-url")?;
        } else if arg == "--dist" {
            let value = next_value(args, &mut index, "--dist")?;
            set_once(&mut dist, PathBuf::from(value), "--dist")?;
        } else if let Some(value) = arg.strip_prefix("--dist=") {
            set_once(&mut dist, PathBuf::from(value), "--dist")?;
        } else {
            return Err(format!("unknown argument `{arg}`\n{USAGE}"));
        }
        index += 1;
    }

    if all && family.is_some() {
        return Err("specify either `--family <name>` or `--all`, not both".to_owned());
    }
    if all && dist.is_some() {
        return Err("`--dist` cannot be combined with `--all`".to_owned());
    }
    if all && public_url.is_some() {
        return Err("`--public-url` cannot be combined with `--all`".to_owned());
    }
    if let Some(url) = &public_url
        && url.trim().is_empty()
    {
        return Err("`--public-url` must not be empty".to_owned());
    }
    if let Some(path) = &dist
        && path.as_os_str().is_empty()
    {
        return Err("`--dist` must not be empty".to_owned());
    }

    let families: Vec<String> = if all {
        FAMILIES.iter().map(|family| (*family).to_owned()).collect()
    } else if let Some(family) = family {
        if !FAMILIES.contains(&family.as_str()) {
            return Err(format!(
                "unknown family `{family}` (expected foundation, material, or cupertino)"
            ));
        }
        vec![family]
    } else {
        return Err(format!(
            "missing `--family <foundation|material|cupertino>` or `--all`\n{USAGE}"
        ));
    };

    Ok(Some(BuildOptions {
        families,
        public_url,
        release,
        dist,
    }))
}

/// Consumes the next argument as a flag's value.
fn next_value<'a>(args: &'a [String], index: &mut usize, flag: &str) -> Result<&'a str, String> {
    *index += 1;
    args.get(*index)
        .map(String::as_str)
        .ok_or_else(|| format!("`{flag}` requires a value\n{USAGE}"))
}

/// Stores a flag's value, rejecting a second occurrence of the same flag.
fn set_once<T>(slot: &mut Option<T>, value: T, flag: &str) -> Result<(), String> {
    if slot.is_some() {
        return Err(format!("`{flag}` was specified more than once"));
    }
    *slot = Some(value);
    Ok(())
}

/// Builds one family's sample site with Trunk into its dist directory.
#[allow(
    clippy::print_stdout,
    reason = "CLI tool: samples-build prints the Trunk command it runs"
)]
fn build_family(root: &Path, options: &BuildOptions, family: &str) -> Result<(), String> {
    let crate_dir = root.join("crates/widget_samples");
    if !crate_dir.is_dir() {
        return Err(format!(
            "missing widget samples crate directory {}",
            crate_dir.display()
        ));
    }
    let dist = match &options.dist {
        Some(path) if path.is_absolute() => path.clone(),
        Some(path) => root.join(path),
        None => root.join("dist/demo").join(family),
    };
    let public_url = options
        .public_url
        .as_ref()
        .map_or_else(|| format!("/demo/{family}/"), Clone::clone);
    let feature = format!("family-{family}");
    let mut command = Command::new("trunk");
    command.current_dir(&crate_dir);
    command.arg("build");
    command.arg("--no-default-features");
    command.arg("--features");
    command.arg(&feature);
    command.arg("--dist");
    command.arg(&dist);
    command.arg("--public-url");
    command.arg(&public_url);
    if options.release {
        command.arg("--release");
    }

    println!(
        "samples-build: running `trunk build --no-default-features --features {feature} \
         --dist {} --public-url {public_url}{}` in {}",
        dist.display(),
        if options.release { " --release" } else { "" },
        crate_dir.display()
    );
    let status = command.status().map_err(|error| {
        format!("failed to run `trunk` (is it installed and on PATH?): {error}")
    })?;
    if !status.success() {
        return Err(format!(
            "trunk build for family `{family}` failed with status {status}"
        ));
    }
    Ok(())
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "unit tests check CLI argument parsing; unwraps and assertion failures are test failures"
)]
mod tests {
    use super::{BuildOptions, parse_args};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn single_family(values: &[&str]) -> BuildOptions {
        parse_args(&args(values)).unwrap().unwrap()
    }

    #[test]
    fn parses_single_family_options() {
        let options = single_family(&[
            "--family",
            "material",
            "--release",
            "--public-url",
            "/repo/demo/material/",
            "--dist",
            "out/material",
        ]);
        assert_eq!(options.families, vec!["material".to_owned()]);
        assert!(options.release);
        assert_eq!(options.public_url.as_deref(), Some("/repo/demo/material/"));
        assert_eq!(options.dist, Some(std::path::PathBuf::from("out/material")));

        let equals = single_family(&["--family=cupertino", "--dist=dist/cup"]);
        assert_eq!(equals.families, vec!["cupertino".to_owned()]);
        assert!(!equals.release);
        assert_eq!(equals.public_url, None);
        assert_eq!(equals.dist, Some(std::path::PathBuf::from("dist/cup")));
    }

    #[test]
    fn parses_all_families_and_help() {
        let options = single_family(&["--all"]);
        assert_eq!(
            options.families,
            vec![
                "foundation".to_owned(),
                "material".to_owned(),
                "cupertino".to_owned()
            ]
        );
        assert_eq!(options.public_url, None);
        assert_eq!(options.dist, None);
        assert!(!options.release);

        assert!(parse_args(&args(&["--help"])).unwrap().is_none());
        assert!(parse_args(&args(&["--all", "--family", "foundation"])).is_err());
        assert!(parse_args(&args(&["--all", "--dist", "out"])).is_err());
        assert!(parse_args(&args(&["--all", "--public-url", "/x/"])).is_err());
        assert!(parse_args(&args(&["--family", "unknown"])).is_err());
        assert!(parse_args(&args(&[])).is_err());
        assert!(parse_args(&args(&["--family"])).is_err());
        assert!(parse_args(&args(&["--family", "material", "--family", "material"])).is_err());
        assert!(parse_args(&args(&["--bogus"])).is_err());
    }
}
