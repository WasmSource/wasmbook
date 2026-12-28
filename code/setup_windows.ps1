# Windows 11 Setup Script for Wasm Book Companion Code
# ----------------------------------------------------
# Automates installation of Rust, Wasmtime, TinyGo, wasm-tools, and Spin on Windows x86_64.

$ErrorActionPreference = "Stop"
Write-Host ">>> Starting Windows 11 Wasm Toolchain Setup..." -ForegroundColor Cyan

$WingetTools = @(
    @{Id="Rustlang.Rustup"; Name="Rustup"},
    @{Id="BytecodeAlliance.Wasmtime"; Name="Wasmtime"},
    @{Id="tinygo-org.tinygo"; Name="TinyGo"}
)

foreach ($Tool in $WingetTools) {
    Write-Host "Checking $($Tool.Name)..."
    winget list -e --id $Tool.Id | Out-Null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "Installing $($Tool.Name)..." -ForegroundColor Yellow
        winget install -e --id $Tool.Id --accept-source-agreements --accept-package-agreements
    } else {
        Write-Host "$($Tool.Name) is already installed." -ForegroundColor Green
    }
}

# Refresh PATH in current session
$env:Path = [System.Environment]::GetEnvironmentVariable("Path","Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path","User")

$BinDir = Join-Path $HOME ".wasmbook-bin"
New-Item -ItemType Directory -Force -Path $BinDir | Out-Null

# Prebuilt wasm-tools v1.225.0
if (-not (Get-Command wasm-tools -ErrorAction SilentlyContinue)) {
    Write-Host ">>> Downloading prebuilt wasm-tools v1.225.0..." -ForegroundColor Yellow
    $WtZip = Join-Path $env:TEMP "wasm-tools.zip"
    Invoke-WebRequest -Uri "https://github.com/bytecodealliance/wasm-tools/releases/download/v1.225.0/wasm-tools-1.225.0-x86_64-windows.zip" -OutFile $WtZip
    Expand-Archive -Force $WtZip -DestinationPath $env:TEMP
    Copy-Item -Force (Join-Path $env:TEMP "wasm-tools-1.225.0-x86_64-windows\wasm-tools.exe") $BinDir
}

# Prebuilt Fermyon Spin v3.1.1
if (-not (Get-Command spin -ErrorAction SilentlyContinue)) {
    Write-Host ">>> Downloading Fermyon Spin v3.1.1..." -ForegroundColor Yellow
    $SpinZip = Join-Path $env:TEMP "spin.zip"
    Invoke-WebRequest -Uri "https://github.com/fermyon/spin/releases/download/v3.1.1/spin-v3.1.1-windows-amd64.zip" -OutFile $SpinZip
    Expand-Archive -Force $SpinZip -DestinationPath $BinDir
}

$env:Path = "$BinDir;$env:Path"

if (Get-Command rustup -ErrorAction SilentlyContinue) {
    Write-Host ">>> Adding Wasm compilation targets..."
    rustup target add wasm32-wasip1 wasm32-wasip2 wasm32-unknown-unknown
} else {
    Write-Warning "rustup not yet visible in current shell; open a new PowerShell window and run: rustup target add wasm32-wasip1 wasm32-wasip2 wasm32-unknown-unknown"
}

Write-Host ">>> Windows Setup Complete! Prebuilt tools placed in $BinDir" -ForegroundColor Green
