# Runs a program under the throttled profile (docs/performance.md): pinned to
# 6 physical cores (one logical CPU per core, no SMT siblings) from launch,
# like the low end of the reference CPU (6-8 cores). Per-core speed is not
# throttled; see the CPU factor in docs/performance.md.
#
# Usage (project root):
#   .\tools\throttle.ps1 target\release\headless-runner.exe bench --years 10
#   .\tools\throttle.ps1 $env:GODOT_BIN --path godot
# Every argument after the program is passed through untouched (the script
# declares no parameters, so flags like -a are never taken as its own).
# Set $env:THROTTLE_CORES to change the core count.

$ErrorActionPreference = 'Stop'
if ($args.Count -lt 1) { throw 'usage: throttle.ps1 <program> [arguments...]' }
$cores = 6
if ($env:THROTTLE_CORES) { $cores = [int]$env:THROTTLE_CORES }
$logical = [Environment]::ProcessorCount
if ($cores * 2 -gt $logical) { throw "Need $($cores * 2) logical CPUs for $cores cores without SMT siblings; this PC has $logical." }

# Every other logical CPU (0, 2, 4, ...) is one per physical core on SMT CPUs.
[uint64]$mask = 0
for ($i = 0; $i -lt $cores; $i++) { $mask = $mask -bor ([uint64]1 -shl ($i * 2)) }
$hex = '{0:X}' -f $mask

$program = (Resolve-Path $args[0]).Path
$rest = @($args | Select-Object -Skip 1)
$quotedArgs = ($rest | ForEach-Object { if ("$_" -match '\s') { "`"$_`"" } else { "$_" } }) -join ' '
Write-Output "throttle: $cores cores (affinity 0x$hex): $program $quotedArgs"
# `start /affinity` applies the mask from launch (child processes inherit it);
# /b /wait keeps output in this console. Programs may write progress to stderr,
# which Windows PowerShell 5.1 would treat as an error under 'Stop'.
$ErrorActionPreference = 'Continue'
& cmd.exe /c "start `"`" /b /wait /affinity $hex `"$program`" $quotedArgs"
exit $LASTEXITCODE
