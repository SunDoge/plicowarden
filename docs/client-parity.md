# Official desktop client parity

Reference checkout: local `bitwarden/clients`, read-only. This is a feature inventory,
not a claim that Plicowarden is already a complete replacement. “Implemented” means
there is a UI → host → SDK path; real-account/network/platform verification is
listed separately. Automated UI fixtures use synthetic data; a separate, explicitly
authorized live sandbox check is recorded in `experiments/live-vault-validation.md`.

## Implemented application paths

| Capability | Current behavior | Verification limit |
| --- | --- | --- |
| Vault navigation | Navigation, list and details default to three columns down to 900 logical px; below that the sidebar becomes a pane and below 640 px the list and detail switch one at a time | UI and viewport tests |
| Command palette | Commands button (command icon on narrow windows) opens global commands including Vault health and Send and up to eight matching vault items; choosing an item selects it and closes the palette | Recipe and focus tests |
| Search and filters | Active-account in-memory SQLite FTS5 for names/usernames/URIs/notes/text fields, plus type/favorites/folder/archive/trash/TOTP/passkey filters | Multi-term/CJK/literal matching and stale response tests; live cached-note search checked; advanced Lunr syntax pending |
| Login | Saved-account local master-password unlock, account switching/add/remove, Email → password, a persistent target-server identity through password/2FA/progress/error states, US/EU/self-hosted endpoints, supported 2FA, cancel, retry, animated busy indicator and worker-driven authentication/sync/unlock stages | Synthetic replies/configuration and desktop/compact login captures; authorized Edgewarden account login via SDK and UI host, authenticator challenge/invalid-code/valid-code paths checked |
| Device sign-in and approval | Starts a request from the password step, displays the fingerprint phrase and polls until approval, denial or expiry. The approving vault receives authenticated SignalR wakeups while unlocked, with reconnect/catch-up and 30-second polling fallback; shows account, server, device, IP/location/time and a selectable fingerprint phrase; approval wraps the user key through the official SDK and deny/close never releases it | Two SDK workers against a local protocol fixture matched fingerprints, approved and decrypted the vault after authenticator verification, and rejected a separate request. A compact UI test covers cancellation. Official desktop/mobile interoperability remains unverified. |
| Item operations | Personal login/card/identity/note/SSH create/edit, revision patches, favorites, clone, archive, trash, restore/purge | SDK guards/synthetic forms; authorized live personal login/card/identity/SSH CRUD checked; note delete required cleanup after transport failure (see live validation) |
| Shared items | Sidebar scopes for organizations and collections with visible items. Existing items support field edits with explicit edit and password access, preserving ownership and collection IDs. | Synthetic permission and patch tests |
| Quick Access | Separate global shortcut window for login, password and TOTP copy | Synthetic keyboard tests |
| Authenticator import | Local TOTP QR decoding from file or clipboard image | Synthetic PNG test |
| Bulk actions | Multi-select/select all, favorite/unfavorite, archive/unarchive, trash, restore/purge, move to/from personal folders; destructive confirmation; per-item failures | SDK locked/ownership guards and UI command tests; no real server mutation |
| Folders | Create/rename/delete, single/bulk move, folder/no-folder filtering | Authorized live create/rename/delete and single-item move in/out; bulk/filter tests remain synthetic |
| Secrets | Explicit reveal/copy, password history, TOTP generation/expiry, quick copy of username/password/TOTP from the selected login, and operation-specific master password confirmation for protected items | Synthetic SDK and UI tests |
| Vault passkeys | SDK `has_fido2` presence, sidebar filtering, list indicator and decrypted RP/account/creation metadata in item details; credential IDs and private key material stay behind the service boundary | Synthetic UI metadata test; prior live storage roundtrip; registration, assertion and autofill remain out of scope |
| Additional records | Filter and inspect existing bank accounts, passports and driver’s licenses. Copy masked numbers through the worker. | Synthetic record permission and copy tests |
| Breach lookup | Per-login confirmation before a Pwned Passwords range query | Local mock checks the prefix, absence of authorization and matching count |
| Vault health | Local SDK strength score below 3, exact password reuse, same username and website, HTTP URIs and expiring cards. Reports contain item IDs, categories and counts. Protected entries are skipped. | Encrypted synthetic vault, date boundaries, result navigation and desktop/compact render recipes |
| Vault notifications | Unlocked sessions coalesce SignalR vault changes and catch up on reconnect. Background snapshots wait for item editing to finish and invalidate old details. | Local WebSocket, MessagePack and model tests. Live cross-device delivery pending. |
| Site icons | Optional in Appearance. SDK icon URLs retained; host downloads images asynchronously from the configured icon service, with first-letter fallback | Public Edgewarden icon endpoint checked; bounded worker/cache and dimension guards; no vault tokens attached |
| Export | Personal non-trashed items/folders, official JSON or password-protected JSON; item count checked before writing; no overwrite; Unix file mode 0600 | Bitwarden CLI restored a Plicowarden encrypted export using a disposable local Edgewarden account |
| Import | KDBX with optional key file and Bitwarden password-protected JSON; restores to the personal vault and refreshes after upload | Synthetic cross-account encryption test and local restoration of Bitwarden CLI encrypted JSON |
| Attachments | Download; upload and delete on editable personal items; worker-side encryption and decryption, with a 64 MiB file limit | Local Edgewarden upload, byte-for-byte download and deletion; direct and Azure upload request tests; deployed server verification pending |
| Bitwarden Send | Text and file creation, list, editing, disable, delete, password, access count and limit, expiration, auto-deletion and link copying | Local Edgewarden verified password-protected recipient access, decryption, file round-trip and deletion. Cloud accounts and Azure uploads remain untested. |
| Generator | SDK password rules, character sets and minimums, passphrase options, word usernames, plus and catch-all addresses, forwarded aliases (live provider checks pending), copy and in-memory history | SDK and native-input tests |
| SSH agent | Windows OpenSSH named pipe and Unix socket with signing approval, per-signature timeout/lock revocation, and an in-memory access history (last 200 outcomes with key name, fingerprint and peer PID) under Settings › SSH agent › History | Local synthetic agent tests; no real vault integration |
| Tray / notifications | Native menu (open/lock/quit), close-to-tray with fallback, saved close/notification preferences, privacy-safe SSH and device sign-in approval notifications; authenticated SignalR wakeups with reconnect/catch-up and 30-second polling fallback | SignalR MessagePack framing, environment URL, isolated Linux X11/D-Bus smoke and host lock tests; live notification delivery, native macOS/Windows and packaged notification identity pending |
| Window chrome | App-drawn controls and OS drag/minimize/close/maximize commands; content zoom independent | Command/geometry tests; macOS runtime pending |
| Security settings | Device-local auto-lock (1–60 minutes), clipboard expiry (10–120 seconds), minimize after successful copy; meaningful input refreshes a live session | Synthetic expiry, persistence/error and copy command tests; no real clipboard expiry or macOS runtime test |
| App PIN unlock | Per-account PIN for cached vaults with optional persistence across restarts | Offline unlock, disable, restart and five-attempt cutoff covered by automated tests |
| Biometric unlock | Touch ID on macOS and Windows Hello on Windows; enrollment requires master password confirmation for the cached account | Windows 11 VM verified enrollment, cancellation, master-password fallback, offline PIN unlock and disable; fingerprint, face and signed macOS runtime checks pending |
| Appearance | Dark blue navigation with a pinned account switcher and collapsible sections, responsive list and detail panes, light and dark content themes, persistent interface zoom | Render recipes; native macOS appearance pending |

