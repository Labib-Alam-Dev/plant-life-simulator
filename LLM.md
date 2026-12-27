# LLM.md

Context for AI agents working on this project, and a log of every change. The owner asked for both:
read this first, and add a line to the log with each change you make.

## The game

A realistic 3D game in which every plant starts as a seed in its natural habitat. The player grows one
seed among rival seeds, saplings and mature trees, and controls its roots, branches and leaves. Soil is
a 3D grid of nutrients and water. The winning strategy is to grow the way the mature trees of the same
species already grow. Spreading enough seed wins; dying first loses. The owner wants Blood and Rust,
and subagents for different kinds of work.

The plan is at https://claude.ai/artifact/YVgibG2PYUjLdvNUbNXJKY. Building the game waits for the owner's edits to it.

## Languages

- **Blood** here means [anomalyco/blood](https://github.com/anomalyco/blood) (blood-lang.org), first
  released in December 2026. It is not `jkindrix/blood`, an unrelated language with the same name.
- It is pre-alpha and changes between releases, so `sim/package.blood` pins the version (`toolchain`).
  Upgrade on purpose, in its own change.
- Run `blood guide`, `blood guide traps` and `blood guide ffi` for the language as installed. Don't
  write it from memory.
- Blood has no 3D engine. It owns the simulation (`sim/`); Rust owns the window, rendering and input.
- Rust loads the simulation as a shared library at run time, because Blood can't build static libraries
  for Windows. Change `ABI_VERSION` in Rust and `c_abi_version` in Blood together.
- Blood's Windows support is experimental, and its ownership checker still accepts some unsafe programs.

## Layout

- `sim/`: the Blood simulation core, with no file, network or clock access
- `crates/sim-bridge/`: builds and loads `sim/`, and gives it a safe Rust interface
- `scripts/`: sets up a machine

## Git

This repository uses Git's SHA-256 object format. Tools need to support it: `actions/checkout` must be v7 or
later, and `git init` needs `--object-format=sha256` before fetching from it.

## Commands

- `cargo test` builds the Blood library and runs the Rust tests
- `cd sim && blood check && blood test` runs the Blood tests
- `cargo run --release --example speed` compares Blood and Rust on one soil step

## Change log

- 2026-12-27: Set up the Blood and Rust workspace, with one soil-spreading function in Blood called and
  tested from Rust, setup scripts for Windows and Linux, and CI for both.
- 2026-12-27: Linked the plan from this file and moved CI to checkout v7, which this repository needs.
- 2026-12-27: Made the setup scripts retry the Blood installer download, after a Windows CI run hit a GitHub 503.
