//! Tasks of the workspace, run as `cargo xtask <task>`: `setup` prepares a fresh clone,
//! `pre-commit`, `commit-msg` and `pre-push` check commits and branch names for the hooks in
//! `.githooks`, and `pr-message` checks pull requests for CI. The rules are in
//! `CONTRIBUTING.md`.

pub mod commit_msg;
pub mod pre_commit;
pub mod pre_push;
pub mod setup;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
