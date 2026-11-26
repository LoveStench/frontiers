# Builds the godot-bridge GDExtension and copies it to godot/bin/windows/.
# Usage (project root): .\tools\build-bridge.ps1 [-Release]
param([switch]$Release)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargoArgs = @('build', '-p', 'godot-bridge')
$profileDir = 'debug'
if ($Release) {
    $cargoArgs += '--release'
    $profileDir = 'release'
}

Push-Location $root
try {
    # cargo prints progress on stderr; with 'Stop', Windows PowerShell 5.1 would
    # treat that as an error whenever output is redirected. Judge by exit code.
    $ErrorActionPreference = 'Continue'
    & cargo @cargoArgs
    $ErrorActionPreference = 'Stop'
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
    $dest = Join-Path $root 'godot\bin\windows'
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item (Join-Path $root "target\$profileDir\godot_bridge.dll") $dest -Force
    Write-Output "Copied $profileDir godot_bridge.dll to $dest"
}
finally {
    Pop-Location
}
