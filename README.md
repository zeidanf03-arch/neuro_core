# neuro_core

A modular `no_std` Rust library for session-state control and epoch/sequence synchronization.

## Usage

The runnable [`sovereign_session` example](examples/sovereign_session.rs) demonstrates creating a session, synchronizing it, locking and unlocking it, applying a veto, and resetting to `Idle`. Run it with:

```sh
cargo run --example sovereign_session
```

## Verification

`cargo test` passes all 12 tests, including the end-to-end session lifecycle. Example targets also pass `cargo check --examples`.
