# Contributing

Thanks for helping make Android security learning easier.

## Set up
1. Install Rust: https://rustup.rs
2. Kali/Debian runtime tools: `sudo apt install qemu-system-x86 qemu-utils adb curl`
3. Open the folder in VS Code and accept the recommended extensions (rust-analyzer, CodeLLDB).
4. `cargo run --release` starts the GUI. `cargo run -- help` shows the CLI.

## Before you open a pull request
- `cargo fmt` and `cargo test` pass. CI also cross-builds the Windows exe.
- Explain what you tested and on which Android image.
- Keep it lightweight: no new heavy dependencies, and nothing that needs more RAM by default.

## Releasing (maintainers)
1. Bump `version` in `Cargo.toml` and add a `CHANGELOG.md` entry.
2. `git tag v<version> && git push --tags`
3. The **Release** workflow builds `africahackon_amd64.deb` and `AfricaHackOn-Setup.exe`
   and publishes them on the Releases page. The app's "Check for updates" finds them.

## Adding an Android image or device profile
Edit `src/catalog.rs`. Images must be public x86_64 builds from their official project.
Mark them `Experimental` until boot, ADB, APK install, root, proxy CA and (if any) ARM have been tested.
