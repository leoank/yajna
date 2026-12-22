//! `yajna run` (ADR-0031, `docs/reproduce.md`): what a run needs to be made again is recorded on
//! its page, and `shell`, `reproduce` and `diff` use it, here or on another machine.

pub(crate) mod diff;
pub(crate) mod remote;
pub(crate) mod reproduce;
pub(crate) mod shell;

pub(crate) mod record;

use crate::cli::RunAction;
use crate::run::record::record;
use crate::vault::{Res, Vault};

pub fn run(vault: &Vault, action: &RunAction, p: &mut dyn crate::tui::Prompter) -> Res<i32> {
    // a run left out is picked on a terminal, from every run
    let mut pick = |given: &Option<String>, what: &str| {
        crate::complete::given_or_picked(vault, given.as_deref(), &["run"], what, p)
    };
    match action {
        RunAction::Record {
            run,
            commit,
            host,
            env,
            outputs,
        } => record(
            vault,
            &pick(run, "run")?,
            commit.as_deref(),
            host.as_deref(),
            env,
            outputs,
        ),
        RunAction::Shell {
            run,
            command,
            working_tree,
            on,
            ssh,
        } => crate::run::shell::shell(
            vault,
            &pick(run, "run")?,
            command.as_deref(),
            *working_tree,
            on.as_deref(),
            ssh,
        ),
        RunAction::Clean {
            run,
            force,
            on,
            ssh,
            dry_run,
        } => crate::run::shell::clean(vault, run.as_deref(), *force, on.as_deref(), ssh, *dry_run),
        RunAction::Diff { a, b } => {
            let a = pick(a, "first run")?;
            let b = pick(b, "second run")?;
            crate::run::diff::diff(vault, &a, &b)
        }
        RunAction::Reproduce {
            run,
            tolerance,
            out_root,
            on,
            ssh,
        } => crate::run::reproduce::reproduce(
            vault,
            &pick(run, "run")?,
            *tolerance,
            out_root,
            on.as_deref(),
            ssh,
        ),
    }
}
