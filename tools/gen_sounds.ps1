# Placeholder sounds (not shipped audio): synthesises short 16-bit mono WAVs
# into godot/assets/audio/placeholder/ from simple recipes (noise bursts,
# tones, sweeps). See docs/audio-bible.md for what each cue is for.
# Usage (project root): .\tools\gen_sounds.ps1
$ErrorActionPreference = 'Stop'
$rate = 22050
$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'godot\assets\audio\placeholder'
New-Item -ItemType Directory -Force $out | Out-Null

# Deterministic noise so regenerating gives identical files.
$script:seed = [uint32]12345
function Get-Noise {
    $script:seed = [uint32](($script:seed * [uint64]1103515245 + 12345) % 4294967296)
    return ($script:seed / 2147483648.0) - 1.0
}

# kind: noise | tone | sweep. f0/f1 in Hz; decay is the envelope's time constant in seconds.
function New-Cue([string]$name, [double]$seconds, [string]$kind, [double]$f0, [double]$f1, [double]$decay, [double]$gain) {
    $count = [int]($seconds * $rate)
    $samples = New-Object 'int16[]' $count
    $phase = 0.0
    for ($i = 0; $i -lt $count; $i++) {
        $t = $i / $rate
        $env = [Math]::Exp(-$t / $decay) * [Math]::Min(1.0, $t * 400.0)
        $f = $f0 + ($f1 - $f0) * ($t / $seconds)
        $phase += 2.0 * [Math]::PI * $f / $rate
        switch ($kind) {
            'noise' { $v = (Get-Noise) * 0.7 + [Math]::Sin($phase) * 0.3 }
            'tone' { $v = [Math]::Sin($phase) }
            default { $v = [Math]::Sin($phase) * 0.8 + (Get-Noise) * 0.2 }
        }
        $samples[$i] = [int16]([Math]::Max(-1.0, [Math]::Min(1.0, $v * $env * $gain)) * 32000)
    }
    $path = Join-Path $out "$name.wav"
    $stream = [IO.File]::Create($path)
    $w = New-Object IO.BinaryWriter $stream
    try {
        $bytes = $count * 2
        $w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int]($bytes + 36)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVE'))
        $w.Write([Text.Encoding]::ASCII.GetBytes('fmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1)
        $w.Write([int]$rate); $w.Write([int]($rate * 2)); $w.Write([int16]2); $w.Write([int16]16)
        $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$bytes)
        foreach ($s in $samples) { $w.Write($s) }
    }
    finally { $w.Dispose() }
    Write-Output "wrote $name.wav"
}

#        name            secs  kind    f0     f1    decay  gain
New-Cue 'shot_officer'   0.18 'noise'  180    90    0.035  0.9
New-Cue 'shot_enemy'     0.20 'noise'  260    140   0.045  0.6
New-Cue 'hit'            0.10 'tone'   220    110   0.025  0.7
New-Cue 'kill'           0.35 'sweep'  300    80    0.12   0.7
New-Cue 'shield_break'   0.40 'sweep'  900    200   0.15   0.6
New-Cue 'reload'         0.25 'noise'  1200   900   0.02   0.5
New-Cue 'throw'          0.15 'sweep'  400    700   0.05   0.4
New-Cue 'explosion'      0.80 'noise'  60     30    0.25   1.0
New-Cue 'use'            0.20 'tone'   520    520   0.06   0.5
New-Cue 'medkit'         0.30 'tone'   660    880   0.12   0.5
New-Cue 'surrender'      0.90 'tone'   440    660   0.40   0.5
New-Cue 'officer_down'   1.00 'sweep'  330    90    0.40   0.6

# Trade (Stage 7): the player's own trades and travel.
#        name            secs  kind    f0     f1    decay  gain
New-Cue 'trade_buy'      0.25 'tone'   520    780   0.08   0.45
New-Cue 'trade_sell'     0.35 'tone'   780    1040  0.12   0.45
New-Cue 'depart'         0.90 'sweep'  90     180   0.40   0.55
New-Cue 'arrive'         0.90 'sweep'  180    90    0.40   0.55
New-Cue 'trade_refused'  0.22 'tone'   200    160   0.08   0.45
New-Cue 'raided'         0.70 'noise'  140    60    0.22   0.75
New-Cue 'toll_demand'    0.80 'tone'   330    220   0.30   0.6
New-Cue 'toll_paid'      0.40 'tone'   440    330   0.14   0.45
New-Cue 'toll_refused'   0.45 'sweep'  220    400   0.16   0.55
