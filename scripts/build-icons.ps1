# Build app icon assets from the master PNG.
# Outputs: assets/icons/icon.ico (16..256 px, PNG entries) and assets/icons/icon.png (256 px).
param(
    [string]$Source = (Join-Path $PSScriptRoot '..\assets\icons\icon-source.png'),
    [string]$OutDir = (Join-Path $PSScriptRoot '..\assets\icons')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$sourcePath = [System.IO.Path]::GetFullPath($Source)
if (-not (Test-Path -LiteralPath $sourcePath)) {
    throw "Icon source not found: $sourcePath"
}
$outPath = [System.IO.Path]::GetFullPath($OutDir)
New-Item -ItemType Directory -Force -Path $outPath | Out-Null

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$src = [System.Drawing.Image]::FromFile($sourcePath)
$images = @()
try {
    foreach ($size in $sizes) {
        $bitmap = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $graphics.Clear([System.Drawing.Color]::Transparent)
            $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
            $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $graphics.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
            $attributes = New-Object System.Drawing.Imaging.ImageAttributes
            $attributes.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
            $destRect = New-Object System.Drawing.Rectangle 0, 0, $size, $size
            $graphics.DrawImage($src, $destRect, 0, 0, $src.Width, $src.Height, [System.Drawing.GraphicsUnit]::Pixel, $attributes)
            $attributes.Dispose()
        }
        finally {
            $graphics.Dispose()
        }
        $stream = New-Object System.IO.MemoryStream
        $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
        $bytes = $stream.ToArray()
        $stream.Dispose()
        $bitmap.Dispose()
        $images += [pscustomobject]@{ Size = $size; Bytes = $bytes }
        if ($size -eq 256) {
            [System.IO.File]::WriteAllBytes((Join-Path $outPath 'icon.png'), $bytes)
        }
    }
}
finally {
    $src.Dispose()
}

# ICO container: header + one directory entry per PNG image + PNG payloads.
$icoPath = Join-Path $outPath 'icon.ico'
$file = [System.IO.File]::Create($icoPath)
$writer = New-Object System.IO.BinaryWriter $file
try {
    $writer.Write([uint16]0)                 # reserved
    $writer.Write([uint16]1)                 # type 1 = icon
    $writer.Write([uint16]$images.Count)     # image count
    $offset = 6 + (16 * $images.Count)
    foreach ($image in $images) {
        $dimension = 0
        if ($image.Size -lt 256) { $dimension = $image.Size }
        $writer.Write([byte]$dimension)      # width (0 = 256)
        $writer.Write([byte]$dimension)      # height (0 = 256)
        $writer.Write([byte]0)               # palette colors
        $writer.Write([byte]0)               # reserved
        $writer.Write([uint16]1)             # color planes
        $writer.Write([uint16]32)            # bits per pixel
        $writer.Write([uint32]$image.Bytes.Length)
        $writer.Write([uint32]$offset)
        $offset += $image.Bytes.Length
    }
    foreach ($image in $images) {
        $writer.Write($image.Bytes)
    }
}
finally {
    $writer.Dispose()
    $file.Dispose()
}

Write-Host "Built $icoPath (sizes: $($sizes -join ', '))"
Write-Host "Built $(Join-Path $outPath 'icon.png') (256x256)"
