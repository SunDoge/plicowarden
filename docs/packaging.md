# Packaging

Install [mise](https://mise.jdx.dev/), Python 3.11 or later, Rust and the
native build dependencies for your platform. From the workspace root, run

```sh
mise trust
mise install
mise run package
```

The project pins Anvix 0.2.2 and records the tool checksums in `mise.lock`.
The task builds the release binary with Cargo and writes versioned packages
and SHA-256 files to `dist/`.

| Host | Output | Additional requirements |
| --- | --- | --- |
| Linux x86_64 | tar.gz, DEB, AppImage | glibc 2.38 or later for Anvix, dpkg-deb, curl and binutils |
| Linux arm64 | tar.gz, DEB | dpkg-deb |
| Windows x64 | ZIP, per-user or all-users EXE installer | NSIS 3 with makensis on PATH or in its default installation directory |
| macOS | ZIP containing Plicowarden.app, DMG | Xcode command line tools |

The Linux task downloads pinned linuxdeploy tools and an AppImage runtime on
first use. It verifies their SHA-256 hashes before use. To verify the Linux
packages, run `cd dist && sha256sum -c *.sha256`. To run a downloaded AppImage,
make it executable with `chmod +x plicowarden-*.AppImage`.

## Release workflow

CI compiles each target once. The packaging job installs Anvix through mise
and passes the extracted binaries to the packaging script. To repeat that
step with an existing Linux build, run

```sh
mise exec -- python3 scripts/package.py --compiled target/release
```

`scripts/package.py` stages the binary, resources and metadata from
`Cargo.toml` in a temporary Anvix project. `packaging/BUILD.ts` defines the
portable archives and Debian package. The AppImage reuses the Debian payload.
NSIS builds the Windows installer. Windows packages are unsigned.

On macOS, local builds target the host architecture. CI combines both
architectures with lipo before packaging. The script ad-hoc signs the bundle
before Anvix archives it and hdiutil creates the disk image. Extract the ZIP
to `dist/` to sign the app yourself.

### Windows installation

New installations default to the current user, normally under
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
Info.plist settings in `scripts/package.py` before building the `.app`. Use an Apple Development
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
