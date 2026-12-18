# neuro_core

A modular `no_std` Rust kernel exploring low-level safety, synchronization, and sovereign control logic.

- **Author:** Fadi Zeidan (`@zeidanf03-arch`)
- **ORCID:** `0009-0006-0225-7856`
- **Environment:** Rust (`no_std`, targeting embedded/low-level systems such as `thumbv7em-none-eabihf`)

---

## Core Focus

- **Memory & Type Safety:** Leveraging Rust's ownership model and `no_std` constraints to minimize runtime overhead and unsafe assumptions.
- **Synchronization & Timing:** Designing predictable timing, epoch/state validation, and controlled lock/veto mechanics.
- **Sovereign Control Logic:** Keeping clear, deterministic boundaries and human-aligned safeguards at the system level.
- **MetaGovernor:** Tracks synchronization and control telemetry, recommends resets, and can safely tighten or relax epoch-drift limits within configured bounds.
- **Continuous Evolution Gate:** Applies cooldowns and per-window change budgets to MetaGovernor evaluations.

---

## Usage

The runnable [`sovereign_session` example](examples/sovereign_session.rs) demonstrates creating a session, synchronizing it, locking and unlocking it, applying a veto, and resetting to `Idle`. Run it with:

```sh
cargo run --example sovereign_session
```

## Verification

`cargo test` passes all 23 tests, including lifecycle, MetaGovernor adaptation, cooldown, and change-budget coverage. Example targets also pass `cargo check --examples`.

---

## Project Status

Active engineering and documentation phase. Modules, tests, and examples are organized iteratively.
