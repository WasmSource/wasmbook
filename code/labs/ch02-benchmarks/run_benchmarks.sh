#!/usr/bin/env bash
# 第 2 章 2.3.4 节：多架构（Intel x86_64 / RK3588 aarch64）全自动实测采集脚本
# 自动记录：CPU 型号、大小核绑核（RK3588 自动绑定 Cortex-A76 大核）、OS 页大小（PAGESIZE）、
#           文件系统类型、Docker 热镜像冷启动、Wasmtime JIT/AOT 冷启动、进程内实例化耗时、
#           1 vs 100 实例边际 RSS 内存、2 亿轮整数哈希稳态吞吐。
set -euo pipefail

cd "$(dirname "$0")"
ROUNDS="${ROUNDS:-25}"
ARCH="$(uname -m)"

# 保护小内存边缘板编译不触发 OOM
MEM_KIB="$(awk '/MemTotal/ {print $2}' /proc/meminfo 2>/dev/null || echo 16000000)"
if [ "$MEM_KIB" -lt 7800000 ]; then
    export CARGO_BUILD_JOBS=2
fi

# 自动检测异构大小核（如 RK3588: cpu0-3 A55 @ 1.8GHz, cpu4-7 A76 @ 2.4GHz），自动绑定高频大核消除调度抖动
PIN_CPUS=""
if [ -d /sys/devices/system/cpu/cpu0/cpufreq ]; then
    PIN_CPUS="$(python3 - <<'PY'
import glob, os
freqs = {}
for p in glob.glob("/sys/devices/system/cpu/cpu[0-9]*/cpufreq/cpuinfo_max_freq"):
    cpu_id = int(p.split("/cpu")[2].split("/")[0])
    try:
        freqs[cpu_id] = int(open(p).read().strip())
    except Exception:
        pass
if freqs and len(set(freqs.values())) > 1:
    max_f = max(freqs.values())
    big = sorted(c for c, f in freqs.items() if f == max_f)
    print(",".join(str(c) for c in big))
PY
)"
fi

TASKSET_PREFIX=()
if [ -n "$PIN_CPUS" ] && command -v taskset >/dev/null 2>&1; then
    echo ">>> Heterogeneous big.LITTLE CPU detected; pinning benchmarks to performance cores: ${PIN_CPUS}"
    TASKSET_PREFIX=(taskset -c "$PIN_CPUS")
fi

rustc -O fib_bench.rs -o fib_native
rustc --target wasm32-wasip1 -O fib_bench.rs -o fib.wasm
wasmtime compile -O opt-level=2 fib.wasm -o fib.cwasm

rustc -O throughput_bench.rs -o throughput_native
rustc --target wasm32-wasip1 -O throughput_bench.rs -o throughput.wasm
wasmtime compile -O opt-level=2 throughput.wasm -o throughput.cwasm

HAS_DOCKER=false
if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
    echo ">>> Building local warm Docker baseline image (wasmbook-fib-bench:local)..."
    docker build -q -t wasmbook-fib-bench:local . >/dev/null
    HAS_DOCKER=true
else
    echo ">>> WARNING: Docker daemon not accessible; skipping Docker baseline row."
fi

echo ">>> Building in-process Wasmtime host memory & instantiation harness..."
cargo build --release --manifest-path host_memory_measure/Cargo.toml

python3 - "$ROUNDS" "$HAS_DOCKER" "$PIN_CPUS" <<'PY'
import hashlib, json, os, platform, subprocess, sys, time

rounds = int(sys.argv[1])
has_docker = sys.argv[2].lower() == "true"
pin_cpus = sys.argv[3]
prefix = ["taskset", "-c", pin_cpus] if pin_cpus else []

