# Installs Open TRscreen on a real Windows without a cooler, uses it, and removes it again. For GitHub's machines only.
param([string]$from)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'this changes the computer; it is only for the automated tests' }
$dir = "$env:ProgramFiles\TRscreen"; $data = "$env:LOCALAPPDATA\TRscreen"
$link = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Open TRscreen.lnk"
function Check($what, $ok) { if (-not $ok) { throw "BAD: $what" }; "ok: $what" }
function Wait-For($what, [scriptblock]$done) { $end = (Get-Date).AddSeconds(60); while (-not (& $done)) { if ((Get-Date) -gt $end) { throw "BAD: $what" }; Start-Sleep 1 }; "ok: $what" }

# As if downloaded with a browser.
$programs = 'trscreen.exe', 'trscreen-player.exe', 'install.ps1'
$programs | % { Set-Content "$from\$_" -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3" }
# The way people do it: a double click.
Start-Process "$from\Install Open TRscreen.cmd"
Wait-For 'the double-click installer finishes' { (Get-ScheduledTask TRscreen -ea 0) -and (Test-Path $link) -and -not (Test-Path "$dir\before") }
Check 'all files are in' (-not ('trscreen.exe', 'trscreen-player.exe', 'install.ps1' | ? { (Get-FileHash "$dir\$_").Hash -ne (Get-FileHash "$from\$_").Hash }))
Check 'Windows will not ask again' (-not ($programs | ? { Get-Item "$dir\$_" -Stream Zone.Identifier -ea 0 }))
$task = Get-ScheduledTask TRscreen
Check 'the task starts the player as administrator' ($task.Principal.RunLevel -eq 'Highest' -and $task.Actions[0].Execute -eq "$dir\trscreen-player.exe")
Wait-For 'the player runs' { Get-Process trscreen-player -ea 0 }

Add-Type -AssemblyName System.Drawing
$picture = "$env:TEMP\a picture.png"; $b = New-Object Drawing.Bitmap 640, 480; [Drawing.Graphics]::FromImage($b).Clear('SteelBlue'); $b.Save($picture)
$p = Start-Process "$dir\trscreen.exe" -ArgumentList '--send', "`"$picture`"" -Wait -PassThru
Check 'a picture is prepared for the cooler' ($p.ExitCode -eq 0 -and (Test-Path "$data\current.reel"))
$p = Start-Process "$dir\trscreen-player.exe" -ArgumentList '--check', "`"$data\current.reel`"" -Wait -PassThru
Check 'the player accepts it' ($p.ExitCode -eq 0)
Start-Sleep 3
Check 'the player still runs without a cooler' (Get-Process trscreen-player -ea 0)

# Without a cooler, an update must notice that and put everything back.
cmd /c "powershell -NoProfile -ExecutionPolicy Bypass -File `"$from\install.ps1`" > `"$env:TEMP\update.txt`" 2>&1"
$failed = $LASTEXITCODE; $said = Get-Content "$env:TEMP\update.txt" -Raw; $said
Check 'an update without a cooler goes back' ($failed -ne 0 -and ($said -replace '\s') -match 'didnotreach' -and (Get-ScheduledTask TRscreen).State -eq 'Running' -and -not (Test-Path "$dir\before"))

powershell -NoProfile -ExecutionPolicy Bypass -File "$dir\install.ps1" -Undo
Check 'it is removed' (-not (Test-Path $dir) -and -not (Test-Path $link) -and -not (Get-ScheduledTask TRscreen -ea 0) -and -not (Get-Process trscreen-player -ea 0))
Check 'the looks are kept' (Test-Path "$data\Looks")
