# Platform integration

## Global shortcuts

Enable global shortcuts under Settings → Appearance. Plico registers them on
the desktop event loop and releases them on disable or quit. Ctrl+Shift+K
(Command+Shift+K on macOS) opens a separate Quick Access window for active
logins in the unlocked account. A locked vault or blocking dialog brings
the main window forward instead. Escape or loss of focus dismisses Quick Access.
Enter requests a password copy, Shift+Enter a username and Ctrl+Enter
(Command+Enter on macOS) a TOTP code. The main window handles any required
master password confirmation. The desktop controls where focus returns.

Ctrl+Shift+L (Command+Shift+L on macOS) runs the
same action as the tray menu. Registration failures disable both bindings
and appear under Appearance. Wayland may ask for permission and assign
different keys. Settings displays the registered triggers when available.

## Window and interface scale

Windows start at 1200×800 logical units and 100% interface scale on all platforms. Settings → Appearance changes
the whole interface, including pointer, accessibility and IME geometry. Use
Cmd +/−/0 on macOS and Ctrl +/−/0 elsewhere.

Linux normally requests native decorations, leaving the outer contour and
shadow to the desktop. macOS and Windows use Plicowarden's custom close,
minimize and maximize/restore controls. Synthetic previews enable custom
controls explicitly for deterministic captures.

```sh
cargo run --locked --example display_probe -- --output reports/display
```

The window, toolbar and sidebar use opaque surfaces. The sidebar gradient
is static and never samples the desktop or other panes.
Reduced-transparency and reduced-motion preferences are handled by Plico.

## Authentication UI

Login follows the official client's email → master-password flow. The server
selector supports US, EU and self-hosted services. Returning to email preserves
the address and clears secrets. The form supports keyboard submission, password
visibility, cancellation, focus recovery and the implemented two-factor
providers. Unsupported SSO/passkey login is not advertised.

```sh
python3 scripts/run-recipes.py --suite recipes/login-review.ts
```

Transport diagnostics intentionally expose phases and fixed endpoint categories,
not request bodies or credentials. See [login-diagnostics.md](login-diagnostics.md).

## Tray and notifications

Plico provides the native tray, menu, notification callback and window lifecycle.
Plicowarden supplies branding and business events. The tray can open the window,
lock the vault or quit; close-to-tray and approval notifications are device-local
preferences. If Linux loses its tray host while the window is hidden, the window
is shown again.

Approval notifications contain no item names, fingerprints, process names or
secrets. Activating one opens the application but never approves a request.
Packaged notification identity still requires validation on macOS and Windows.

The Linux smoke test uses isolated D-Bus/X11 services and synthetic data:

```sh
cargo build --locked --example desktop_probe
/usr/bin/python3 scripts/check-native-tray.py \
  --binary target/debug/examples/desktop_probe
```

It requires Xvfb, xdotool, dbus-run-session and system Python D-Bus/GLib
bindings. It does not substitute for native macOS or Windows testing.

### System idle, screen lock and suspend

Plicowarden reads session state through Plico's desktop handle on the account
worker, including when the window is hidden. On macOS the system idle counter
uses CoreGraphics combined session input. The observers listen for
`com.apple.screenIsLocked` and `NSWorkspaceWillSleepNotification`. Windows
uses `GetLastInputInfo` for the current session and receives `WTS_SESSION_LOCK`
and `PBT_APMSUSPEND` through a hidden window. No keystrokes are collected.
The [automatic lock policy](security.md#automatic-locking) falls back to app
inactivity until both observers are available.

On an interactive macOS or Windows desktop, check the native idle counter
from a worker thread without loading an account or locking the machine.

```sh
cargo test --locked -p plicowarden --lib native_system_idle_is_readable_from_a_worker -- --ignored
```

Plicowarden locks the vault when Plico reports that the screen is locked or
the system is about to suspend, including while the window is hidden to the
tray. An isolated Windows 11 build passed the `Win+L` check both with an
open window and while hidden to the tray.

In an isolated Linux X11/D-Bus session, both ScreenSaver `ActiveChanged(true)`
and logind `PrepareForSleep(true)` locked the vault while the window was
hidden. In each run, a synthetic key was loaded into Plicowarden's SSH agent
and a real OpenSSH signing request was waiting for approval. The agent socket
was removed, OpenSSH exited with failure and no signature was written. Opening
the window from the tray showed the locked vault. The test emitted the D-Bus
signals directly and used an opaque window for Xvfb.

## SSH agent

Unlock a connected account and open **Settings → SSH agent → Enable SSH agent**.
Plicowarden asks for explicit approval for every
signature. Dismissal, denial, timeout, locking, disconnecting or exiting rejects
pending requests; there is no standing application permission.

The in-memory history keeps at most 200 completed decisions and is cleared on
lock, sign-out, account switch, restart or explicit removal. It records public
metadata and outcomes, never key listings or signatures.

Eligible keys must be active vault SSH items without master-password reprompt
and with password-view permission. Ed25519, supported ECDSA and RSA SHA-2 are
accepted; RSA SHA-1 and RSA keys below 2048 bits are rejected. Imported keys,
FIDO operations and destination constraints are unsupported.

Private keys are decrypted only in the service worker for an approved request;
the UI receives public request metadata. A locked buffer protects OpenSSH input,
but the application does not claim that all SDK or parser allocations are
memory-locked.

### Windows OpenSSH

Plicowarden listens on `\\.\pipe\openssh-ssh-agent` while enabled. It accepts
local connections from the current Windows logon session and shows the client
PID when requesting approval. The PID identifies the direct pipe client, which
may be a forwarding tool. Approve only signing requests you initiated.

Only one agent can own the standard pipe. If the pipe is busy, close the other
agent or stop **OpenSSH Authentication Agent** in Windows Services if you
intend to switch agents. This can affect other applications. Plicowarden never
changes the service configuration. After enabling the agent, verify the public
keys in PowerShell with `& "$env:WINDIR\System32\OpenSSH\ssh-add.exe" -L`.

For Git for Windows, use the native OpenSSH tools. For example, to select them
for just the current repository, run these commands in PowerShell.

```powershell
git config --local core.sshCommand "C:/Windows/System32/OpenSSH/ssh.exe"
git config --local gpg.ssh.program "C:/Windows/System32/OpenSSH/ssh-keygen.exe"
```

Adjust the drive and directory for a nonstandard Windows installation.
This integration does not provide a WSL socket or a Pageant bridge.

### macOS and Linux

Export the path shown in Settings as `SSH_AUTH_SOCK`.
The socket directory must be owned by the current user without group/other
permissions; the socket uses mode 0600 and existing paths are never overwritten.
`PLICOWARDEN_SSH_AUTH_SOCK`, when set, must point inside such a private absolute
directory.
