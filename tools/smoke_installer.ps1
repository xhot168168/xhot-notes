# 在 Windows 上装一遍、打开、截图、再卸载，确认安装包能用。只给自动构建的机器用：会动当前用户的数据。
#   pwsh tools/smoke_installer.ps1 <安装包> <截图存放目录>
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Shots)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/screen.ps1"

function Assert([bool]$ok, [string]$what) {
    if (-not $ok) { throw "不符合预期：$what" }
    "通过：$what"
}

$Setup = (Resolve-Path $Setup).Path
$Shots = (New-Item -ItemType Directory -Force $Shots).FullName
$dir = "$env:LOCALAPPDATA\Programs\xhot-notes"
$exe = "$dir\xhot-notes.exe"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\XHot Notes.lnk"
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\xhot-notes'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$notes = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'XHot Notes'
if (Test-Path $notes) { throw "已经有笔记，不去动它：$notes" }

$install = Start-Process $Setup '/S' -Wait -PassThru
Assert ($install.ExitCode -eq 0) '静默安装'
Assert ((Test-Path $exe) -and (Test-Path $link) -and (Test-Path $key)) '程序、开始菜单、卸载信息都在'
Assert ((Get-ItemProperty $key).DisplayName -eq 'XHot Notes') '卸载列表里的名字'
$info = (Get-Item $exe).VersionInfo
Assert ($info.ProductName -eq 'XHot Notes' -and $info.ProductVersion) "版本信息 $($info.ProductVersion)"
$linked = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe)) -match '(?i)vcruntime140\.dll'
Assert (-not $linked) '不依赖 VC++ 运行库'

New-Item -ItemType Directory -Force $notes | Out-Null
[IO.File]::WriteAllText("$notes\留着.md", "# 留着`n卸载后还在`n")
$app = Start-Process $exe -PassThru
Start-Sleep 8
Save-Screen (Join-Path $Shots 'running.png')
Assert (-not $app.HasExited) '启动后仍在运行'
$again = Start-Process $Setup '/S' -Wait -PassThru
Assert ($again.ExitCode -ne 0 -and (Test-Path $exe)) '程序运行时不覆盖安装'
Start-Process $exe
Start-Sleep 3
Assert (@(Get-Process xhot-notes).Count -eq 1) '没有多开一个'
# 真正退出要从托盘菜单选，脚本里直接结束。
$app.Kill()
$app.WaitForExit()

New-ItemProperty $run 'XHot Notes' -Value "`"$exe`"" -Force | Out-Null
Start-Process "$dir\uninstall.exe" '/S' -Wait
# 卸载程序会把自己拷到临时目录再执行，要等它真正做完。
for ($i = 0; $i -lt 30 -and (Test-Path $dir); $i++) { Start-Sleep 1 }
Assert (-not (Test-Path $dir) -and -not (Test-Path $link) -and -not (Test-Path $key)) '卸载干净'
Assert (-not (Get-Item $run).GetValue('XHot Notes')) '开机启动也去掉了'
Assert (Test-Path "$notes\留着.md") '卸载后保留笔记'
