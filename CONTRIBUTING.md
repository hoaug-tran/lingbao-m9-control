# Contributing

Bug reports, translations and pull requests are welcome. For a larger change, please open an issue first so we can agree on the approach.

## Set up

Install [Rust](https://rustup.rs) and the Visual Studio Build Tools with the C++ workload. `rust-toolchain.toml` selects the compiler version.

`cargo run -- --preview` starts the app with a made-up mouse. It keeps its data in `%TEMP%\LingBaoControl-demo` and never opens a real device, so it is the safest way to work on the interface.

## Before you open a pull request

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

CI runs the same commands on x64 and ARM64.

- Add a test for new logic and for every bug you fix.
- Start each new file with the two SPDX lines used by the others.
- Write commit subjects in the [Conventional Commits](https://www.conventionalcommits.org/) style, such as `fix: keep the tray icon after Explorer restarts`.
- Add user-visible changes to the Unreleased section of `CHANGELOG.md`.

## Writing to the mouse

A wrong command can leave a mouse unusable. Please keep to these rules:

- Send only the commands listed as used in [docs/protocol.md](docs/protocol.md).
- Never send firmware, bootloader or unknown commands, not even to see what they do.
- Keep the order in `crates/lingbao-device/src/writer.rs`: back up, write, read back, compare, restore on a mismatch.
- Try new writes against `FakeTransport` before a real mouse.

## Translations

The English text in the code is the key. Translations are in `crates/lingbao-i18n/src/vi.json` and `zh.json`. `{}` marks a value, and values are filled in from left to right. The tests fail if a translation is missing or no longer used.

## Releases

1. Set the version in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and move the Unreleased notes in `CHANGELOG.md` under the new version.
2. Merge to `main` and wait for CI.
3. Push a tag such as `v0.2.0`.

The release workflow runs the tests, builds both installers and both zips, and publishes them with checksums and build attestations. To build them yourself, install [Inno Setup 6](https://jrsoftware.org/isinfo.php) and run `./scripts/package.ps1 -Arch x64`.
