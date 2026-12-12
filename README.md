# Rusty Notepad

<img src="assets/rusty-notepad.png" alt="Rusty Notepad logo" width="96">

A lightweight native Windows text editor built in Rust.

**Source version: 0.2.5**

## Security advisory

> [!IMPORTANT]
> Microsoft Defender reportedly flagged the v0.2.0 installer. SmartScreen may also warn about unsigned releases. We are actively investigating the issue and exploring code signing and Microsoft's file review process. Microsoft has not confirmed a false positive. Do not run flagged files or disable your security protections. Check this page for updates.

[Microsoft file submission portal](https://www.microsoft.com/en-us/wdsi/filesubmission) · [GitHub Releases](https://github.com/orbitzxofc123/rust-notepad/releases)

## What's new in v0.2.5

- View > Font Lab: download Inter, Roboto, Open Sans, Lato or Fira Code; import compatible TTF/OTF fonts; switch between cached fonts offline. Selected editor font is remembered. Browse the full Google Fonts site to download additional font files for import. Fonts affect display only, not plain-text file contents.

## What's new in v0.2.1

- New Rusty Notepad name and logo, including Windows executable and setup icons.
- Three-second branded startup screen and security advisory on each launch while the issue remains unresolved.
- Multiple tabs, new-tab and close-tab shortcuts (Ctrl+T and Ctrl+W), multi-file opening, and per-document unsaved-change prompts.
- In-app updates with verification and confirmation.

## Updating

Open Help > Check for updates, or use the automatic startup check. If a stable release is available, approve the download and choose Apply update to existing app. The installer is verified against the GitHub release size and SHA-256 digest, which is not independent publisher authentication. The app checks for unsaved changes across all tabs, closes, and opens the installer. The original installer ID and installation directory are retained so the existing installation is updated in place, not replaced with a separate copy. Do not proceed if security software flags the file.

## Build and publish

Run `cargo run` for development. Use `cargo test --release` to test. Install Inno Setup and run `build-installer.bat` for a local installer. To publish a release, increment Cargo.toml, commit, and push a matching tag, or run the existing Build Windows installer and publish release workflow manually from the Actions tab. Keep the release asset named Notepad-Setup.exe for compatibility with installed versions. Review security findings before publishing or installing.
