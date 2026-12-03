# Packaging

Plicowarden uses `cargo-packager` 0.11.8 for native desktop packages. The
package metadata lives in `Cargo.toml`, so release-plz remains the single source
of truth for the application version.

Install the pinned packager once:

```sh
cargo install cargo-packager --locked --version 0.11.8
```

Build and package on the target operating system:

```sh
# Debian, Ubuntu and portable Linux
cargo build --locked --release --package plicowarden \
  --features linux-bundled-freetype
cargo packager --release --formats deb,appimage --out-dir dist

# Windows, from PowerShell
cargo build --locked --release --package plicowarden
cargo packager --release --formats nsis,wix --out-dir dist

# macOS
cargo build --locked --release --package plicowarden
cargo packager --release --formats app,dmg --out-dir dist
```

Packages are native artifacts: build Windows installers on Windows and macOS
bundles on macOS. The checked-in macOS configuration uses ad-hoc signing for
development releases. Public downloads still need a Developer ID certificate
and Apple notarization. Windows packages are currently unsigned and can trigger
SmartScreen until a signing certificate is configured.

On Windows, launching the desktop executable opens the app directly. Commands
with arguments can write to the console that launched them. Use
`start /wait "" plicowarden.exe --help` from an interactive Command Prompt
when the prompt should wait for the command to finish.

The release workflow keeps the portable archives alongside the `.deb`,
AppImage and native platform installers. Run an AppImage after making it
executable with `chmod +x Plicowarden*.AppImage`. RPM is intentionally outside
the first integration.

### Signing your macOS build for Touch ID

Choose a bundle identifier registered to your Apple team and set it in the
packager configuration before building the `.app`. Use an Apple Development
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
