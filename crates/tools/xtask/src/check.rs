//! `cargo xtask check`: what CI checks, in one ordered run. CI's `quality`,
//! `frontend` and two `rust` jobs each run one [`Group`] of it.
use crate::docker;
use crate::npm::{self, Script};
use crate::process;
use anyhow::{Result, bail};
use clap::ValueEnum;
use std::process::Command;
use std::time::Instant;
use strum::{EnumIter, IntoEnumIterator};

/// The checks of one CI job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Group {
    /// Formatting, clippy, tests and doctests of the Cargo workspace.
    Rust,
    /// Lint, formatting, contracts, typecheck, bundle and tests of frontend/.
    Frontend,
    /// The Python checks: script and TV package tests, the acceptance
    /// runner's lint, types, layers and tests, and the documentation links.
    Scripts,
}

/// One check. Steps run in declaration order, which matters twice: stale
/// contracts fail as such before the typecheck reports their symptoms, and
/// the bundle in `frontend/dist` exists before the TV tests read it and
/// before Rust compiles the hosts, so they embed the real portal rather than
/// the "not built" page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter)]
enum Step {
    RustFormat,
    FrontendLint,
    FrontendFormat,
    Contracts,
    Typecheck,
    Bundle,
    FrontendTests,
    Clippy,
    RustTests,
    Doctests,
    ScriptTests,
    PackageTests,
    RunnerLint,
    RunnerFormat,
    RunnerTypes,
    RunnerLayers,
    RunnerTests,
    DocLinks,
}

impl Step {
    fn group(self) -> Group {
        match self {
            Self::RustFormat | Self::Clippy | Self::RustTests | Self::Doctests => Group::Rust,
            Self::FrontendLint
            | Self::FrontendFormat
            | Self::Contracts
            | Self::Typecheck
            | Self::Bundle
            | Self::FrontendTests => Group::Frontend,
            Self::ScriptTests
            | Self::PackageTests
            | Self::RunnerLint
            | Self::RunnerFormat
            | Self::RunnerTypes
            | Self::RunnerLayers
            | Self::RunnerTests
            | Self::DocLinks => Group::Scripts,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::RustFormat => "Rust formatting",
            Self::FrontendLint => "frontend lint",
            Self::FrontendFormat => "frontend formatting",
            Self::Contracts => "generated contracts",
            Self::Typecheck => "frontend typecheck",
            Self::Bundle => "frontend bundle",
            Self::FrontendTests => "frontend tests",
            Self::Clippy => "clippy",
            Self::RustTests => "Rust tests",
            Self::Doctests => "doctests",
            Self::ScriptTests => "script tests",
            Self::PackageTests => "TV package tests",
            Self::RunnerLint => "acceptance runner lint",
            Self::RunnerFormat => "acceptance runner formatting",
            Self::RunnerTypes => "acceptance runner types",
            Self::RunnerLayers => "acceptance runner layers",
            Self::RunnerTests => "acceptance runner tests",
            Self::DocLinks => "documentation links",
        }
    }

    fn command(self) -> Command {
        let cargo = |args: &[&str]| process::command("cargo", args);
        let python = |args: &[&str]| {
            let mut command = process::command("python3", args);
            command.env("PYTHONDONTWRITEBYTECODE", "1");
            command
        };
        // The runner's own locked environment (docs/developers/acceptance.md).
        let runner = |args: &[&str]| {
            let mut command = process::command(
                "uv",
                &["run", "--locked", "--directory", "scripts/acceptance"],
            );
            command.args(args).env("PYTHONDONTWRITEBYTECODE", "1");
            command
        };
        match self {
            Self::RustFormat => cargo(&["fmt", "--all", "--check"]),
            Self::FrontendLint => Script::Lint.command(),
            Self::FrontendFormat => Script::FormatCheck.command(),
            // The command a developer runs: it builds and runs the exporter.
            Self::Contracts => cargo(&["xtask", "codegen", "--check"]),
            Self::Typecheck => Script::Typecheck.command(),
            Self::Bundle => Script::Bundle.command(),
            Self::FrontendTests => Script::Test.command(),
            Self::Clippy => cargo(&[
                "clippy",
                "--locked",
                "--workspace",
                "--all-targets",
                "--all-features",
                "--",
                "-D",
                "warnings",
            ]),
            Self::RustTests => cargo(&[
                "test",
                "--locked",
                "--workspace",
                "--all-targets",
                "--all-features",
            ]),
            // --all-targets leaves out doctests.
            Self::Doctests => {
                cargo(&["test", "--locked", "--workspace", "--doc", "--all-features"])
            }
            Self::ScriptTests => python(&["-m", "unittest", "discover", "-s", "scripts/tests"]),
            Self::PackageTests => {
                python(&["-m", "unittest", "discover", "-s", "packaging/webos/tests"])
            }
            Self::RunnerLint => runner(&["ruff", "check"]),
            Self::RunnerFormat => runner(&["ruff", "format", "--check"]),
            Self::RunnerTypes => runner(&["pyright"]),
            Self::RunnerLayers => runner(&["lint-imports"]),
            Self::RunnerTests => runner(&["pytest"]),
            Self::DocLinks => python(&["scripts/check-doc-links.py"]),
        }
    }
}

/// The steps of `groups` (of every group when empty), in order.
fn steps(groups: &[Group]) -> impl Iterator<Item = Step> {
    Step::iter().filter(move |step| groups.is_empty() || groups.contains(&step.group()))
}

