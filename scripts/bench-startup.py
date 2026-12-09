#!/usr/bin/env python3
"""Measure native startup across driver caches or Vulkan driver manifests."""
import argparse
import json
import os
from pathlib import Path
import random
import re
import statistics
import subprocess


PHASES = (
    "startup.event_loop",
    "startup.window",
    "startup.renderer",
    "startup.wgpu_instance",
    "startup.wgpu_surface",
    "startup.gpu_device",
    "startup.pipelines",
    "startup.wgpu_surface_configure",
    "startup.font_context",
    "startup.text_backend",
)


def read_startup(trace):
    events = json.loads(trace.read_text())
    first_frame = next(
        (event for event in events
         if event.get("args", {}).get("message") == "frame.complete"
         and event["args"].get("presented") == "true"), None
    )
    if first_frame is None:
        raise ValueError(f"no successfully presented frame in {trace}")

    timeline = {}
    result = {}
    for phase in PHASES:
        starts = [event["ts"] for event in events
                  if event.get("name") == phase and event["ph"] == "B"]
        ends = [event["ts"] for event in events
                if event.get("name") == phase and event["ph"] == "E"]
        if len(starts) != 1 or len(ends) != 1 or not starts[0] <= ends[0] <= first_frame["ts"]:
            raise ValueError(f"expected one completed {phase} span before presentation in {trace}")
        timeline[phase] = starts[0]
        result[phase.removeprefix("startup.") + "_ms"] = (ends[0] - starts[0]) / 1_000

    frame = first_frame["args"]
    result["first_present_ms"] = (first_frame["ts"] - timeline["startup.event_loop"]) / 1_000
    for key in ("build_ms", "scene_ms", "present_ms", "prepare_ms", "encode_ms", "submit_ms"):
        if key in frame:
            result[f"frame_{key}"] = float(frame[key])
    result["nodes"] = int(frame["node_count"])
    return result


def probe_environment(directory):
    directory.mkdir(parents=True, exist_ok=False)
    profile = directory / "profile"
    profile.mkdir()
    env = os.environ.copy()
    for variable in ("PLICO_GPU_TIMER", "PLICO_PERFORMANCE_HUD", "PLICO_TRACE_FILE",
                     "MESA_SHADER_CACHE_DISABLE"):
        env.pop(variable, None)
    env.update(
        XDG_CONFIG_HOME=str(profile / "config"),
        XDG_DATA_HOME=str(profile / "data"),
        XDG_CACHE_HOME=str(profile / "cache"),
        PLICO_TRACE_FILTER="plico::perf::startup=trace,plico::perf::frame=trace,plico::perf::surface=trace",
        RUST_LOG="info",
    )
    return env


def measure(binary, directory, name, env, cache):
    trace = directory / f"{name}.trace.json"
    log_path = directory / f"{name}.log"
    settings = dict(env, PLICO_TRACE_FILE=str(trace), MESA_SHADER_CACHE_DIR=str(cache),
                    __GL_SHADER_DISK_CACHE_PATH=str(cache))
    with log_path.open("w") as log:
        subprocess.run([binary], env=settings, stdout=log, stderr=subprocess.STDOUT,
                       check=True, timeout=20)
    adapter = re.search(r"adapter=(AdapterInfo \{.*?\}) format=", log_path.read_text())
    if adapter is None:
        raise ValueError(f"no renderer adapter in {log_path}")
    sample = read_startup(trace)
    sample["driver_cache_bytes"] = sum(path.stat().st_size for path in cache.rglob("*")
                                       if path.is_file())
    print(f"{name}: instance {sample['wgpu_instance_ms']:.2f} ms, "
          f"first present {sample['first_present_ms']:.2f} ms", flush=True)
    return adapter.group(1), sample


def write_summary(binary, directory, adapter, records, **metadata):
    summary = {
        mode: {key: round(statistics.median(sample[key] for sample in samples), 3)
               for key in samples[0]}
        for mode, samples in records.items()
    }
    output = {"binary": str(binary), "adapter": adapter, **metadata,
              "runs": records, "median": summary}
    (directory / "summary.json").write_text(json.dumps(output, indent=2) + "\n")


def run(binary, directory, repetitions):
    env = probe_environment(directory)
    records = {"fresh": [], "reused": []}
    adapters = set()
    for attempt in range(1, repetitions + 1):
        cache = directory / f"driver-cache-{attempt}"
        cache.mkdir()
        for mode in records:
            adapter, sample = measure(binary, directory, f"{mode}-{attempt}", env, cache)
            adapters.add(adapter)
            records[mode].append(sample)
    if len(adapters) != 1:
        raise ValueError("startup samples used different adapters")
    write_summary(binary, directory, adapters.pop(), records)


def run_discovery_matrix(binary, directory, repetitions, baseline):
    env = probe_environment(directory)
    for variable in ("VK_DRIVER_FILES", "VK_ICD_FILENAMES", "VK_ADD_DRIVER_FILES",
                     "VK_LOADER_DRIVERS_SELECT", "VK_LOADER_DRIVERS_DISABLE"):
        env.pop(variable, None)
    env["WGPU_BACKEND"] = "vulkan"
    conditions = {"default": {}, "baseline-only": {"VK_DRIVER_FILES": str(baseline)}}
    for manifest in sorted(baseline.parent.glob("*.json")):
        if manifest == baseline:
            continue
        conditions[f"plus-{manifest.stem}"] = {
            "VK_DRIVER_FILES": os.pathsep.join(map(str, (baseline, manifest))),
        }
        conditions[f"without-{manifest.stem}"] = {"VK_LOADER_DRIVERS_DISABLE": manifest.name}

    cache = directory / "driver-cache"
    cache.mkdir()
    expected, _ = measure(binary, directory, "prime", env, cache)
    records = {mode: [] for mode in conditions}
    order = list(conditions)
    rng = random.Random(121)
    for attempt in range(1, repetitions + 1):
        rng.shuffle(order)
        for mode in order:
            adapter, sample = measure(binary, directory, f"{mode}-{attempt}",
                                      dict(env, **conditions[mode]), cache)
            if adapter != expected:
                raise ValueError(f"{mode} selected {adapter}; expected {expected}")
            records[mode].append(sample)
    write_summary(binary, directory, expected, records, conditions=conditions)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="release startup_probe built with plico-desktop/profiling")
    parser.add_argument("output", type=Path, help="new directory for traces, logs and summary")
    parser.add_argument("--repetitions", type=int, default=5)
    parser.add_argument("--vulkan-discovery", type=Path, metavar="BASELINE_ICD",
                        help="warm-cache matrix using one driver manifest and its siblings")
    args = parser.parse_args()
    if args.repetitions < 1:
        parser.error("--repetitions must be positive")
    if args.vulkan_discovery:
        baseline = args.vulkan_discovery.absolute()
        if not baseline.is_file() or baseline.suffix != ".json":
            parser.error("--vulkan-discovery requires a driver manifest JSON file")
        run_discovery_matrix(args.binary.resolve(), args.output.resolve(), args.repetitions, baseline)
    else:
        run(args.binary.resolve(), args.output.resolve(), args.repetitions)
