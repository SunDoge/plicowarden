# Native first-frame benchmark

`examples/startup_probe.rs` opens the normal Plicowarden desktop source and
window with a fixed 108-item synthetic vault. The probe leaves account access,
saved preferences and website icon downloads disabled. It exits through the
native event loop so the tracing guard can finish writing the JSON trace.

Use a Plico revision with the `plico::perf::startup` spans. Build the probe with
`plico-desktop/profiling`, then run it from the desktop session under test.

```sh
cargo build --locked --release --example startup_probe --features plico-desktop/profiling
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET WGPU_BACKEND=vulkan \
  python3 scripts/bench-startup.py target/release/examples/startup_probe \
  reports/startup/intel-xwayland --repetitions 7
```

The runner needs a new output directory. Each pair launches two processes with
the same driver cache directory, which starts empty for each pair. Config,
data and application cache directories are isolated from the user's profile.
Process page cache and system font cache are left in their normal state.
`summary.json` contains every sample and per-phase medians. Each sample also
retains the Perfetto trace and the log identifying the selected adapter.

The headline starts before native event loop creation and ends at the first
`frame.complete` event that reports a successful presentation. It measures
presentation from the application's point of view. The monitor's scanout
timing is outside that interval. The GPU-device and pipeline times are included
in renderer initialization.

## Intel XWayland baseline

Plicowarden `a3c748b` with Plico `11e2782c` and startup instrumentation only.
Release build, Intel Arc integrated graphics (ARL), Mesa 25.0.7 Vulkan, FIFO.
Seven pairs had 468 declared nodes on the first presented frame. Medians are
in milliseconds.

| Phase | Fresh driver cache | Reused driver cache |
| --- | ---: | ---: |
| Event loop creation | 4.91 | 6.92 |
| Native window creation | 0.50 | 0.47 |
| Renderer initialization | 1027.88 | 200.35 |
| GPU adapter and device request | 20.75 | 12.34 |
| Startup pipeline creation | 819.09 | 6.02 |
| Font context initialization | 20.93 | 21.11 |
| Text backend setup | 0.18 | 0.15 |
| First frame presentation work | 57.42 | 48.84 |
| **Event loop start to first presentation** | **1199.92** | **362.80** |

First presentation ranged from 1193–1231 ms with a fresh driver cache and
353–379 ms with a reused cache. Mesa produced about 1.75 MiB of cache files.
These figures serve as a baseline for this host and fixture. The cache delta
measures the benefit already provided by the driver on this configuration.

Five more pairs isolated the work inside renderer initialization. Creating the
wgpu instance took 182.39 ms with a fresh driver cache and 180.38 ms with a
reused cache. Surface creation took 0.73 and 0.61 ms, and surface configuration
took 1.76 and 0.97 ms. On this host, those numbers point to Vulkan instance
initialization as the next place to measure on warm startup.

A separate warm-cache A/B alternated the default loader and an Intel-only
`VK_DRIVER_FILES` for five pairs. Both used the same Intel adapter and cloned
driver cache. The default loader's median instance creation time was 251.36 ms
and its first presentation was 434.15 ms. With the Intel manifest alone those
times were 3.49 ms and 194.21 ms. Treat this as a local diagnostic for driver
discovery. The application continues to use its usual adapter selection.

## Driver discovery matrix

Run the same probe with the manifest for the adapter selected by the default
loader. The runner primes a shared driver cache, tests that manifest alone,
adds each sibling manifest individually and excludes each sibling from the
default loader. It validates the adapter identity on every sample.

```sh
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET \
  python3 scripts/bench-startup.py target/release/examples/startup_probe \
  reports/startup/driver-discovery --repetitions 3 \
  --vulkan-discovery /usr/share/vulkan/icd.d/intel_icd.json
```

On the same Intel presenter with the driver cache warm, the 48-run matrix
isolated the expensive manifest to the proprietary NVIDIA ICD. The table
reports medians in milliseconds. Every condition presented on Intel ARL.

| Driver manifests | wgpu instance | First presentation |
| --- | ---: | ---: |
| Default loader | 176.44 | 355.99 |
| Default loader except `nvidia_icd.json` | 19.12 | 207.99 |
| Intel only | 3.48 | 191.94 |
| Intel and `nvidia_icd.json` | 158.98 | 337.90 |

For a local diagnostic on this host, set
`VK_LOADER_DRIVERS_DISABLE=nvidia_icd.json` for the individual probe process.
The filter applies before adapter enumeration, so this setting also removes
the proprietary NVIDIA driver as a candidate for that process.

A headless Vulkan C probe confirmed the cost independently of wgpu, with
nine launches per condition. The first `vkEnumerateInstanceExtensionProperties`
call had a median of 159.69 ms with the default loader, 11.29 ms when excluding
the NVIDIA manifest and 1.80 ms with Intel alone. The default loader exposed
three devices and excluding NVIDIA left two. `vkCreateInstance` itself took
11.82 ms with the default loader.
