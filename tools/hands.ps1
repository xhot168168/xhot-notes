# 用真实的鼠标键盘操作正式程序，验证脚本演示代替不了的部分。
# 只在自动构建的机器上用：会移动鼠标、打字，还会往回收站丢一个文件。
param([string]$Program, [string]$Out)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/screen.ps1"
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Hand {
    [StructLayout(LayoutKind.Sequential)] public struct Spot { public int X, Y; }
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Spot at);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr window, int x, int y, int w, int h, bool paint);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    public static uint Owner(IntPtr window) { uint id; GetWindowThreadProcessId(window, out id); return id; }
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr window, uint which);
    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr window, int index);
    public static int ExtraStyleAt(int x, int y) { return GetWindowLong(GetAncestor(WindowFromPoint(new Spot { X = x, Y = y }), 2), -20); }
    public static uint OwnerAt(int x, int y) { return Owner(WindowFromPoint(new Spot { X = x, Y = y })); }
}
'@
$zero = [UIntPtr]::Zero
$width = [Hand]::GetSystemMetrics(0); $height = [Hand]::GetSystemMetrics(1)
$middle = [int]($width / 2)
# 用绝对坐标的输入事件，系统才当成真的在动鼠标。
function Move-To($x, $y) {
    [Hand]::mouse_event(0x8001, [int](($x + 0.5) * 65536 / $width), [int](($y + 0.5) * 65536 / $height), 0, $zero)
    Start-Sleep -Milliseconds 15
}
function Slide($x0, $y0, $x1, $y1, $steps = 30) {
    foreach ($i in 0..$steps) {
        Move-To ($x0 + ($x1 - $x0) * $i / $steps) ($y0 + ($y1 - $y0) * $i / $steps)
    }
}
function Press { [Hand]::mouse_event(2, 0, 0, 0, $zero); Start-Sleep -Milliseconds 120 }
function Release { [Hand]::mouse_event(4, 0, 0, 0, $zero); Start-Sleep -Milliseconds 120 }
function Click($x, $y) { Move-To $x $y; Press; Release }
function Right-Click($x, $y) {
    Move-To $x $y
    [Hand]::mouse_event(8, 0, 0, 0, $zero); Start-Sleep -Milliseconds 80
    [Hand]::mouse_event(16, 0, 0, 0, $zero); Start-Sleep -Milliseconds 500
}
function Chord([byte[]]$keys) {
    foreach ($key in $keys) { [Hand]::keybd_event($key, 0, 0, $zero); Start-Sleep -Milliseconds 30 }
    [array]::Reverse($keys)
    foreach ($key in $keys) { [Hand]::keybd_event($key, 0, 2, $zero); Start-Sleep -Milliseconds 30 }
}

# 面板展开时这一小块是浅色，收着时露出底下的深色终端。鼠标移开后窗口不接鼠标，问系统问不出来。
function Is-Open {
    $image = [Drawing.Bitmap]::new(60, 20)
    $paint = [Drawing.Graphics]::FromImage($image)
    $paint.CopyFromScreen($middle, 250, 0, 0, $image.Size)
    $sum = 0
    foreach ($x in 0..59) { foreach ($y in 0..19) { $sum += $image.GetPixel($x, $y).GetBrightness() } }
    $paint.Dispose(); $image.Dispose()
    $sum / 1200 -gt 0.75
}

$folder = (New-Item -ItemType Directory -Force $Out).FullName
$script:failed = 0; $script:index = 0
function Shot($name) {
    Save-Screen (Join-Path $folder ('{0:00}.png' -f $script:index))
    Say ('{0:00} 看 {1}' -f $script:index, $name)
    $script:index++
}
function Say($text) { Write-Host $text; Add-Content (Join-Path $folder 'log.txt') $text -Encoding utf8 }
function Check($name, $ok) {
    if ($ok) { Say "通过 $name" } else { Say "失败 $name"; $script:failed++ }
}

$data = Join-Path $env:RUNNER_TEMP 'xhot-notes-hands'
$drop = Join-Path $env:RUNNER_TEMP 'drop'
New-Item -ItemType Directory -Force "$data/notes", $drop | Out-Null
$note = "$data/notes/试拖件.md"
[IO.File]::WriteAllText($note, "# 试拖件`n正文`n")
[IO.File]::WriteAllText("$data/settings.json", '{"lang":"zh"}')
$env:XHOT_NOTES_DATA_DIR = $data

# 下半屏放一个资源管理器窗口，接住拖出来的文件，也当「原来在用的应用」。
$shell = New-Object -ComObject Shell.Application
$shell.Open($drop)
Start-Sleep 4
$window = @($shell.Windows() | Where-Object { $_.LocationURL -like '*drop*' })[0]
$explorer = [IntPtr]$window.HWND
[Hand]::MoveWindow($explorer, 60, 430, 900, 280, $true) | Out-Null
[Hand]::SetForegroundWindow($explorer) | Out-Null

Move-To $middle 600
$app = Start-Process $Program -PassThru -RedirectStandardError (Join-Path $folder 'stderr.txt')
Start-Sleep 4
$front = [Hand]::GetForegroundWindow()
Check '启动时不抢前台' ([Hand]::Owner($front) -ne $app.Id)
Check '收着时四周不挡点击' ([Hand]::OwnerAt($middle, 200) -ne $app.Id)

