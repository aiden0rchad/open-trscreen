#Requires -RunAsAdministrator
# Install Open TRscreen: the editor, and the small player that keeps the cooler's screen going.
#   .\install.ps1            needs trscreen.exe and trscreen-player.exe beside it; what plays now keeps playing
#   .\install.ps1 -Undo      remove both and let TRCC start with Windows again (your looks stay in %LOCALAPPDATA%\TRscreen)
param([switch]$Undo)
$ErrorActionPreference = 'Stop'
$dir = "$env:ProgramFiles\TRscreen"         # only administrators can write here, and the player runs as administrator
$data = "$env:LOCALAPPDATA\TRscreen"
$trcc = 'C:\Program Files (x86)\TRCCCAPEN'
$menu = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs"
$link = "$menu\Open TRscreen.lnk"
$starter = 'TRCCAppStartup'
$old = "$dir\before"                        # a complete copy of what was there, only while an install is under way
$half = "$dir\before.part"                  # the same while it is being made or thrown away
$files = 'trscreen.exe', 'trscreen-player.exe', 'install.ps1'

function Stop-Player {
    if (Get-ScheduledTask TRscreen -ea 0) { Stop-ScheduledTask TRscreen -ea 0 }
    $mine = 'trscreen', 'trscreen-player'
    Get-Process $mine -ea 0 | Stop-Process -Force -ea 0
    Get-Process $mine -ea 0 | Wait-Process -Timeout 15 -ea 0
}
# A folder called `before` is always whole: it gets that name last and loses it first.
function Remove-Before {
    if (Test-Path $half) { Remove-Item $half -Recurse -Force }
    Rename-Item $old before.part
    Remove-Item $half -Recurse -Force -ea 0
}
# The task commands do not follow $ErrorActionPreference, so those that matter say -ea Stop themselves.
# Put back exactly what $old holds. If this fails halfway, $old is still there and the next run does it again.
function Restore-Before {
    Stop-Player
    foreach ($f in $files) {
        if (Test-Path "$old\$f") { Copy-Item "$old\$f" $dir -Force } elseif (Test-Path "$dir\$f") { Remove-Item "$dir\$f" -Force }
    }
    if (Test-Path "$old\start.lnk") { Copy-Item "$old\start.lnk" $link -Force } elseif (Test-Path $link) { Remove-Item $link -Force }
    if (Test-Path "$old\task.xml") {
        Register-ScheduledTask TRscreen -Xml (Get-Content "$old\task.xml" -Raw) -Force -ea Stop | Out-Null
        Start-ScheduledTask TRscreen -ea Stop
    } elseif (Get-ScheduledTask TRscreen -ea 0) { Unregister-ScheduledTask TRscreen -Confirm:$false -ea Stop }
    if (Test-Path "$old\trcc.txt") { Enable-ScheduledTask $starter -ea Stop | Out-Null; Start-ScheduledTask $starter -ea 0 }
    Remove-Before
}

if ($Undo) {
    Stop-Player
    Unregister-ScheduledTask TRscreen -Confirm:$false -ea 0
    Set-Location "$env:SystemDrive\"; [Environment]::CurrentDirectory = (Get-Location).ProviderPath
    Remove-Item $link -Force -ea 0
    Remove-Item $dir -Recurse -Force -ea 0; if (Test-Path $dir) { Write-Warning "could not remove $dir" }
    Enable-ScheduledTask $starter -ea 0 | Out-Null; Start-ScheduledTask $starter -ea 0
    "Open TRscreen is removed. If TRCC is installed, it starts with Windows again. Your looks are still in $data."; return
}

$new = $PSScriptRoot.TrimEnd('\')
foreach ($f in 'trscreen.exe', 'trscreen-player.exe') { if (-not (Test-Path -LiteralPath "$new\$f")) { throw "$f is missing beside this script" } }
if ((Get-Item -LiteralPath $new).FullName -eq (Get-Item $dir -ea 0).FullName) { throw 'run this from the folder with the new version, not from the installed one' }
New-Item $dir -ItemType Directory -Force | Out-Null
if (Test-Path $old) { 'The last install was interrupted. Putting the version from before back first.'; Restore-Before }

# ffmpeg reads videos. TRCC has one: keep a copy, so that TRCC can be uninstalled one day.
if (-not (Test-Path "$dir\ffmpeg.exe") -and (Test-Path "$trcc\ffmpeg.exe")) { Copy-Item "$trcc\ffmpeg.exe" $dir }

$done = $false
try {
    Stop-Player
    New-Item $data -ItemType Directory -Force | Out-Null

    if (Test-Path $half) { Remove-Item $half -Recurse -Force }
    New-Item $half -ItemType Directory | Out-Null
    foreach ($f in $files) { if (Test-Path "$dir\$f") { Copy-Item "$dir\$f" $half } }
    if (Test-Path $link) { Copy-Item $link "$half\start.lnk" }
    if (Get-ScheduledTask TRscreen -ea 0) { Export-ScheduledTask TRscreen -ea Stop | Set-Content "$half\task.xml" -Encoding Unicode }
    if (Get-ScheduledTask $starter -ea 0 | Where-Object State -ne 'Disabled') { 'on' | Set-Content "$half\trcc.txt" }
    Rename-Item $half before

    if (Test-Path "$dir\trscreen.log") { Remove-Item "$dir\trscreen.log" -Force }
    # You allowed this download already; without its mark, Windows does not ask again each time it is opened.
    foreach ($f in $files) { Copy-Item -LiteralPath "$new\$f" $dir -Force; Unblock-File "$dir\$f" }

    if (Get-ScheduledTask $starter -ea 0) { Stop-ScheduledTask $starter -ea 0; Disable-ScheduledTask $starter -ea Stop | Out-Null }
    Get-Process TRCC, USBLCD, USBLCDNEW -ea 0 | Stop-Process -Force -ea 0
    $me = [Security.Principal.WindowsIdentity]::GetCurrent().Name
    $act = New-ScheduledTaskAction -Execute "$dir\trscreen-player.exe" -Argument "`"$data\current.reel`" `"$dir\trscreen.log`""
    $who = New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive -RunLevel Highest
    $set = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
    Register-ScheduledTask TRscreen -Action $act -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $me) -Principal $who -Settings $set -Force -ea Stop | Out-Null
    $s = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    $s.TargetPath = "$dir\trscreen.exe"; $s.WorkingDirectory = $dir; $s.Description = 'Put videos, GIFs and pictures on the cooler'; $s.Save()

    Start-ScheduledTask TRscreen -ea Stop
    if (Test-Path "$data\current.reel") {
        'Waiting for the cooler, up to 25 seconds.'
        $wait = (Get-Date).AddSeconds(25); $log = ''
        while ((Get-Date) -lt $wait -and $log -notmatch 'playing on') { Start-Sleep 1; $log = "$(Get-Content "$dir\trscreen.log" -Raw -ea 0)" }
        $log
        if ($log -notmatch 'playing on') { throw 'the new player did not reach the cooler' }
    }
    $done = $true
} finally {
    # Also runs on Ctrl+C.
    if (-not $done) {
        if (Test-Path $old) { Restore-Before } elseif (Get-ScheduledTask TRscreen -ea 0) { Start-ScheduledTask TRscreen -ea Stop }
        Write-Warning 'Not installed; everything is as it was before.'
    }
}
Remove-Before
if (-not (Test-Path "$dir\ffmpeg.exe") -and -not (Get-Command ffmpeg -ea 0)) { 'For videos, also install ffmpeg: winget install Gyan.FFmpeg    (GIFs and pictures work without it)' }
'Installed. Open TRscreen is in the Start menu.'
