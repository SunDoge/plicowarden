# Packaging

Install [mise](https://mise.jdx.dev/), Rust and your platform's native build
dependencies. From the workspace root, run `mise trust` and `mise install`.
The repository pins Anvix 0.5.0 and the tool checksums in `mise.lock`.

Run `mise run build` for a debug binary. The release script and local packages use the same Cargo target in `BUILD.ts`.

To build just the Debian package on Linux, run

```sh
anvix package :deb
(cd dist && sha256sum -c *.deb.sha256)
```

Use `mise exec -- anvix package :deb` if mise shims are not on your PATH.
The root `BUILD.ts` builds the locked Cargo release binary with bundled
FreeType on Linux. The shared rules in `rules/packages.ts` read the version
and description from `Cargo.toml`. Anvix writes versioned packages and SHA-256
files to `dist/`. The Debian target does not download AppImage tools.

Run `anvix package :all` or `mise run package` for all native formats.
Use `anvix check :all` to check the root graph without building it.

| Host | Targets | Additional requirements |
| --- | --- | --- |
| Linux x86_64 | `:portable` (tar.gz), `:deb`, `:appimage` | GNU install, dpkg-deb, Bash, curl and binutils for AppImage |
| Linux arm64 | `:portable` (tar.gz), `:deb` | GNU install and dpkg-deb |
| Windows x64 | `:portable` (ZIP), `:nsis` (EXE) | NSIS 3 with makensis on PATH for the installer |
| macOS | `:portable` (ZIP with Plicowarden.app), `:dmg` | Xcode command line tools |

The AppImage target extracts the Debian payload, downloads pinned linuxdeploy
tools and an AppImage runtime on first use, and checks their SHA-256 hashes.
Make a downloaded AppImage executable with `chmod +x plicowarden-*.AppImage`.

## Release workflow

Merging a release PR creates the tag and public GitHub Release before
compilation. Downloads appear as each platform finishes. A failed platform
leaves the other downloads and their `SHA256SUMS-<platform>` files intact.
Use **Re-run failed jobs** to retry a failure while the artifacts are available.
To rebuild a single platform from an existing release, run

```sh
gh workflow run release-publish.yml --ref main -f tag=v0.1.6 -f platform=windows-x86_64
```

The platform choices are `all`, `linux-x86_64`, `windows-x86_64` and `macos`.
For a failed manual release from main without a tag input, use
`-f reuse_run=RUN_ID` instead of `-f tag=...` to reuse completed packages
or compiled binaries. Recovery verifies the original checkout in the job log
and allows only release workflow, installer and documentation changes.
Missing packages are rebuilt. Scheduled runs only warm dependency caches.

CI publishes Linux x86_64 and Windows x64 packages plus separate macOS ZIPs
for Apple Silicon and Intel. One Ubuntu 24.04 job builds both ZIPs on
release runs and manual rebuilds.
Scheduled cache warming skips it. DMG creation remains local to macOS.

CI builds each target once. The packaging job uses `packaging/prebuilt.ts`
as the entry point in an isolated directory containing the compiled binary.
It uses the same package rules without a Cargo build. To repeat that step
with an existing Linux binary, run

```sh
stage=$(mktemp -d)
cp target/release/plicowarden Cargo.toml README.md LICENSE "$stage/"
cp -R rules packaging "$stage/"
cp packaging/prebuilt.ts "$stage/BUILD.ts"
mise exec -- anvix package "$stage" :all --out-dir "$PWD/dist"
```

### Portable delta releases

Once the platform jobs finish, a separate Ubuntu job uses the pinned
`anvix-delta` Rust SDK to compare the previous stable release (v0.1.6 or
later) with the selected portable archives. It verifies GitHub attestations
before unpacking, then generates Zstd patches for Linux and Windows executables
and each macOS app bundle. Each patch must round-trip and be smaller than the
full download. Full packages stay available if patch generation fails.

For example, once v0.1.7 and its patch are published, an authenticated
GitHub CLI and this checkout can stage the Linux executable in a fresh
directory under the current working directory.

```sh
cargo run --locked -p plicowarden-update -- --from v0.1.6 --to v0.1.7 \
  --platform linux-x86_64 --base /path/to/portable/plicowarden
```

For `windows-x86_64`, supply the portable `plicowarden.exe`. On macOS pass
the original extracted `Plicowarden.app` directory and select `macos-arm64`
or `macos-x86_64`. Re-signing or modifying the bundle can change its
fingerprint. Run on the target OS to preserve file permissions.

This developer tool verifies the signed patch name and SHA-256 digest before
applying it. It leaves the installed app untouched. Check the staged copy
before switching manually and retain the old copy for rollback. Use the full
release for missing patches, verification errors, modified installations,
AppImage, DEB and NSIS. The desktop app does not check for updates or require
GitHub CLI.

### macOS ZIPs from Linux

To reproduce the release on Ubuntu 24.04 x86_64 with Rust and mise installed,
run the following from the checkout.

```sh
sudo apt-get install file zip unzip
rustup target add x86_64-apple-darwin aarch64-apple-darwin
tools=$(mktemp -d)
bash scripts/macos-cross-tools.sh "$tools"
mise exec -- bash scripts/macos-cross.sh "$tools"
```

The installer verifies SHA-256 pins for Zig, cargo-zigbuild, rcodesign and
the [macOS 15.4 SDK archive](https://github.com/joseluisq/macosx-sdks/releases/tag/15.4).
The SDK stays in the tool directory. The build targets macOS 13 or later.
Anvix packages each executable separately in an ad-hoc signed app bundle.

| Mac | Release asset |
| --- | --- |
| Apple Silicon | `plicowarden-v<version>-macos-arm64.zip` |
| Intel | `plicowarden-v<version>-macos-x86_64.zip` |

The Linux job extracts each ZIP and checks the executable, icon, architecture
and signature metadata before uploading either package. Neither build has
a Developer ID signature or notarization.

For native verification, extract the ZIP on a Mac and run
`codesign --verify --deep --strict --verbose=2 Plicowarden.app`.
Local Mac builds target the host architecture. The DMG target verifies the
bundle from the native ZIP before creating the disk image.

### Windows installation

Windows packages are unsigned. New installations default to the current user, normally under
`%LOCALAPPDATA%\Programs\Plicowarden`. An administrator can select an
all-users installation under `%ProgramFiles%\Plicowarden`. The installer
allows either location to be customized. Upgrades reuse the existing
installation scope and directory, including the legacy per-user directory.
If both scopes are installed, the current-user installation is preferred
unless the scope is explicitly selected.

For unattended installations, run the versioned setup executable with
`/S /CurrentUser` or `/S /AllUsers`. Append `/D=C:\path\to\directory` as
the final argument to override the installation directory. Run all-users
installations and upgrades from an elevated session. Windows may request
elevation when an administrator launches the mixed-mode installer.

The Start menu shortcut and uninstall registration use the selected scope.
Uninstallation removes installed program files and leaves each user's
vault data and settings in place. The installer does not start the desktop
executable or register a machine-wide SSH agent service. Applications
launched from the Start menu run in the respective user's session.

On Windows, launching the desktop executable opens the app directly. Commands
with arguments can write to the console that launched them. Use
`start /wait "" plicowarden.exe --help` from an interactive Command Prompt
when the prompt should wait for the command to finish.

### Signing your macOS build for Touch ID

Choose a bundle identifier registered to your Apple team and set it in the
Info.plist settings in `packaging/macos.sh` before building the `.app`. Use an Apple Development
signing identity for a local development build and a macOS provisioning profile
that authorizes the app identifier and its data protection Keychain access.
Embed that profile as `Contents/embedded.provisionprofile`. Sign the bundle
with the matching entitlements, including `com.apple.application-identifier`
and the authorized Keychain access group.

```sh
codesign --force --sign "Apple Development: YOUR SIGNING IDENTITY" \
  --entitlements TouchID.entitlements dist/Plicowarden.app
codesign --verify --strict --verbose=2 dist/Plicowarden.app
```

Use the signed copy to enable Touch ID in **Settings → Security**. The
signature verification command checks the bundle signature. Enabling and
unlocking on a Mac with Touch ID verifies Keychain access.
[Apple's Keychain access guide](https://developer.apple.com/documentation/security/sharing-access-to-keychain-items-among-a-collection-of-apps)
