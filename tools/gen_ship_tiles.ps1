# Placeholder tileset for editing ship layouts in Tiled (not shipped art).
# Writes data/ships/ship_tiles.png: tile 0 = floor, tile 1 = wall/hull (32 px each).
# Usage (project root): .\tools\gen_ship_tiles.ps1
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'data\ships\ship_tiles.png'
$bmp = New-Object System.Drawing.Bitmap 64, 32
$g = [System.Drawing.Graphics]::FromImage($bmp)
try {
    $floor = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 58, 64, 74))
    $grid = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 76, 84, 96))
    $wall = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 140, 150, 166))
    $g.FillRectangle($floor, 0, 0, 32, 32)
    $g.DrawRectangle($grid, 0, 0, 31, 31)
    $g.FillRectangle($wall, 32, 0, 32, 32)
    $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-Output "Wrote $out"
}
finally {
    $g.Dispose()
    $bmp.Dispose()
}
