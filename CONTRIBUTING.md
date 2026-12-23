# Contributing to pamba

Every pull request to `main` runs the checks of
[`shuwariafrica/public-crates`](https://github.com/shuwariafrica/public-crates), which the
organisation requires on this repository; it holds no workflow of its own. A first-time
contributor's run waits until a maintainer approves it.

## The checks, as you run them

The toolchain is the one `rust-toolchain.toml` names, which rustup installs. `cargo deny` and
`cargo semver-checks` are public-crates' versions, held to a digest in its `mise.lock`:

```
git clone https://github.com/shuwariafrica/public-crates
mise -C public-crates install --locked cargo-deny github:obi1kenobi/cargo-semver-checks
export PATH="$(mise -C public-crates where cargo-deny):$(mise -C public-crates where github:obi1kenobi/cargo-semver-checks):$PATH"
```

Then, in this repository, in the order the checks run them:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps --locked
cargo package --workspace --locked
cargo deny check
cargo semver-checks
```

`cargo semver-checks` compares each crate with its last release on crates.io; before a crate's
first release the checks skip it and say so in the run's summary. While public-crates' `projects.json`
lists a git source for this project, the checks skip `cargo package`, which resolves from crates.io
alone, and name the release each source awaits.

Before those, the checks refuse a tree:

- whose toolchain is anything but one exact release, in `rust-toolchain.toml` alone: no
  `rust-toolchain` file, no `path`, no channel such as `stable`;
- in which a publishable crate states no `rust-version`, or it or the workspace's is above that
  release;
- whose crates are not all under the one licence `LICENSE` holds;
- whose `Cargo.lock` takes a package from a git source public-crates' `projects.json` does not list
  for this project, or at a revision off the first-parent line of the branch it names.

A crate's `rust-version` below that release is the lowest it builds on, and on every platform the
checks build its library there with default features, with all features and, where it declares
defaults, with none: `cargo +<rust-version> build --lib -p <crate>`, then with `--all-features` and
`--no-default-features`, in a copy of the workspace without `Cargo.lock`, so the release resolves
its dependencies afresh.

## What a screen reader reads

A program's own test reads its window by its outline, so what the outline says of a view must be
what a screen reader reads of it. On Windows, at a signed-in desktop:

```
cargo run -p accessibility
```

It draws each kind of view, reads it by UI Automation and says where the two differ; it ends with 1
where they do. A new kind of view, or a new thing said of one, takes a case in
`tools/accessibility/src/cases.rs`. The checks do not run it, since it needs a desktop.

## What a hand does

`cargo test` opens no window, so what a hand and a keyboard meet in one is held by files of steps
in `tools/hand/steps`, each naming what a person did and what she must then see. On Windows, at a
signed-in desktop nobody else is using, in Windows PowerShell:

```
cargo build --workspace
powershell -ExecutionPolicy Bypass -File tools/hand/run.ps1 -Programs target/debug -Report steps.txt
```

It starts each program the steps name, moves the pointer and strikes the keys itself, and writes a
line for each file: `ok`, or `FAIL` with the step it stopped at. A fault that only a hand found takes
a file of steps, or a line in one; `tools/hand/hand.ps1` says what a step can be.

## Changing what the checks check

A pull request fails, by the name of each file, when it changes any of:

- `.cargo/config.toml` or `.cargo/config`;
- `deny.toml`;
- `clippy.toml` or `.clippy.toml`;
- `rustfmt.toml` or `.rustfmt.toml`;
- `rust-toolchain.toml` or `rust-toolchain`;
- any file under `.github/`;
- a manifest's `[lints]` or `[workspace.lints]`, or its `rust-version`.

A tree may hold any of them; only a change fails. Such a pull request lands only by an
organisation owner's deliberate merge, which covers the configuration change alone: the checks
above must still pass.

One change passes as data: raising the toolchain. `rust-toolchain.toml` changes its `channel`
alone, from one exact stable release to a later one, each publishable crate's `rust-version`, and
the workspace's, that named the earlier release moves to the later one in the same pull request,
and each one below it stays as it is. Dependabot's toolchain pull request changes the channel only,
so it fails until each `rust-version` that names the earlier release is moved on its branch.
