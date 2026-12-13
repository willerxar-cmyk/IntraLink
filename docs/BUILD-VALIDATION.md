# Build and validation reference

The CI workflows pin Rust 1.96.0. Use the same toolchain for comparable results and retain the checked-in Cargo.lock. Keep build outputs isolated from other projects: if CARGO_TARGET_DIR is set globally, choose an IntraLink-specific build directory for the local process. A shared Cargo build directory can serialize unrelated builds. Platform prerequisites and supported capabilities are documented in [DESKTOP.md](DESKTOP.md), [HARDWARE.md](HARDWARE.md), [PLATFORMS.md](PLATFORMS.md) and [ANDROID.md](ANDROID.md).

## Portable core checks

From the repository root, with dependencies already available locally:

```sh
cargo fmt --all -- --check
cargo clippy --locked --offline -p intralink-core --all-targets -- -D warnings
cargo test --locked --offline -p intralink-core --release -- --test-threads=1
```

These commands check formatting, diagnostics and the core test suite. They do not qualify platform applications, physical capture, input, transport, or a production release. Ignored benchmark tests are not included in the ordinary test suite.

## Evidence and limitations

Recorded measurements and test output are in `benchmarks/`. See [CORE-VALIDATION.md](CORE-VALIDATION.md), [APP-VALIDATION.md](APP-VALIDATION.md) and [PERFORMANCE.md](PERFORMANCE.md) for the scope and limitations of observed results. Use the exact tested revision, build configuration and binary checksum when interpreting benchmark results. A passing local synthetic workload is not evidence of sustained end-to-end 1080p60.

Published preview artifacts and their release notes are available on the [GitHub Releases page](https://github.com/willerxar-cmyk/IntraLink/releases). Preserve versioned artifacts and checksums; do not present unqualified builds as stable releases.

Internal planning, continuation notes and private work logs are maintained outside the public repository.
