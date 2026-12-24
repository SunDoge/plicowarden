# Development and architecture

See [Composing Plico views](components.md) for state ownership, component interfaces and interaction tests.

## Repository boundary

Plicowarden is an independent GPL-3.0-only Cargo workspace. Plico stays
Apache-2.0 and does not depend on Plicowarden or the Bitwarden SDK. All Plico
dependencies are pinned to one Git revision in the root `Cargo.toml`; Cargo does
not require a sibling framework checkout.

The root package is the application and binary. Stable, heavy service code lives
in `crates/plicowarden-sdk/`, so ordinary UI edits do not rebuild its
implementation. Workspace package metadata owns the shared version, edition,
license and repository. Both packages are private Cargo packages; release-plz
creates one Git tag and GitHub Release without publishing to crates.io.

## Code layout

- `src/model.rs` contains ordinary Rust UI state and commands. UI declarations
  contain no IO or SDK session objects.
- `src/ui.rs`, `src/detail.rs` and `src/forms.rs` contain context-first Plico
  components.
- `src/host.rs` owns account and preference workers and forwards typed replies
  to the UI. Workers never retain UI-state references.
- `crates/plicowarden-sdk/` owns the copied GPL application service, encrypted
  cache, network operations, clipboard expiry and SSH agent for Unix and Windows.
- `src/appearance.rs` persists appearance-only settings independently of account
  data.
- `tests/` drives declarations, layout and native input through Plico's
  deterministic runtime.

Development profiles use optimized dependencies with reduced debug information;
the application package itself stays at opt-level 0 for quick UI iteration.
Release profiles use Cargo defaults.

## Release dependency cache

Release builds reuse Cargo's compiled dependency graph, including Plico,
wgpu, and the Bitwarden dependencies. Dependency changes on main, scheduled
runs, and manual `cache_only` runs populate the cache for each runner and
target. Cache warming removes the root Plicowarden package artifacts so a
release always builds and links the app from its selected commit.

The cache includes rlibs, metadata, fingerprints and build-script output.
Cargo validates each restored unit against the current lockfile, features and
compiler. Compatible units can be reused after a lockfile change. Cache misses
fall back to the same locked release build.

To warm the release dependency cache locally on Linux x86-64 and then build
the app:

```sh
rustup run 1.100.1 bash scripts/release-build.sh warm x86_64-unknown-linux-gnu
rustup run 1.100.1 bash scripts/release-build.sh build x86_64-unknown-linux-gnu
```

Both commands respect `CARGO_TARGET_DIR` and apply the same release features,
including bundled FreeType on Linux.

## Validation

```sh
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo fmt --all --check
bun install --frozen-lockfile
bun run check
bun run test
```

Tests use synthetic fixtures and never access a real vault. The application
tests cover layout, semantics, input, preferences, stale replies and UI state;
the service crate tests cache isolation, writes, transfers, authentication
timeouts and SSH-agent policy.

## Memory regression probe

The vault uses a variable-height virtual list, so retained UI nodes scale with
the viewport rather than the total account size. Run the offscreen probe without
opening an account or native window:

```sh
cargo run --locked --example memory_probe -- --frames 600 --scroll
cargo run --locked --example memory_probe -- --frames 60
```

The probe reports process RSS, render targets and CPU/GPU cache estimates. It
includes readback and driver overhead, so its RSS is not directly comparable to
platform activity monitors. In the 108-item, 1440×1000, 2× synthetic probe,
virtualization reduced the warm retained-node median from 1,036 to 372. Visible
GPU work remained nearly flat because the same pixels were rendered.

## Recipe runners

Rust tests own behavior assertions. TypeScript recipes organize deterministic
visual states and batch screenshots; see [recipes.md](recipes.md).

The older `recipe_probe` example remains only for the original shared-renderer
experiment:

```sh
cargo build --locked --example recipe_probe
target/debug/examples/recipe_probe --manifest scenarios/recipes.json \
  --mode shared --output reports/recipes
```

Its `semantic`, `fresh` and `shared` modes are experimental, not a public CLI
contract. Historical measurements are documented in
[experiments/recipe-batching.md](experiments/recipe-batching.md).

## Linux GUI development with Nix

Use `--opaque-window` with Xvfb, which can expose only an opaque Vulkan surface.
The locked development shell includes the Rust toolchain, native libraries, and
headless X11 tools. Both development shells provide Noto Sans, Noto Sans
CJK, and Noto Color Emoji through Fontconfig so the app and desktop can render
multilingual item names in minimal images. To open the demo vault on a private
virtual screen:

```sh
nix develop . --command scripts/with-virtual-desktop cargo run --locked -- --opaque-window
```

`with-virtual-desktop` also accepts an interactive shell or an agent as its
command. Programs launched by that command inherit the same `DISPLAY` and
private D-Bus session. Use `xdotool` to exercise the window and
`xwd -root -silent -out /tmp/plicowarden.xwd` to capture it. The launcher
selects Mesa's software Vulkan driver through the development shell and provides
a temporary Cargo target directory when `CARGO_TARGET_DIR` is unset. Use the
synthetic demo vault for interaction and screenshots.

For desktop integration tests, use the `xfce` development shell and pass
`--xfce` to the launcher. It starts the Xfce window manager, desktop, and
panel on the virtual screen, with a notification daemon, terminal, and Thunar
available. The Xfce session uses temporary settings.

```sh
nix develop .#xfce --command scripts/with-virtual-desktop --xfce \
  cargo run --locked -- --opaque-window
```

For a Shoneys Nix image that contains the prewarmed Xfce shell, start an
agent from the project directory:

```sh
shoneys run --desktop --cow-workspace --cow-result --agy-login -- \
  nix develop --offline --no-use-registries /nix/var/nix/gcroots/plicowarden-xfce --command \
  scripts/with-virtual-desktop --xfce --observe agy
```

During image preparation, run the following from a checkout with `flake.nix`
and `flake.lock` tracked. Include the resulting Nix store, database, and
profile in the image. The sandbox command uses the profile directly so it can
start offline and when the copied Git checkout has a different owner.

```sh
nix develop .#xfce --no-write-lock-file \
  --profile /nix/var/nix/gcroots/plicowarden-xfce --command true
```

The desktop option requires Selkies 2.2.1 in the sandbox image at
`/opt/selkies/AppRun`. Apply `scripts/selkies-2.2.1-pid-procfs.patch` from the
root of the extracted bundle with `git apply` before sealing the image.
Shoneys uses PID-only procfs, so the patch lets video streaming start without
host resource statistics. Open the host-loopback address printed by Shoneys and
log in as `viewer` using the per-session password printed by the launcher.
The browser observes the same X11 screen used by xdotool. Start Plicowarden
from inside that session with `cargo run --locked -- --opaque-window`.
