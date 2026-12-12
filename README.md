# Rust Notepad 0.2.0

Native Windows text editor with GitHub release updates. This source is configured for the proposed public repository `orbitzxofc123/rust-notepad`. That repository must be created before the update check works.

## First publication (one time)

Install Git and GitHub CLI from a PowerShell window:

```powershell
winget install --id Git.Git -e
winget install --id GitHub.cli -e
```

Close PowerShell, extract this archive to a fresh folder, and double-click `setup-github.bat`. Sign into GitHub in the browser if prompted. Review the public-source notice and type YES if you want to publish. The script creates a new public repo, pushes the listed source files, and pushes tag `v0.2.0`. No personal text documents are included. If a repository already exists the script stops rather than changing it. If a script execution policy blocks the script, open the script for review and run `powershell -NoProfile -ExecutionPolicy Bypass -File .\setup-github.ps1` from the extracted project folder; this applies to that process only.

GitHub Actions builds the Windows installer and attaches it to a release. Check the Actions tab for build errors. The installer will appear at `https://github.com/orbitzxofc123/rust-notepad/releases/latest` after a successful workflow. Run it once to install this update-enabled version over the existing installer-based version.

## Updating from Notepad

Notepad checks for a newer stable version when it opens. Help > Check for updates also checks manually. The update is downloaded only after consent, and its size and SHA-256 digest are checked using GitHub release metadata. Installation is a separate confirmation. Save any open work; the app exits and runs the normal Inno Setup installer. A cancelled installation leaves the previous version in place in ordinary circumstances. The downloaded installer is kept in a uniquely named temp folder. This project does not have Authenticode signing; Windows may warn, and SHA-256 verification is not independent publisher authentication. Protect the release account with MFA. Never run an installer if you do not trust its publisher.

## Publishing later versions

Edit the source, increment the package version in Cargo.toml, commit the changes to main, then push a matching version tag. For example `v0.2.1` for version `0.2.1`:

```powershell
git add Cargo.toml src installer.iss
git commit -m "Notepad 0.2.1"
git push origin main
git tag v0.2.1
git push origin v0.2.1
```

GitHub Actions builds and publishes the release automatically. A manual workflow dispatch also works on a selected branch, but it rejects an existing version. Do not reuse a release version. If using the ChatGPT GitHub connector for future edits, ask it to update this repo and publish a matching tag if supported, or push the tag locally.

## Local build

Run `cargo run` for development, or install Inno Setup and double-click `build-installer.bat` for a local installer. Release workflow determines version directly from Cargo.toml. The project was not compiled or tested in the preparation environment; the Windows Actions build is the first integration test.