/// Runs the steps of `groups` (every step when empty) in order, timing each.
/// It stops at the first failure unless `keep_going`, which runs every step
/// and reports all failures at the end. The npm packages are installed only
/// for frontend steps, so the other groups need no Node.js.
///
/// The Rust checks cover the host's platform only; `with_docker` also runs
/// them for Linux in the Docker build image. Otherwise a note names the
/// platform whose code was not checked here (CI checks both).
pub fn run(groups: &[Group], keep_going: bool, with_docker: bool) -> Result<()> {
    if with_docker && cfg!(target_os = "linux") {
        bail!(
            "--with-docker checks Linux code from macOS; on Linux, `cargo xtask check` already does"
        );
    }
    if steps(groups).any(|step| step.group() == Group::Frontend) {
        npm::install_if_stale()?;
    }
    let rust = steps(groups).any(|step| step.group() == Group::Rust);
    let linux_in_docker = rust && with_docker;
    let mut checks: Vec<(&str, Result<Command>)> = steps(groups)
        .map(|step| (step.name(), Ok(step.command())))
        .collect();
    if linux_in_docker {
        checks.push((
            "Linux Rust checks in Docker",
            docker::linux_checks(keep_going),
        ));
    }
    let started = Instant::now();
    let total = checks.len();
    let mut ran = 0;
    let mut failed = Vec::new();
    for (index, (name, command)) in checks.into_iter().enumerate() {
        ran = index + 1;
        eprintln!("==> {name}");
        let step_started = Instant::now();
        let result = command.and_then(process::run);
        let took = process::duration(step_started.elapsed());
        match result {
            Ok(()) => eprintln!("ok: {name} ({took})"),
            Err(error) => {
                eprintln!("FAILED: {name} ({took}): {error:#}");
                failed.push(name);
                if !keep_going {
                    break;
                }
            }
        }
    }
    if rust {
        let unchecked = if cfg!(target_os = "macos") {
            (!linux_in_docker)
                .then_some("Linux-only code was not checked (--with-docker checks it)")
        } else {
            Some("macOS-only code was not checked")
        };
        if let Some(unchecked) = unchecked {
            eprintln!("note: {unchecked}; CI checks both platforms.");
        }
    }
    let took = process::duration(started.elapsed());
    if failed.is_empty() {
        eprintln!("All {total} checks passed ({took}).");
        return Ok(());
    }
    bail!(failure_summary(&failed, ran, total, keep_going, &took))
}

fn failure_summary(
    failed: &[&str],
    ran: usize,
    total: usize,
    keep_going: bool,
    took: &str,
) -> String {
    let count = failed.len();
    let names = failed.join(", ");
    if keep_going {
        format!("{count} of {total} checks failed ({took}): {names}")
    } else {
        let skipped = total - ran;
        format!(
            "{count} of {total} checks failed ({took}): {names}; stopped after {ran}, {skipped} skipped (--keep-going continues after failures)"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(step: Step) -> usize {
        Step::iter().position(|s| s == step).unwrap()
    }

    #[test]
    fn early_failure_reports_checks_run_and_skipped() {
        assert_eq!(
            failure_summary(&["clippy"], 4, 20, false, "3s"),
            "1 of 20 checks failed (3s): clippy; stopped after 4, 16 skipped (--keep-going continues after failures)"
        );
    }

    #[test]
    fn last_check_failure_reports_zero_skipped() {
        assert_eq!(
            failure_summary(&["documentation links"], 20, 20, false, "3s"),
            "1 of 20 checks failed (3s): documentation links; stopped after 20, 0 skipped (--keep-going continues after failures)"
        );
    }

    #[test]
    fn keep_going_reports_every_failure() {
        assert_eq!(
            failure_summary(&["clippy", "documentation links"], 20, 20, true, "3s"),
            "2 of 20 checks failed (3s): clippy, documentation links"
        );
    }

    #[test]
    fn contracts_are_checked_before_the_typecheck() {
        assert!(position(Step::Contracts) < position(Step::Typecheck));
    }

    #[test]
    fn the_bundle_exists_before_the_tests_and_rust_embed_it() {
        for step in [
            Step::FrontendTests,
            Step::Clippy,
            Step::RustTests,
            Step::Doctests,
        ] {
            assert!(position(Step::Bundle) < position(step), "{step:?}");
        }
    }

    #[test]
    fn no_group_is_every_step_and_groups_keep_the_order() {
        assert_eq!(steps(&[]).count(), Step::iter().count());
        let selected: Vec<_> = steps(&[Group::Scripts, Group::Rust]).collect();
        assert_eq!(selected.first(), Some(&Step::RustFormat));
        assert_eq!(selected.last(), Some(&Step::DocLinks));
        assert!(selected.iter().all(|step| step.group() != Group::Frontend));
        for &group in Group::value_variants() {
            assert!(steps(&[group]).next().is_some(), "{group:?} is empty");
        }
    }

    #[test]
    fn the_runner_runs_locked_in_its_own_directory() {
        assert_eq!(
            process::display(&Step::RunnerTypes.command()),
            "uv run --locked --directory scripts/acceptance pyright"
        );
    }

    #[test]
    fn clippy_denies_warnings_on_every_target() {
        let line = process::display(&Step::Clippy.command());
        assert!(
            line.ends_with("--all-targets --all-features -- -D warnings"),
            "{line}"
        );
    }
}
