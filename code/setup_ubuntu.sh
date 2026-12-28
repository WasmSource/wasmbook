#!/usr/bin/env bash
# Ubuntu / Debian / Kylin (x86_64 & aarch64) Multi-Arch Setup Script for Wasm Book
# --------------------------------------------------------------------------------
# Supports:
#   - x86_64  (Ubuntu 22.04/24.04, Debian 12, Kylin Desktop V10/2503)
#   - aarch64 (RK3588 Ubuntu 22.04/24.04 arm64, ARM64 servers)

set -euo pipefail

ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64)
        ARCH_STD="x86_64"
        ARCH_GO="amd64"
        ;;
    aarch64|arm64)
        ARCH_STD="aarch64"
        ARCH_GO="arm64"
        ;;
    *)
        echo "ERROR: Unsupported architecture '$ARCH' for full cloud-native setup."
        echo "For LoongArch64 (3A5000/3A6000), run: bash code/labs/cross-isa-loongarch/verify_cross_isa.sh"
        exit 1
        ;;
esac

export PATH="/usr/local/bin:$PATH"

echo ">>> Starting Wasm Book Environment Setup (detected arch: ${ARCH_STD})..."

# 0. Kylin OS KYSEC Developer Mode Check (check /usr/sbin explicitly when missing from user PATH)
GETSTATUS_BIN="$(command -v getstatus || true)"
if [ -z "$GETSTATUS_BIN" ] && [ -x /usr/sbin/getstatus ]; then
    GETSTATUS_BIN="/usr/sbin/getstatus"
elif [ -z "$GETSTATUS_BIN" ] && [ -x /sbin/getstatus ]; then
    GETSTATUS_BIN="/sbin/getstatus"
fi
if [ -n "$GETSTATUS_BIN" ]; then
    if "$GETSTATUS_BIN" | grep -qi "enforcing\|normal\|enabled"; then
        echo ">>> Detected Kylin KYSEC enforcement. Switching to softmode so unsigned binaries in /usr/local/bin can run..."
        sudo /usr/sbin/setstatus softmode 2>/dev/null || sudo setstatus softmode || true
    fi
fi

# 1. Base System Dependencies
echo ">>> Installing base build dependencies via apt..."
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libssl-dev curl wget git unzip xz-utils jq ca-certificates

# 2. Rust Toolchain & WASI Targets
if ! command -v rustc >/dev/null 2>&1; then
    echo ">>> Installing Rustup & stable toolchain..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
fi
# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

rustup target add wasm32-wasip1 wasm32-wasip2 wasm32-unknown-unknown

# Guard against OOM on <= 8 GiB RAM boards when compiling Cranelift/Wasmtime hosts
MEM_KIB="$(awk '/MemTotal/ {print $2}' /proc/meminfo 2>/dev/null || echo 16000000)"
if [ "$MEM_KIB" -lt 7800000 ]; then
    export CARGO_BUILD_JOBS=2
    echo ">>> Board RAM < 8 GiB detected; setting CARGO_BUILD_JOBS=2 to prevent linker OOM."
fi

# 3. Wasmtime CLI (v27.0.0 prebuilt binary for x86_64 / aarch64)
WASMTIME_VER="v27.0.0"
if [ ! -x /usr/local/bin/wasmtime ] && ! (command -v wasmtime >/dev/null 2>&1 && wasmtime --version | grep -q "27.0"); then
    echo ">>> Installing Wasmtime ${WASMTIME_VER} (${ARCH_STD}) to /usr/local/bin/wasmtime..."
    WT_TAR="wasmtime-${WASMTIME_VER}-${ARCH_STD}-linux.tar.xz"
    curl -fsSL "https://github.com/bytecodealliance/wasmtime/releases/download/${WASMTIME_VER}/${WT_TAR}" -o "/tmp/${WT_TAR}"
    tar -xJf "/tmp/${WT_TAR}" -C /tmp
    sudo install -m 0755 "/tmp/wasmtime-${WASMTIME_VER}-${ARCH_STD}-linux/wasmtime" /usr/local/bin/wasmtime
    rm -rf "/tmp/${WT_TAR}" "/tmp/wasmtime-${WASMTIME_VER}-${ARCH_STD}-linux"
else
    echo ">>> Wasmtime 27.0 already installed: $(wasmtime --version)"
fi
if [ -d "$HOME/.wasmtime/bin" ]; then
    echo ">>> NOTE: Found ~/.wasmtime/bin; ensure /usr/local/bin precedes ~/.wasmtime/bin in PATH to use Wasmtime 27.0."
fi

# 4. wasm-tools (v1.225.0 prebuilt binary - avoids 30-min cargo compile on ARM64)
WASM_TOOLS_VER="1.225.0"
if ! command -v wasm-tools >/dev/null 2>&1; then
    echo ">>> Installing prebuilt wasm-tools ${WASM_TOOLS_VER} (${ARCH_STD})..."
    WTO_TAR="wasm-tools-${WASM_TOOLS_VER}-${ARCH_STD}-linux.tar.gz"
    curl -fsSL "https://github.com/bytecodealliance/wasm-tools/releases/download/v${WASM_TOOLS_VER}/${WTO_TAR}" -o "/tmp/${WTO_TAR}"
    tar -xzf "/tmp/${WTO_TAR}" -C /tmp
    sudo install -m 0755 "/tmp/wasm-tools-${WASM_TOOLS_VER}-${ARCH_STD}-linux/wasm-tools" /usr/local/bin/wasm-tools
    rm -rf "/tmp/${WTO_TAR}" "/tmp/wasm-tools-${WASM_TOOLS_VER}-${ARCH_STD}-linux"
else
    echo ">>> wasm-tools already installed: $(wasm-tools --version)"
fi

# 5. Fermyon Spin (multi-arch installer supports amd64 & arm64)
if ! command -v spin >/dev/null 2>&1; then
    echo ">>> Installing Fermyon Spin..."
    (cd /tmp && curl -fsSL https://developer.fermyon.com/downloads/install.sh | bash && sudo install -m 0755 /tmp/spin /usr/local/bin/spin && rm -f /tmp/spin)
else
    echo ">>> Spin already installed: $(spin --version | head -n 1)"
fi

# 6. TinyGo v0.34.0 (tarball install avoids distro dpkg dependency conflicts on Kylin/Ubuntu)
TINYGO_VER="0.34.0"
if ! command -v tinygo >/dev/null 2>&1; then
    echo ">>> Installing TinyGo v${TINYGO_VER} (${ARCH_GO})..."
    TG_TAR="tinygo${TINYGO_VER}.linux-${ARCH_GO}.tar.gz"
    curl -fsSL "https://github.com/tinygo-org/tinygo/releases/download/v${TINYGO_VER}/${TG_TAR}" -o "/tmp/${TG_TAR}"
    sudo rm -rf /usr/local/tinygo
    sudo tar -xzf "/tmp/${TG_TAR}" -C /usr/local
    sudo ln -sf /usr/local/tinygo/bin/tinygo /usr/local/bin/tinygo
    rm -f "/tmp/${TG_TAR}"
else
    echo ">>> TinyGo already installed: $(tinygo version)"
fi

echo ">>> Setup Complete! Summary:"
echo "    rustc      : $(rustc --version)"
echo "    wasmtime   : $(wasmtime --version)"
echo "    wasm-tools : $(wasm-tools --version)"
echo "    spin       : $(spin --version | head -n 1)"
echo "    tinygo     : $(tinygo version)"
