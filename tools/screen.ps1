# 截整个屏幕。只在自动构建的机器上用。
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

function Save-Screen([string]$File) {
    $area = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = New-Object Drawing.Bitmap $area.Width, $area.Height
    $canvas = [Drawing.Graphics]::FromImage($image)
    $canvas.CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
    $image.Save($File)
    $canvas.Dispose(); $image.Dispose()
}