Slide $middle 200 $middle 8
Start-Sleep -Milliseconds 900
Shot '真鼠标悬停'
# 工具窗口（0x80）不上任务栏，除非又标了 0x40000。
Check '任务栏上没有它' ([Hand]::OwnerAt($middle, 200) -eq $app.Id -and ([Hand]::ExtraStyleAt($middle, 200) -band 0x40080) -eq 0x80)
Check '悬停后展开，面板接鼠标' ([Hand]::OwnerAt($middle, 8) -eq $app.Id)
Check '看得到面板' (Is-Open)
Check '悬停不抢键盘' ([Hand]::GetForegroundWindow() -eq $front)
Slide $middle 8 $middle 600
Start-Sleep -Milliseconds 900
Shot '真鼠标移开'
Check '移开后收回' (-not (Is-Open))

Chord 0x12, 0x10, 0x4E
Start-Sleep -Milliseconds 900
Check '快捷键展开并拿到键盘' ([Hand]::Owner([Hand]::GetForegroundWindow()) -eq $app.Id)
Chord 0x11, 0x23
foreach ($key in [byte[]](0x41, 0x42, 0x43)) { Chord $key }
# 停笔半秒才存，多等一会儿。
Start-Sleep -Milliseconds 1500
Shot '快捷键后打字'
$text = [IO.File]::ReadAllText($note)
Say ("文件内容：" + ($text -replace "`n", '⏎'))
Check '打的字自动存盘' ($text -match 'abc')

Set-ItemProperty $note IsReadOnly $true
Chord 0x44
# 停笔半秒才存，多等一会儿。
Start-Sleep -Milliseconds 1500
Shot '文件只读，没存上'
Check '只读文件没被改' ([IO.File]::ReadAllText($note) -notmatch 'abcd')
Set-ItemProperty $note IsReadOnly $false
Start-Sleep 6
Shot '恢复后自动补存'
Check '恢复后自动补存' ([IO.File]::ReadAllText($note) -match 'abcd')

Chord 0x1B
Start-Sleep -Milliseconds 900
Check 'Esc 收起并还回键盘' (-not (Is-Open) -and [Hand]::GetForegroundWindow() -eq $front)

# 第一个标签的中间。
$tab = @(($middle - 200), 28)
Slide $middle 200 $middle 8
Start-Sleep -Milliseconds 900
Slide $middle 8 $tab[0] $tab[1]
Press
Slide $tab[0] $tab[1] $middle 250
Start-Sleep -Milliseconds 300
Shot '拖成卡片'
Slide $middle 250 $middle 600
Start-Sleep -Milliseconds 600
Shot '拖到资源管理器上'
Release
Start-Sleep 2
Shot '松手之后'
$got = "$drop/试拖件.md"
Check '拖出来的文件到了文件夹' (Test-Path $got)
Check '拖的是副本，原笔记还在' (Test-Path $note)
if (Test-Path $got) { Check '内容一致' ([IO.File]::ReadAllText($got) -eq [IO.File]::ReadAllText($note)) }
Move-To $middle 740
Start-Sleep 1
Check '拖完标签，移开就收回' (-not (Is-Open))

Slide $middle 200 $middle 8
Start-Sleep -Milliseconds 900
Right-Click $tab[0] $tab[1]
Shot '右键菜单'
Click ($tab[0] + 40) ($tab[1] + 92)
Start-Sleep 1
Shot '删除后'
Check '删除后文件不在了' (-not (Test-Path $note))
$bin = @($shell.Namespace(10).Items() | Where-Object { $_.Name -like '*试拖件*' })
Check '文件在回收站里' ($bin.Count -gt 0)
Click ($middle + 58) 338
Start-Sleep 1
Shot '撤销后'
Check '撤销后文件回来了' (Test-Path $note)

Chord 0x1B
Start-Sleep 1
Move-To $middle 740
# 反过来：把资源管理器里的文件拖到刘海上暂存，再拖去另一个文件夹。
$row = @(316, 608)
Move-To $row[0] $row[1]
Press
Slide $row[0] $row[1] $middle 8 60
foreach ($i in 0..40) { Move-To ($middle + $i % 2) 8 }
Slide $middle 8 $middle 200
Start-Sleep -Milliseconds 500
Shot '拖着文件到面板上'
Release
Start-Sleep 1
Shot '暂存之后'
$shelf = "$data/shelf.json"
Check '拖进来的文件记下了' ((Test-Path $shelf) -and [IO.File]::ReadAllText($shelf) -match '试拖件')
Move-To $middle 740
Start-Sleep 1
$other = Join-Path $env:RUNNER_TEMP 'other'
New-Item -ItemType Directory -Force $other | Out-Null
$window.Navigate($other)
Start-Sleep 2
Slide $middle 200 $middle 8
Start-Sleep -Milliseconds 900
$chip = @(($middle - 180), 346)
Slide $middle 8 $chip[0] $chip[1]
Press
Slide $chip[0] $chip[1] $middle 600
Start-Sleep -Milliseconds 600
Shot '从暂存架拖出去'
Release
Start-Sleep 2
Check '暂存的文件拖到了另一个文件夹' (Test-Path "$other/试拖件.md")
Check '原来那份还在' (Test-Path $got)
Move-To $middle 740
Start-Sleep 1
Check '拖完暂存的文件，移开就收回' (-not (Is-Open))
Check '程序一直开着' (-not $app.HasExited)
# 新程序的托盘图标默认收在「^」里。
Chord 0x5B, 0x42
Start-Sleep -Milliseconds 500
Chord 0x0D
Start-Sleep 1
Shot '托盘'
Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
if ($script:failed) { throw "$($script:failed) 项没通过" }
