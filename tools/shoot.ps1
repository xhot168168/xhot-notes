# 运行演示程序，它每打印一行「看 …」就截一次屏，图片按先后编号，名字记在 log.txt。
param([string]$Program, [string]$Out, [int]$Least = 6)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
. "$PSScriptRoot/screen.ps1"
$folder = (New-Item -ItemType Directory -Force $Out).FullName
$script:index = 0
# 程序往错误输出写日志不算失败，看退出码。
$ErrorActionPreference = 'Continue'
& $Program 2>&1 | ForEach-Object {
    $line = "$_"
    if ($line -match '^看 ') {
        Save-Screen (Join-Path $folder ('{0:00}.png' -f $script:index))
        $line = '{0:00} {1}' -f $script:index, $line
        $script:index++
    }
    Write-Output $line
} | Tee-Object (Join-Path $folder 'log.txt')
if ($LASTEXITCODE -ne 0) { throw "演示程序出错退出：$LASTEXITCODE" }
if ($script:index -lt $Least) { throw "只截到 $($script:index) 张，演示没有走完" }
