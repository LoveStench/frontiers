# Runs a program under the throttled profile (docs/performance.md): pinned to
# 6 physical cores (one logical CPU per core, no SMT siblings) from launch,
# like the low end of the reference CPU (6-8 cores). Per-core speed is not
# throttled; see the CPU factor in docs/performance.md.
#
# Usage (project root):
#   .\tools\throttle.ps1 target\release\headless-runner.exe bench --years 10
#   .\tools\throttle.ps1 $env:GODOT_BIN --path godot
param(
    [Parameter(Mandatory = $true, Position = 0)][string]$Program,
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$Arguments,
    [int]$Cores = 6
)

$ErrorActionPreference = 'Stop'
$logical = [Environment]::ProcessorCount
if ($Cores * 2 -gt $logical) { throw "Need $($Cores * 2) logical CPUs for $Cores cores without SMT siblings; this PC has $logical." }

# Every other logical CPU (0, 2, 4, ...) is one per physical core on SMT CPUs.
[uint64]$mask = 0
for ($i = 0; $i -lt $Cores; $i++) { $mask = $mask -bor ([uint64]1 -shl ($i * 2)) }
$hex = '{0:X}' -f $mask

$program = (Resolve-Path $Program).Path
$quotedArgs = ($Arguments | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } }) -join ' '
Write-Output "throttle: $Cores cores (affinity 0x$hex): $program $quotedArgs"
# `start /affinity` applies the mask from launch; /b /wait keeps output in this console.
& cmd.exe /c "start `"`" /b /wait /affinity $hex `"$program`" $quotedArgs"
exit $LASTEXITCODE
