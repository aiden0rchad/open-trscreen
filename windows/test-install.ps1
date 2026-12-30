# Runs install.ps1 on any computer, with stand-ins for tasks, processes and the player: pwsh -NoProfile windows/test-install.ps1
param([string]$Interrupt)
$ErrorActionPreference = 'Stop'
$source = (Get-Content "$PSScriptRoot/install.ps1" -Raw) -replace '#Requires -RunAsAdministrator', '' -replace '\[Security.Principal.WindowsIdentity\]::GetCurrent\(\).Name', "'me'"
$global:bad = 0
function Check($what, $ok) { if ($ok) { "  ok   $what" } else { $global:bad++; "  BAD  $what" } }

# The world: tasks are a table, the player "runs" when its task was started.
function global:Get-ScheduledTask($n) { $global:tasks[$n] }
function global:Stop-ScheduledTask($n) { $global:tasks[$n].State = 'Ready'; $global:did += "stop $n" }
function global:Start-ScheduledTask($n) {
    if (-not $global:tasks[$n]) { return }
    $global:tasks[$n].State = 'Running'; $global:did += "start $n"
    if ($n -eq 'TRscreen' -and $global:tasks[$n].Xml -eq 'new' -and $global:panel) { Set-Content "$env:ProgramFiles/TRscreen/trscreen.log" '2026-12-25 22:00:00 playing on X' }
}
function global:Enable-ScheduledTask($n) { if ($global:tasks[$n]) { $global:tasks[$n].State = 'Ready' } }
function global:Disable-ScheduledTask($n) { $global:tasks[$n].State = 'Disabled' }
function global:Unregister-ScheduledTask($n, [switch]$Confirm) { $global:tasks.Remove($n) }
function global:Export-ScheduledTask($n) { $global:tasks[$n].Xml }
# In a module, like the real one: there it does not see the script's $ErrorActionPreference.
New-Module {
    function Register-ScheduledTask {
        [CmdletBinding()] param($n, $Xml, $Action, $Trigger, $Principal, $Settings, [switch]$Force)
        if ($global:refuse -and -not $Xml) { Write-Error 'No mapping between account names and security IDs was done.'; return }
        $global:tasks[$n] = [pscustomobject]@{ State = 'Ready'; Xml = $(if ($Xml) { $Xml.Trim() } else { 'new' }) }
    }
} | Import-Module -Global
function global:Unblock-File { }
function global:New-ScheduledTaskAction { }
function global:New-ScheduledTaskPrincipal { }
function global:New-ScheduledTaskSettingsSet { }
function global:New-ScheduledTaskTrigger { }
function global:New-Object($ComObject) {
    $shell = [pscustomobject]@{}
    $shell | Add-Member ScriptMethod CreateShortcut {
        param($path)
        $s = [pscustomobject]@{ TargetPath = ''; WorkingDirectory = ''; Description = ''; Path = $path }
        $s | Add-Member ScriptMethod Save { Set-Content $this.Path 'new link' } -PassThru
    } -PassThru
}
if (-not $Interrupt) {
    function global:Start-Sleep($s) { $global:later += $s }
    function global:Get-Date { [datetime]::Now.AddSeconds($global:later) }
}

function World([string]$name) {
    "$name"
    $global:root = "$([IO.Path]::GetTempPath())cs-install-$PID-$([guid]::NewGuid())"
    $env:ProgramFiles = "$root/Program Files"; $env:LOCALAPPDATA = "$root/Local"; $env:ProgramData = "$root/ProgramData"; $env:TEMP = "$root/Temp"
    $env:SystemDrive = $root
    $global:dir = "$env:ProgramFiles/TRscreen"; $global:data = "$env:LOCALAPPDATA/TRscreen"
    $global:start = "$env:ProgramData/Microsoft/Windows/Start Menu/Programs"
    New-Item $env:TEMP, $start, "$root/new", $env:ProgramFiles, $env:LOCALAPPDATA -ItemType Directory -Force | Out-Null
    'trscreen.exe', 'trscreen-player.exe' | % { Set-Content "$root/new/$_" 'new' }
    Set-Content "$root/new/install.ps1" $source
    $global:tasks = @{ TRCCAppStartup = [pscustomobject]@{ State = 'Running'; Xml = 'trcc' } }
    $global:did = @(); $global:refuse = $false; $global:panel = $true; $global:later = 0
}
# A working version from before, with a look of its own.
function Second {
    New-Item $dir, "$data/Looks/1" -ItemType Directory -Force | Out-Null
    'trscreen.exe', 'trscreen-player.exe', 'install.ps1' | % { Set-Content "$dir/$_" 'second' }
    Set-Content "$data/current.reel" 'reel'; Set-Content "$data/Looks/1/look.json" 'mine'; Set-Content "$start/Open TRscreen.lnk" 'second link'
    $tasks.TRCCAppStartup.State = 'Disabled'
    $tasks.TRscreen = [pscustomobject]@{ State = 'Running'; Xml = 'second' }
}
function Is-Second {
    $same = 'trscreen.exe', 'trscreen-player.exe', 'install.ps1' | ? { (Get-Content "$dir/$_" -ea 0) -ne 'second' }
    Check 'the version before is back, whole' (-not $same -and (Get-Content "$start/Open TRscreen.lnk") -eq 'second link' -and -not (Get-ChildItem $dir -Filter 'before*'))
    Check 'its task runs, TRCC stays off' ($tasks.TRscreen.Xml -eq 'second' -and $tasks.TRscreen.State -eq 'Running' -and $tasks.TRCCAppStartup.State -eq 'Disabled')
    Looks-Kept
}
function Looks-Kept { Check 'the looks are untouched' ((Get-Content "$data/Looks/1/look.json") -eq 'mine' -and (Get-Content "$data/current.reel") -eq 'reel') }
function Is-New {
    Check 'the new programs are in' ((Get-Content "$dir/trscreen.exe") -eq 'new' -and (Get-Content "$dir/trscreen-player.exe") -eq 'new')
    Check 'the task runs, TRCC is off' ($tasks.TRscreen.Xml -eq 'new' -and $tasks.TRscreen.State -eq 'Running' -and $tasks.TRCCAppStartup.State -eq 'Disabled')
    Check 'shortcut in, copy gone' ((Test-Path "$start/Open TRscreen.lnk") -and -not (Test-Path "$dir/before"))
}
function Install([switch]$From) {
    try { & "$(if ($From) { $dir } else { "$root/new" })/install.ps1" 3>$null | Out-Null; '' } catch { "$_" }
}

