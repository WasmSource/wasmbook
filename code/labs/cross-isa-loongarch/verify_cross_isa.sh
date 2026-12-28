#!/usr/bin/env bash
# 跨三大物理指令集（Intel x86_64 / RK3588 aarch64 / 龙芯 3A6000 loongarch64）
# 同一份 .wasm 二进制零重编运行、确定性逐位核对与编译器后端支持矩阵探针（耗时 < 2 分钟）
set -euo pipefail

cd "$(dirname "$0")"
WASM_FILE="portable_workload.wasm"

if [ ! -f "$WASM_FILE" ]; then
    echo "ERROR: $WASM_FILE not found!"
    exit 1
fi

echo ">>> [1/3] Verifying byte-for-byte SHA-256 integrity of precompiled $WASM_FILE..."
sha256sum -c portable_workload.wasm.sha256

echo ">>> [2/3] Probing available Wasm runtimes on $(uname -m)..."
python3 - <<'PY'
import hashlib, json, os, platform, shutil, subprocess, time

arch = platform.machine()
wasm_file = "portable_workload.wasm"
sha256 = hashlib.sha256(open(wasm_file, "rb").read()).hexdigest()

cpu_model = ""
if os.path.exists("/proc/cpuinfo"):
    for ln in open("/proc/cpuinfo"):
        if ":" not in ln:
            continue
        k, v = ln.split(":", 1)
        if k.strip().lower() in ("model name", "hardware", "cpu model"):
            val = v.strip()
            if val and not val.isdigit():
                cpu_model = val
                break
if not cpu_model:
    cpu_model = platform.processor()

os_pretty = platform.platform()
if os.path.exists("/etc/os-release"):
    for ln in open("/etc/os-release"):
        if ln.startswith("PRETTY_NAME="):
            os_pretty = ln.split("=", 1)[1].strip().strip('"')

candidates = [
    ("wasmtime", ["wasmtime", "run", wasm_file], ["wasmtime", "--version"]),
    ("wasmedge", ["wasmedge", wasm_file], ["wasmedge", "--version"]),
    ("wamr_iwasm", ["iwasm", wasm_file], ["iwasm", "--version"]),
    ("nodejs_v8_wasi", ["node", "--no-warnings", "run_node_wasi.mjs", wasm_file], ["node", "--version"]),
]

runtimes_tested = []
for name, run_cmd, ver_cmd in candidates:
    bin_path = shutil.which(run_cmd[0])
    if not bin_path:
        runtimes_tested.append({"runtime": name, "available": False, "note": f"{run_cmd[0]} not installed"})
        continue
    try:
        ver = subprocess.check_output(ver_cmd, stderr=subprocess.STDOUT, text=True).splitlines()[0].strip()
    except Exception:
        ver = "unknown"
    try:
        # Warmup + 5 timed runs
        out = subprocess.check_output(run_cmd, stderr=subprocess.PIPE, text=True).strip()
        times = []
        for _ in range(5):
            t0 = time.perf_counter()
            subprocess.run(run_cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
            times.append((time.perf_counter() - t0) * 1000.0)
        times.sort()
        runtimes_tested.append({
            "runtime": name,
            "available": True,
            "version": ver,
            "status": "PASS",
            "median_ms": round(times[len(times)//2], 2),
            "stdout_json": json.loads(out.splitlines()[-1]),
        })
    except subprocess.CalledProcessError as e:
        runtimes_tested.append({
            "runtime": name,
            "available": True,
            "version": ver,
            "status": "UNSUPPORTED_OR_ERROR",
            "stderr": (e.stderr or "").strip()[:240],
        })

report = {
    "arch": arch,
    "cpu_model": cpu_model,
    "os_pretty_name": os_pretty,
    "kernel": platform.release(),
    "kernel_page_size_bytes": int(subprocess.check_output(["getconf", "PAGESIZE"], text=True).strip()),
    "wasm_artifact": wasm_file,
    "wasm_size_bytes": os.path.getsize(wasm_file),
    "wasm_sha256": sha256,
    "runtimes": runtimes_tested,
}

out_file = f"cross_isa_result_{arch}.json"
with open(out_file, "w", encoding="utf-8") as fp:
    json.dump(report, fp, indent=2, ensure_ascii=False)

print(json.dumps(report, indent=2, ensure_ascii=False))
print(f"\n>>> [3/3] Saved report to {os.path.abspath(out_file)}")
PY