Bulk writes are not transactions: ownership/reprompt guards run before any write,
then independent server operations can succeed or fail. The result retains failed
IDs and reports partial failures. A failed final sync explicitly says to sync before
retrying. Import can likewise create duplicates when repeated; it does not merge.

Export excludes organization items, trash and attachment bytes. An unreadable,
reprompt-protected or omitted item prevents the export rather than silently producing
an incomplete backup. The pinned SDK controls format details and crypto buffering;
this app does not claim byte-for-byte parity or full transient-memory erasure.

## Remaining work toward the full official desktop client

| Area | Missing capability |
| --- | --- |
| Account/session | Simultaneously unlocked accounts, timeout action choice, richer session/logout semantics |
| Authentication | SSO, initiating passkey login on this device, WebAuthn/Duo native flows, recovery, registration and password hint/change |
| Vault types | Bank account, passport and driver's license creation, editing and export. Richer URI matching |
| Vault actions | Remaining official context actions; persistent sort/view preferences |
| Organizations | Shared item creation, deletion, bulk actions, attachments, membership and permissions, collection assignment, ownership transfer and org-specific policies |
| Attachments | Account storage/quota feedback, attachment backup and restoration |
| Import formats | Unencrypted and account-restricted Bitwarden JSON, CSV, browser/other manager parsers, destination/review/duplicate controls |
| Export formats | CSV, organization exports, authenticated export re-prompt and tested restoration compatibility |
| Send | Email OTP and item Send editing, password removal, in-app recipient view |
| Autofill | Browser/native messaging, system credential provider/passkeys and desktop autotype |
| OS integration | Launch-at-login, deep links and customizable global shortcuts |
| Settings | Remaining security/account/app preferences, localization of remaining diagnostics and additional privacy preferences |
| Packaging | Signed/notarized macOS bundle, Windows/Linux packaging, updater and application menus |
| Verification | Broader real-account sandbox coverage (imports/exports, attachments, organizations), native macOS visual/input/window tests, accessibility/platform review |

