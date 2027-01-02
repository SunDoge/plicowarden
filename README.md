# Plicowarden

[![CI](https://github.com/SunDoge/plicowarden/actions/workflows/ci.yml/badge.svg)](https://github.com/SunDoge/plicowarden/actions/workflows/ci.yml)
[![Release build](https://github.com/SunDoge/plicowarden/actions/workflows/release-publish.yml/badge.svg)](https://github.com/SunDoge/plicowarden/actions/workflows/release-publish.yml)
[![Latest release](https://img.shields.io/github/v/release/SunDoge/plicowarden?display_name=tag&sort=semver)](https://github.com/SunDoge/plicowarden/releases/latest)
[![License: GPL-3.0-only](https://img.shields.io/badge/license-GPL--3.0--only-blue.svg)](LICENSE)


<img width="3200" height="2250" alt="vault-1280x900-retina" src="https://github.com/user-attachments/assets/6544b35e-ed2b-4976-85da-9405811ec7ee" />


Plicowarden is a native Rust password-manager client built with
[Plico](https://github.com/SunDoge/plico) and wgpu. It provides a three-column
vault, local encrypted cache and search, account switching, item editing,
password generation, Bitwarden Send, import/export, device-login approval and an opt-in
[SSH agent for Windows, macOS and Linux](docs/platform-integration.md#ssh-agent).

> Plicowarden is under active development. Review the
> [capability inventory](docs/client-parity.md) and
> [security boundaries](docs/security.md) before using it with important data.

## Run

The repository is a Cargo workspace. The application remains at the root while
the Bitwarden service boundary lives in `crates/plicowarden-sdk/`.

```sh
cargo run --locked
```

Normal launch opens a clearly labelled synthetic demo vault. Account
credentials are accepted only through native inputs, never command-line flags,
environment variables or preview fixtures.

For development, `mise run dev` builds and starts the Rust app through Anvix.

Generate an offscreen preview without starting account workers or reading saved
preferences:

```sh
cargo run --locked -- --scenario scenarios/vault.json \
  --capture reports/warden/vault.png
```

To build [native packages](docs/packaging.md), run `mise trust`, `mise install`
and `anvix package :all`. On Linux, `anvix package :deb` builds only the Debian
package. Anvix writes packages and SHA-256 files to `dist/`.

## macOS keyboard shortcuts

In the main window, press ⌘K to open the command palette or ⌘F to search.
Use ⌘N for a new item, ⌘G for the generator, ⌘, for settings and ⌘L to lock.
Press ⌘R to sync the unlocked vault and show progress. Finish editing the
current item before starting a sync or creating another item.

## Find and copy a login

Enable **Global shortcuts** in Settings → Appearance. Press Ctrl+Shift+K
(Command+Shift+K on macOS) to open Quick Access for the unlocked account.
Use the arrow keys to select a login. Enter copies its password, Shift+Enter
copies its username and Ctrl+Enter (Command+Enter on macOS) copies its current
TOTP code. Protected items still require confirmation in the main window.

Combine search terms and filters, for example `github has:totp is:favorite`,
`type:login folder:work`, `is:personal has:passkey` or
`is:shared org:studio collection:engineering`. The sidebar lists organizations
and collections represented in your vault. You can edit existing shared items
when both editing and password access are granted.

## Set up a login

- Under **Generator → Username**, choose Words, Plus address or Catch-all
  for local generation. Forwarded supports SimpleLogin, Firefox Relay and
  DuckDuckGo. **Create online alias** sends your API key to the selected
  provider. Plicowarden does not save the key.
- In the login editor, clear any existing authenticator key before choosing
  **Scan QR image** (PNG or JPEG) or **Paste QR image** (clipboard image).
  Plicowarden reads a single TOTP QR code locally. Save the login to keep it.

## Review your vault

Open **Vault health** from the sidebar or command palette. The SDK worker checks
active logins and cards locally for weak or reused passwords, possible duplicate
logins, HTTP websites and cards expiring by the end of next month. Select a
result to review the original item. Protected or unreadable entries are skipped.
The report is cleared on sync or lock. It does not query a breach database.

To check one login against Pwned Passwords, select **Check for breaches**
and confirm with **Check online**. The Bitwarden SDK sends the first five
hexadecimal characters of the password’s SHA-1 hash to Have I Been Pwned.
The service also sees your IP address. The SDK compares the returned hash
suffixes locally using an anonymous client with no vault credentials.

The sidebar includes bank accounts, passports and driver’s licenses when
present. Account numbers, PINs and document numbers stay masked. Use the
copy action to send a protected field directly from the worker to the clipboard.

Open **Generator** for local Bitwarden SDK password, passphrase and username
generation. Choose character sets and minimum counts, paste a website’s HTML
`passwordrules`, or customize a passphrase of 3–20 EFF words. Locking clears
the in-memory history.

While unlocked, Plicowarden listens for Bitwarden SignalR vault changes.
A notification triggers a background sync. The app waits for the item editor
to close before replacing the visible vault. Use **Sync now** if your server
does not provide notifications.

In **Settings → Appearance**, choose System, Light or Dark. Website icons are
enabled by default. Fetching them sends site hostnames to the configured icon
service. Turn off **Show website icons** to stop those requests and clear the
in-memory icon cache. Save the preference to keep it after restarting.

The same panel lets you follow the system language or choose English or
Simplified Chinese. Some diagnostics still appear in English. Native tray
labels use the language saved at startup. Enable **Global shortcuts** to
open Quick Access with Ctrl+Shift+K or lock with Ctrl+Shift+L from another app.
Use Command in place of Ctrl on macOS. Save your settings to keep them.

## Unlock the official Bitwarden extension (experimental)

1. Sign in to the same account and server in both clients. Unlock Plicowarden.
2. Open **Settings → Security → Bitwarden extension** and select Chrome,
   Chromium, Brave or Edge. Choose one browser per unlocked session.
3. In the [official extension](https://bitwarden.com/help/biometrics/), enable
   **Settings → Account security → Unlock with biometrics** and grant native
   messaging permission. Reopen the extension if it was already disconnected.
4. Check the browser, desktop account and server in Plicowarden. Approve only
   a request you just started. Verify with the desktop master password or, on
   macOS, previously configured Touch ID. A request expires after 45 seconds.

The extension calls this feature biometrics even when Plicowarden asks for
your master password. Identity checks return only a decision. An approved
unlock sends the **account vault key** over the encrypted channel to the
extension, which can then decrypt the vault independently. The master password
stays in Plicowarden. Locking the vault in Plicowarden or choosing **Disconnect browser**
ends the bridge. Lock the extension separately to lock an already unlocked vault.

This implements the [legacy native messaging protocol](https://github.com/bitwarden/clients/blob/abccf1e342/apps/browser/src/background/nativeMessaging.background.ts)
on Linux and macOS for standard browser installation paths. It checks the
browser parent executable path, extension origin, local peer UID and executable,
and account UUID. The protocol does not independently verify the extension’s
server URL or protect against a compromised browser or local user session.
Use a stable installed executable. AppImage, sandboxed browser packages,
Windows, Firefox, Safari, SDK IPC and synchronized lock/unlock are unsupported.

The per-user manifest is `NativeMessagingHosts/com.8bit.bitwarden.json` in the
browser configuration directory. Plicowarden refuses to overwrite another host.
After a crash a stale registration may remain. Reconnect from the same binary
and disconnect to clean it up. Avoid running both desktop integrations together.

## Share with Bitwarden Send

Sign in and open **Utilities → Send**. Choose **New text** or **New file**,
set a deletion date and optionally add a password, expiration or view limit.
After saving, choose **Copy link**. The link contains the decryption key.
Share a password separately if you set one. Editing the Send with a blank
password field keeps its current access settings.

Send requires a network connection. Files are limited to 64 MiB in this
client and may require a paid plan on your server. For self-hosted accounts,
set the server URL to the web vault base so recipients can open the link.

## Develop

```sh
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all --check
bun install --frozen-lockfile
bun run check
bun run test
```

Visual recipes compile the Rust runner once and capture several deterministic UI
states:

```sh
python3 scripts/run-recipes.py
python3 scripts/run-recipes.py --no-build --semantic
```

## Security Model

**Memory.** The master-password input uses a Plico secret buffer. Its value and
composition buffers use `Zeroizing<String>` and are wiped when the last buffer
owner drops them. Clearing the field also wipes its value. Plicowarden wraps
the submitted password and values returned by the dedicated password reveal,
card number reveal, and password history requests in zeroizing storage.
Showing the master password makes a plaintext copy for rendering. Decrypted
item details and edit data can include ordinary strings holding notes,
identity fields, or credentials. These strings, the in-memory search index,
and temporary copies in the UI, renderer, platform or SDK lack a complete
zeroization guarantee. Locking drops the active vault state, but cannot
guarantee that every plaintext copy in process memory has been erased.

**Transport.** Self-hosted servers and their individual service URLs must use
HTTPS. Debug builds allow HTTP only for configured URLs on `localhost` or
loopback IP addresses. Private LAN addresses also require HTTPS. The desktop
network stack verifies server certificates using platform trust. A self-signed
server or private CA needs a trusted certificate on the device and a certificate
valid for the server hostname. Plicowarden has no app-level certificate import,
TLS verification bypass, or mTLS client certificate configuration.

**Storage.** The account database is `accounts-v1/accounts.sqlite3` relative to
the application data directory. SQLite WAL and shared-memory files can appear
alongside it.

| Platform | Application data directory |
| --- | --- |
| Linux | `$XDG_DATA_HOME/plicowarden` or `~/.local/share/plicowarden` |
| macOS | `~/Library/Application Support/Plicowarden` |
| Windows | `%LOCALAPPDATA%\Plicowarden\data` |

The cache stores account metadata such as email and server URLs in plaintext.
Each installation also stores a random device identifier in that database.
After upgrading from a version with a shared identifier, the next online
sign-in may require new-device verification.
The vault snapshot and SDK access/refresh tokens are stored in an authenticated
envelope encrypted with the vault user key. The database stores the user key
wrapped for master-password unlock. The master password and decrypted vault
fields are kept out of the database. If enabled, Touch ID stores an unlock
credential in macOS Keychain. Windows Hello protects an unlock key stored as
`accounts-v1/windows-hello-<credential-id>.sealed` using an OS-managed credential.
See [accounts, encrypted cache and local search](docs/accounts-and-cache.md).

**Automatic locking.** The default **On app restart** keeps the vault unlocked
through inactivity, screen lock, sleep and closing to the tray. Lock it manually
or quit to end the session. Choose **Settings → Security → Auto-lock** to
[lock on screen lock, sleep or inactivity](docs/security.md#automatic-locking).

**PIN unlock.** Open **Settings → Security → Set PIN** for a cached account.
Confirm your master password and enter the same 6–32 digits twice. By default,
**Require master password on restart** is checked. The PIN expires when you quit
the app and must be set up again. Closing to the tray keeps the session alive.

Uncheck this option to allow PIN unlock after a restart. The Bitwarden SDK
uses Argon2id with a random salt to encrypt the account key. Persistent mode
stores the salt, encrypted key and remaining attempts in the local SQLite
database. Plicowarden does not store the PIN itself. **Anyone with a copy of
the database can guess a short PIN offline without the app’s attempt limit.**
Use a long random PIN or leave the default enabled.

Five consecutive wrong attempts disable the PIN, even across restarts in
persistent mode. A successful PIN unlock resets the counter. Disabling the PIN,
switching to session-only mode or forgetting the account removes the stored
record. This does not erase existing backups or guarantee secure deletion from
SQLite files. PINs cannot authorize plaintext exports or master password prompts.

**Clipboard and exports.** On Windows, vault clipboard writes request exclusion
from clipboard history and cloud synchronization. Plaintext vault export requires
the master password and a successful online sync.

**Release provenance.** The release workflow attests the published packages and
per-platform `SHA256SUMS-<platform>` files through GitHub Actions. Verify a downloaded asset with
`gh attestation verify PATH_TO_ASSET --repo SunDoge/plicowarden`.
[GitHub artifact attestation documentation](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations)

## Limitations

Plicowarden has **not undergone a third-party security audit**.

Currently unsupported:

- Creating, editing and exporting bank accounts, passports and driver’s
  licenses. The pinned SDK exporter cannot preserve their fields.

- WebAuthn/FIDO2 security-key sign-in and passkey creation or use. The vault
  can display metadata for existing passkeys.
- Built-in browser and system autofill, system credential-provider integration,
  and desktop autotype. The official extension handles its own autofill.
- Biometric unlock on Linux. macOS Touch ID requires signing the app with
  compatible Keychain entitlements. Windows Hello PIN unlock has been verified
  on Windows 11, with fingerprint and face recognition still unverified.
  [Touch ID signing instructions](docs/packaging.md#signing-your-macos-build-for-touch-id)

## Documentation

- [Capability inventory and remaining parity work](docs/client-parity.md)
- [Accounts, encrypted cache and local search](docs/accounts-and-cache.md)
- [Platform integration, windows, tray and SSH agent](docs/platform-integration.md)
- [Native desktop packaging](docs/packaging.md)
- [Security and privacy boundaries](docs/security.md)
- [Architecture, workspace and validation](docs/development.md)
- [Visual recipe workflow](docs/recipes.md)
- [Interface layout](docs/triwarden-layout.md)
- [Login diagnostics](docs/login-diagnostics.md)
- [Source and license provenance](SOURCES.md)

## License

Plicowarden and its application service are licensed under
[GPL-3.0-only](LICENSE). Plico remains independently licensed under Apache-2.0.
