use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use xtask::commit_msg::Report;
use xtask::{commit_msg, pre_commit, pre_push, setup};

/// Checks commits, branch names and pull requests by the rules of CONTRIBUTING.md
#[derive(Parser)]
#[command(name = "cargo xtask")]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Prepare a fresh clone: turn on the Git hooks, and add rustfmt and Clippy
    Setup,
    /// Check that the commit is not made on main and that staged Rust files are formatted; run
    /// by the pre-commit hook
    PreCommit,
    /// Check a commit message, and its type against the staged files; run by the commit-msg hook
    CommitMsg {
        /// The file git wrote the message to
        file: PathBuf,
    },
    /// Check the names of the branches a push creates; run by the pre-push hook, with what git
    /// tells it on standard input
    PrePush,
    /// Check the title and description of a pull request like a commit message, read from
    /// PR_TITLE and PR_BODY; run by the pull-request.yml workflow
    PrMessage {
        /// Commit the changes up to HEAD are counted from
        #[arg(long)]
        base: String,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse().task) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(task: Task) -> xtask::Result<()> {
    let root = commit_msg::root()?;
    match task {
        Task::Setup => setup::setup(root.as_ref()),
        Task::PreCommit => print_report(&pre_commit::pre_commit(root.as_ref())?, "the commit"),
        Task::CommitMsg { file } => {
            let message = std::fs::read_to_string(&file)?;
            let crates = commit_msg::crate_names(root.as_ref())?;
            let report = commit_msg::check(&message, &crates, &commit_msg::staged_changes()?);
            print_report(&report, "the commit message")
        }
        Task::PrePush => {
            let refs = std::io::read_to_string(std::io::stdin())?;
            print_report(&pre_push::check(&refs), "the push")
        }
        Task::PrMessage { base } => {
            let title = std::env::var("PR_TITLE").map_err(|e| format!("PR_TITLE: {e}"))?;
            let description = std::env::var("PR_BODY").unwrap_or_default();
            let crates = commit_msg::crate_names(root.as_ref())?;
            let changes = commit_msg::changes_since(&base)?;
            let report = commit_msg::check_pull_request(&title, &description, &crates, &changes);
            print_report(&report, "the title or description of the pull request")
        }
    }
}

/// Prints what `report` found in `what`, and fails if that has errors.
fn print_report(report: &Report, what: &str) -> xtask::Result<()> {
    // GitHub shows lines written so on the page of the run.
    let (start, end) = match std::env::var_os("GITHUB_ACTIONS") {
        Some(_) => ("::", "::"),
        None => ("", ": "),
    };
    for warning in &report.warnings {
        eprintln!("{start}warning{end}{warning}");
    }
    for error in &report.errors {
        eprintln!("{start}error{end}{error}");
    }
    if !report.errors.is_empty() {
        return Err(format!("{what} breaks the rules in CONTRIBUTING.md").into());
    }
    Ok(())
}