## Source entry points inspected

- `apps/desktop/src/vault/app/vault-v3/vault.component.html`
- `apps/desktop/src/vault/app/vault-v3/vault-list.component.html`
- `apps/desktop/src/vault/app/vault-v3/vault-filter/vault-filter.component.html`
- `apps/desktop/src/app/layout/desktop-layout.component.html`
- `libs/components/src/navigation/side-nav-width.service.ts`
- `libs/components/src/navigation/side-nav.component.html`
- `libs/vault/src/cipher-view/cipher-view.component.html`
- `libs/vault/src/cipher-view/login-credentials/login-credentials-view.component.html`
- `apps/desktop/src/app/accounts/settings-dialog.component.html`
- `apps/desktop/src/app/tools/import/import-desktop.component.html`
- `apps/desktop/src/app/tools/export/export-desktop.component.html`
- `apps/desktop/src/app/tools/send/send.component.html`
- `libs/auth/src/angular/login/login.component.html`
- `libs/auth/src/angular/two-factor-auth/two-factor-auth.component.html`

The application is GPL-3.0-only. Framework effects remain in Plico; no official
Angular application code was copied into the Apache-licensed framework.

Login progress events retain their request ticket and do not finish the in-flight
request. Late events from cancelled/older requests are ignored. The worker's
90-second timeout still closes the session; its following lock event preserves
the sign-in error rather than clearing it. Stage labels describe actual operation
boundaries; authentication includes prelogin, key derivation and token exchange,
with no fabricated percentage or per-request breakdown inside the pinned SDK.

Detail-only reads do not set the global busy state. Cached item details remain
visible while revalidating, and loading placeholders appear only when no cached
details exist. The detail toolbar reserves its space during the initial read.
Login submission retains the masked secret buffer for same-account retries; a
timeout cleanup preserves it as well. Successful login, explicit lock/cancel and
returning to the account step clear it. The buffer is not persisted.

Site icon downloads use a separate host-owned worker (four concurrent requests,
a bounded queue, up to 512 cached success/failure entries per session). Encoded
images are capped at 128 KiB and 256×256 pixels. Failures retain the initial
fallback and do not fail account operations; locking or disabling website icons drops the loader/cache.

Account caching, SQLite privacy boundaries, offline behavior and active-account search
are detailed in `accounts-and-cache.md`. Switching accounts locks the previous one.
