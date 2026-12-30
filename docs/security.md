# Security and privacy boundaries

Plicowarden is under active development. Its architecture limits where secrets
travel, but it is not an independently audited password manager. Consult
[client-parity.md](client-parity.md) for exact implemented and validated paths.

## Secret boundaries

- Credentials enter through native inputs, never preview JSON, command-line
  flags or environment variables.
- SDK sessions, requests and replies are not serialized UI state.
- Private SSH keys remain in the service worker; approval UI receives only
  public metadata.
- Hidden inputs use secret buffers. Locking drops editor buffers, pending
  approvals and active service state.
- Diagnostic logs expose fixed phases and transport categories rather than
  request bodies, tokens or passwords.
- The local application log records a fixed set of Plicowarden events. With
  opt-in, detailed diagnostics go to stderr or a bounded Flight Recorder file. See
  [log locations and retention](login-diagnostics.md).
- Synthetic recipes and screenshots must never contain real account data.

## Local data

The encrypted SQLite cache is account-isolated and authenticated. It supports
offline unlock and local search. It stores access and refresh tokens inside
the encrypted snapshot envelope and keeps decrypted vault contents out of the
database. See [accounts-and-cache.md](accounts-and-cache.md).

Device-local appearance, desktop and security preferences contain UI policy,
timeouts and server-selection metadata, not master passwords. SSH approval
history and generator history are memory-only.

Exports never overwrite an existing file. Unix export files are created with
mode 0600. Plaintext export requires an explicit user choice.

## Automatic locking

Choose **Settings → Security → Auto-lock**, then **Save changes**. Quitting
closes the session. Closing to an available tray keeps the same policy in
force. Existing saved policies are preserved.

- **On app restart** is the default for new installations and after Reset.
  After unlocking, the vault stays open across inactivity, screen lock and
  sleep until you lock it manually or quit. An unlocked SSH agent or browser
  bridge can remain active. Approval requirements and request expiry still
  apply. Choose a stricter policy on shared computers.
- **On screen lock or sleep** locks on either native notification.
- **System inactivity** also locks after the selected duration without system
  input. On Wayland the compositor determines what counts as idle. Version 1
  of the idle notification protocol respects idle inhibitors such as media
  playback.
- **App inactivity** locks on screen lock, sleep or a period without interaction
  with Plicowarden. Legacy settings with only a timeout retain this policy.

For policies that depend on system events, missing lock or sleep monitoring
or unavailable system idle readings trigger a fallback to the app inactivity
timer (five minutes by default). Desktop notifications are best effort.
The app never persists an unlocked session across restarts.

## Limits

- Clipboard compare-and-clear is best effort and not atomic across desktop
  environments.
- Temporary SDK strings, renderer caches and explicitly revealed text are not
  guaranteed to be fully erased from process memory.
- Locked buffers cover selected application allocations, not every allocation
  made by third-party SDKs, parsers or platform services.
- System notifications, native packaging and platform credential facilities
  remain subject to OS policy and require platform-specific validation.
- Wired server operations are not a claim of complete production parity or a
  security audit.

## Validation

Automated tests cover cache authentication and account isolation, locked-write
rejection, stale replies, timeout boundaries, transfer permissions, SSH signing
approval and deterministic UI behavior. Tests use synthetic fixtures and do not
connect to real accounts.

Run the full local checks with:

```sh
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

Security reports should avoid including real vault data, screenshots or logs.

## Authenticator images and email aliases

The login editor reads an image only when requested. It decodes TOTP QR
codes locally and never follows a decoded URL. Cancelling the draft or
locking the vault discards pending results. Source screenshots and clipboard
images may still contain the authenticator secret. Remove them after import.

Plus and catch-all generation work locally. Forwarded alias creation contacts
the selected provider through the Bitwarden SDK only on explicit submission.
The API key field is cleared on submission, changing providers or modes,
leaving the generator or locking. It is excluded from saved settings and
generator history. The provider can retain the created alias.
