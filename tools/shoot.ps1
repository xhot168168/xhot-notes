# 运行演示程序，它每打印一行「看 …」就截一次整个屏幕。只在自动构建的机器上用。
param([string]$Program, [string]$Out)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Out | Out-Null
$script:index = 0
& $Program | ForEach-Object {
    Write-Output $_
    if ($_ -notmatch '^看 ') { return }
    $area = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = New-Object Drawing.Bitmap $area.Width, $area.Height
    $canvas = [Drawing.Graphics]::FromImage($image)
    $canvas.CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
    $image.Save((Join-Path (Resolve-Path $Out) "$($script:index).png"))
    $canvas.Dispose(); $image.Dispose()
    $script:index++
}
if ($script:index -lt 6) { throw "只截到 $($script:index) 张，演示没有走完" }
