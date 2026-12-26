param([string]$Dir)
# Trial only: one picture of the whole screen every 2 seconds, named by its time, to see what a step really did.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
while ($true) {
    try {
        $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
        $g = [Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
        $bmp.Save((Join-Path $Dir ((Get-Date -Format 'HHmmss') + '.jpg')), [Drawing.Imaging.ImageFormat]::Jpeg)
        $g.Dispose(); $bmp.Dispose()
    } catch { }
    Start-Sleep -Seconds 2
}
