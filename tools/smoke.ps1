# 打开正式程序，看它能不能一直开着，静止时占用多少。数据放临时目录。
param([string]$Program, [string]$Out)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/screen.ps1"
$folder = (New-Item -ItemType Directory -Force $Out).FullName
$env:XHOT_NOTES_DATA_DIR = Join-Path $env:RUNNER_TEMP 'xhot-notes-smoke'
$app = Start-Process $Program -PassThru -RedirectStandardError (Join-Path $folder 'stderr.txt')
Start-Sleep 5
$before = (Get-Process -Id $app.Id).CPU
Start-Sleep 5
if ($app.HasExited) { throw "程序自己退出了：$($app.ExitCode)" }
$now = Get-Process -Id $app.Id
Save-Screen (Join-Path $folder '00.png')
$size = (Get-Item $Program).Length / 1MB
$text = '程序 {0:0.0} MB，内存 {1:0} MB，静止 5 秒用了 {2:0.00} 秒 CPU' -f $size, ($now.WorkingSet64 / 1MB), ($now.CPU - $before)
$text | Tee-Object (Join-Path $folder 'log.txt')
Stop-Process -Id $app.Id
