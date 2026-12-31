# Vendored P2P codec

`ergo-primitives`, `ergo-ser` and `ergo-p2p` are copied from https://github.com/arkadianet/ergo at its release
v0.19.0, commit 15f7c8d3e369a5f228230fd8a0d7a020268d8fa9 (2026-12-31), licensed MIT OR Apache-2.0 (LICENSE-MIT,
LICENSE-APACHE in this directory).

Checked 2026-12-31 against that commit: the repository is public, its workspace licence is `MIT OR Apache-2.0`, the
two licence files here are byte-identical to its own, and every file under the three crates is identical to its own
but for two, each with one change:

- `ergo-ser/Cargo.toml` and `ergo-p2p/Cargo.toml`: the four lines that name the crate's integration tests are taken
  out (`[[test]]`, `name = "it"`, `path = "tests/it/main.rs"` and the empty line after), because those tests are
  not copied and cargo refuses a manifest that names a file that is not there.

Not copied: each crate's `tests/` directory, but for one file its unit tests are built from
(`ergo-ser/tests/support/sigma_type_recursive_writer.rs`).

Copied beside the crates, unchanged, because the crates' unit tests read them: `docs/compatibility.md`, and under
`test-vectors/` the 37 files the unit tests name (2.5 MB; the repository's `test-vectors/` is 93 MB). With them
`cargo test --workspace` passes; a unit test that would pass over a file it does not find was not looked for.

The crates take their version, edition, lints, the Rust they ask for and their dependencies' versions from the
workspace they are in, which here is this repository's `Cargo.toml` and not upstream's: upstream asks for Rust
1.99.0, and the copy is built and tested here on 1.98.1. Its serializer's tests are built at upstream's own
optimisation level (`[profile.test]` there, `[profile.test.package.*]` here).

They were here so the proof of concept could speak the Ergo peer protocol from day one. Since 2026-11-25 the
wallet speaks it through a codec of its own (`crates/tachys-net/src/wire.rs`), and nothing here is in the
program or in the phone's library: these crates are built for the tests only, which hold the wallet's codec to
this one, byte for byte and both ways (`crates/tachys-net/tests/wire.rs`, the `peer_message` fuzz target), and
use it to stand in for a node. Where this codec is known to read otherwise than the reference node, those tests
say so and hold the wallet's to the reference.

Before 2026-12-31 the copy was of commit 7670c3be8a5ed57d6c50ee84f9477b026cdcc581 (2026-09-07); what moving it
showed is findings 79 and 80 (`docs/research/findings.md`).
