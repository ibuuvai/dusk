$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$source = [Drawing.Image]::FromFile((Join-Path $root 'assets\mark.png'))
$sizes = 16,20,24,32,40,48,64,128
$frames = [Collections.Generic.List[byte[]]]::new()
try {
    foreach ($size in $sizes) {
        $bitmap = [Drawing.Bitmap]::new($size, $size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        $frame = [IO.MemoryStream]::new()
        try {
            $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $graphics.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $graphics.CompositingMode = [Drawing.Drawing2D.CompositingMode]::SourceCopy
            $graphics.DrawImage($source, 0, 0, $size, $size)
            $bitmap.Save($frame, [Drawing.Imaging.ImageFormat]::Png)
            $frames.Add($frame.ToArray())
        } finally {
            $frame.Dispose()
            $graphics.Dispose()
            $bitmap.Dispose()
        }
    }
    $output = [IO.BinaryWriter]::new([IO.File]::Create((Join-Path $root 'dusk.ico')))
    try {
        $output.Write([uint16]0)
        $output.Write([uint16]1)
        $output.Write([uint16]$sizes.Count)
        $offset = 6 + 16 * $sizes.Count
        for ($i = 0; $i -lt $sizes.Count; $i++) {
            $output.Write([byte]$sizes[$i])
            $output.Write([byte]$sizes[$i])
            $output.Write([uint16]0)
            $output.Write([uint16]1)
            $output.Write([uint16]32)
            $output.Write([uint32]$frames[$i].Length)
            $output.Write([uint32]$offset)
            $offset += $frames[$i].Length
        }
        foreach ($frame in $frames) { $output.Write($frame) }
    } finally {
        $output.Dispose()
    }
} finally {
    $source.Dispose()
}