def bench_cmd(cmd):
    full_cmd = prefix + cmd
    vals = []
    subprocess.run(full_cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    for _ in range(rounds):
        t0 = time.perf_counter()
        subprocess.run(full_cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        vals.append((time.perf_counter() - t0) * 1000.0)
    vals.sort()
    return {
        "p50_ms": round(vals[len(vals)//2], 2),
        "p95_ms": round(vals[min(len(vals)-1, int(len(vals)*0.95))], 2),
        "min_ms": round(vals[0], 2),
        "max_ms": round(vals[-1], 2),
    }

cpu_models = []
if os.path.exists("/proc/cpuinfo"):
    for ln in open("/proc/cpuinfo"):
        if ":" not in ln:
            continue
        k, v = ln.split(":", 1)
        if k.strip() in ("model name", "Model", "Hardware", "cpu model"):
            val = v.strip()
            if val and not val.isdigit() and val not in cpu_models:
                cpu_models.append(val)
if not cpu_models:
    try:
        for ln in subprocess.check_output(["lscpu"], text=True).splitlines():
            if "Model name:" in ln:
                cpu_models.append(ln.split(":", 1)[1].strip())
    except Exception:
        pass

os_pretty = platform.platform()
if os.path.exists("/etc/os-release"):
    for ln in open("/etc/os-release"):
        if ln.startswith("PRETTY_NAME="):
            os_pretty = ln.split("=", 1)[1].strip().strip('"')

page_size = int(subprocess.check_output(["getconf", "PAGESIZE"], text=True).strip())
fs_type = subprocess.check_output(["df", "-T", "."], text=True).splitlines()[-1].split()[1]
mem_total_kib = 0
if os.path.exists("/proc/meminfo"):
    for ln in open("/proc/meminfo"):
        if ln.startswith("MemTotal:"):
            mem_total_kib = int(ln.split()[1])

wasm_sha256 = hashlib.sha256(open("fib.wasm", "rb").read()).hexdigest()

res = {
    "environment": {
        "arch": platform.machine(),
        "cpu_models": cpu_models or [platform.processor()],
        "cpu_count": os.cpu_count(),
        "pinned_performance_cpus": pin_cpus or "none (homogeneous)",
        "os_pretty_name": os_pretty,
        "kernel": platform.release(),
        "kernel_page_size_bytes": page_size,
        "ram_total_mib": round(mem_total_kib / 1024.0, 1),
        "workspace_fs_type": fs_type,
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "wasmtime": subprocess.check_output(["wasmtime", "--version"], text=True).strip(),
        "rounds": rounds,
    },
    "artifact_sizes_bytes": {
        "fib_native": os.path.getsize("fib_native"),
        "fib_wasm": os.path.getsize("fib.wasm"),
        "fib_wasm_sha256": wasm_sha256,
        "fib_cwasm": os.path.getsize("fib.cwasm"),
    },
    "cold_start": {
        "native_elf_cli": bench_cmd(["./fib_native"]),
        "wasmtime_jit_cli": bench_cmd(["wasmtime", "run", "fib.wasm"]),
        "wasmtime_aot_cli": bench_cmd(["wasmtime", "run", "--allow-precompiled", "fib.cwasm"]),
    },
    "throughput_200m_rounds": {
        "native": json.loads(subprocess.check_output(prefix + ["./throughput_native"], text=True).strip()),
        "wasmtime_aot": json.loads(subprocess.check_output(prefix + ["wasmtime", "run", "--allow-precompiled", "throughput.cwasm"], text=True).strip()),
    },
}

if has_docker:
    # Docker daemon executes container externally, no local taskset wrapper on CLI needed
    vals = []
    subprocess.run(["docker", "run", "--rm", "wasmbook-fib-bench:local"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    for _ in range(rounds):
        t0 = time.perf_counter()
        subprocess.run(["docker", "run", "--rm", "wasmbook-fib-bench:local"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        vals.append((time.perf_counter() - t0) * 1000.0)
    vals.sort()
    res["cold_start"]["docker_alpine_warm_image"] = {
        "p50_ms": round(vals[len(vals)//2], 2),
        "p95_ms": round(vals[min(len(vals)-1, int(len(vals)*0.95))], 2),
        "min_ms": round(vals[0], 2),
        "max_ms": round(vals[-1], 2),
    }

inproc = subprocess.check_output(prefix + ["./host_memory_measure/target/release/ch02-host-memory-bench", "./fib.wasm"], text=True)
res["in_process_aot_and_memory"] = json.loads(inproc)

arch_tag = platform.machine()
for out_name in ("measured_results.json", f"measured_results_{arch_tag}.json"):
    with open(out_name, "w", encoding="utf-8") as fp:
        json.dump(res, fp, indent=2, ensure_ascii=False)

print(json.dumps(res, indent=2, ensure_ascii=False))
PY
