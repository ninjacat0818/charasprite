# Contributing

## Setting up a clone

Install [rustup](https://rustup.rs/), then, once per clone:

```sh
cargo xtask setup
```

It turns on the [Git hooks](#git-hooks) (`core.hooksPath`), and adds `rustfmt` and `clippy`. It
can be run again at any time.

Before opening a pull request, run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## Branches

Changes reach `main` by pull request only, the maintainers' too: nothing is pushed to it
directly.

Name a branch `<type>/<short-description>`: a type of [commit](#commit-messages), and a few
words in kebab-case, such as `feat/gui-color-picker` or `fix/missing-palette`. The crate can be
left out. The branch is deleted once merged.

Names that tools choose are fine as they are: Dependabot's, and `revert-<number>-<branch>` of
GitHub's Revert button. A revert made by hand goes on `revert/<short-description>`.

A [Git hook](#git-hooks) checks the names of new branches when they are pushed.

## Git hooks

Once [turned on](#setting-up-a-clone), these hooks check what you commit and push:

- `pre-commit`: the commit is not made on `main`, and the staged Rust files are formatted.
- `commit-msg`: the message follows the rules [below](#commit-messages).
- `pre-push`: the branches the push creates are [named](#branches) by the rules.

They run `cargo xtask`, so the first commit after a change to `xtask` waits for a build.
`--no-verify` skips them, on `git commit` and `git push`.

## Commit messages

Commits follow [Conventional Commits](https://www.conventionalcommits.org/), with the crate as
the scope:

```text
feat(gui): Add a color picker
fix(format): Refuse a rig without joints
docs: Describe the registry index
```

- **Type**: what kind of change it is, for whoever uses the crate:
  - `feat`: something new
  - `fix`: a defect corrected
  - `perf`: faster or smaller, otherwise the same
  - `refactor`: code changed, behavior not
  - `test`: tests only
  - `docs`: documentation only
  - `build`: manifests, dependencies, packaging and `xtask`
  - `ci`: workflows
  - `chore`: anything else
- **Scope**: the crate's directory under `crates/` (`format`, `package-cli`, ...), or `deps` for
  raised dependencies (`build(deps)`). When a commit changes several crates, name the one it is
  about, or two (`feat(format, package): ...`). Leave the scope out when the change belongs to
  no crate or to the whole workspace.
- **Breaking changes**: `!` before the colon (`feat(format)!: ...`), and a `BREAKING CHANGE:`
  footer saying what breaks and what to do about it.
- **After the colon**: the imperative, starting with a capital and without a final period. The
  whole subject stays within about 72 characters.
- **Body**: when the subject does not make it clear, why the change is made, wrapped at 72.
- **Reverts**: keep the subject git or GitHub writes, `Revert "feat(gui): ..."`, or
  `Reapply "feat(gui): ..."` for the revert of a revert: there is no `revert` type. Add to the
  body why it is reverted.

A [Git hook](#git-hooks) checks the format, that the scope exists, and that the type fits the
files changed. What it is sure of stops the commit; what it only suspects is a warning. It goes
by the endings of words and the paths of files, so it can be wrong: `git commit --no-verify`
skips it.

## Pull requests

Pull requests are squashed into one commit, with their title as its subject and their
description as its body. CI checks both by the same rules as commit messages, so a
`BREAKING CHANGE:` footer goes in the description. The commits inside a pull request can be
named freely.