if ($Interrupt) {
    # Waits for a cooler that never answers until somebody presses Ctrl+C; see test-install.sh.
    World 'interrupted'; Second; $global:panel = $false
    Set-Content $Interrupt $root
    try { & "$root/new/install.ps1" | Out-Null } finally { Is-Second | Set-Content "$root/after" }
    return
}

World 'an upgrade'; Second
$e = Install; Check "no error $e" (-not $e); Is-New; Looks-Kept

World 'an upgrade, and the cooler does not answer'; Second; $global:panel = $false
Check 'says so' ((Install) -match 'did not reach'); Is-Second
Check 'and again' ((Install) -match 'did not reach'); Is-Second
$global:panel = $true
Check 'the next try works' (-not (Install)); Is-New; Looks-Kept

World 'an upgrade, and Windows refuses the task'; Second; $global:refuse = $true
Check 'says so' ((Install) -match 'No mapping'); Is-Second

World 'Windows refuses the task, with TRCC before'; $global:refuse = $true
Check 'says so' ((Install) -match 'No mapping')
Check 'TRCC runs again' ($tasks.TRCCAppStartup.State -eq 'Running' -and -not $tasks.TRscreen)

World 'started from the installed folder'; Install | Out-Null; $global:did = @(); Set-Content "$dir/install.ps1" $source
Check 'says so' ((Install -From) -match 'run this from')
Check 'nothing was touched' (-not $did)

World 'nothing there before, and the cooler does not answer'; $global:panel = $false
New-Item $data -ItemType Directory | Out-Null; Set-Content "$data/current.reel" 'old'
Check 'says so' ((Install) -match 'did not reach')
Check 'TRCC runs again' ($tasks.TRCCAppStartup.State -eq 'Running')
Check 'no task, shortcut or programs left' (-not $tasks.TRscreen -and -not (Test-Path "$start/Open TRscreen.lnk") -and -not (Get-ChildItem $dir))

World 'nothing there before'
$e = Install; Check "no error $e" (-not $e); Is-New

World 'an upgrade cut off in the middle, then two bad tries'
New-Item $data -ItemType Directory | Out-Null; Set-Content "$data/current.reel" 'reel'; Install | Out-Null
New-Item "$dir/before" -ItemType Directory | Out-Null
'trscreen.exe', 'trscreen-player.exe', 'install.ps1' | % { Set-Content "$dir/before/$_" 'second'; Set-Content "$dir/$_" 'broken' }
Set-Content "$dir/before/task.xml" 'second' -Encoding Unicode; Set-Content "$dir/before/start.lnk" 'link'
$tasks.TRscreen.Xml = 'broken'; Remove-Item "$dir/trscreen.log"; $global:panel = $false
foreach ($n in 'says so', 'and again') {
    Check $n ((Install) -match 'did not reach')
    Check 'the working version is back' ((Get-Content "$dir/trscreen.exe") -eq 'second' -and $tasks.TRscreen.Xml -eq 'second' -and $tasks.TRscreen.State -eq 'Running' -and -not (Test-Path "$dir/before"))
}

World 'an upgrade with rubbish from throwing away the last copy'
New-Item $data -ItemType Directory | Out-Null; Set-Content "$data/current.reel" 'reel'
Install | Out-Null; New-Item "$dir/before.part" -ItemType Directory | Out-Null; Set-Content "$dir/trscreen.exe" 'second'; $global:panel = $false
Remove-Item "$dir/trscreen.log"
Check 'says so' ((Install) -match 'did not reach')
Check 'the working version is back' ((Get-Content "$dir/trscreen.exe") -eq 'second' -and $tasks.TRscreen.State -eq 'Running' -and (Test-Path "$start/Open TRscreen.lnk"))
Check 'no copy left' (-not (Get-ChildItem $dir -Filter 'before*'))

World 'undo'
Install | Out-Null
$before = Get-Location
& "$root/new/install.ps1" -Undo | Out-Null; Set-Location $before
Check 'all gone, TRCC runs' (-not (Test-Path $dir) -and -not $tasks.TRscreen -and $tasks.TRCCAppStartup.State -eq 'Running' -and -not (Test-Path "$start/Open TRscreen.lnk"))
Check 'the looks are still there' (Test-Path $data)

if ($bad) { "$bad BAD"; exit 1 } else { 'INSTALLER OK' }
