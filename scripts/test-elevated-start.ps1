# End-to-end check of the administrator start at sign-in, on CI only: installs
# the app, lets it register its task, checks it, uninstalls, checks it is gone.
# It changes Program Files and Task Scheduler, so it refuses to run elsewhere.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This test installs the app and a scheduled task; it only runs on CI.' }

$root = Split-Path -Parent $PSScriptRoot
$work = Join-Path $env:RUNNER_TEMP 'elevated-start'
New-Item -ItemType Directory -Force $work | Out-Null
$setup = Join-Path $work 'setup.exe'
& makensis /V2 /DVERSION=0.0.1 "/DSOURCE_EXE=$root\target\debug\windows-all-in-one-utility.exe" `
  "/DUPDATER_EXE=$root\target\debug\utility-updater.exe" "/DWIDGETS_EXE=$root\vendor\smooth\target\release\smooth.exe" `
  "/DUNINSTALLER_EXE=$root\target\debug\utility-uninstaller.exe" "/DROOT=$root" "/DOUT_FILE=$setup" "$root\scripts\installer.nsi"
if ($LASTEXITCODE -ne 0) { throw "makensis failed with $LASTEXITCODE" }

$home_ = Join-Path $env:LOCALAPPDATA 'Programs\Puffy'
$safe = Join-Path $env:ProgramFiles 'Puffy'
$marker = Join-Path $safe "$env:USERNAME.task.xml"
$task = "\Puffy\$env:USERNAME"
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function Assert($condition, $what) {
  if (-not $condition) { throw "FAILED: $what" }
  Write-Host "ok: $what"
}
function Wait-Until([scriptblock]$check, $seconds = 40) {
  for ($i = 0; $i -lt $seconds * 2; $i++) { if (& $check) { return $true }; Start-Sleep -Milliseconds 500 }
  return $false
}

Start-Process $setup '/S' -Wait
Assert (Test-Path "$home_\windows-all-in-one-utility.exe") 'the app is installed'
Assert (Test-Path "$home_\utility-widgets.exe") 'the widgets are installed'

# Widgets on screen survive a second setup: the old file makes room for the new.
$widgets = Start-Process "$home_\utility-widgets.exe" '--try' -PassThru
Start-Sleep -Seconds 3
Assert (-not $widgets.HasExited) 'the widgets run'
Start-Process $setup '/S' -Wait
Assert (-not $widgets.HasExited) 'an update leaves running widgets alone'
Assert (Test-Path "$home_\utility-widgets.exe") 'an update brings the new widgets'

# Both settings on, and the Run key as the installer writes it.
$config = Join-Path $env:APPDATA 'com.rafatahmed210907.windowsallinoneutility'
New-Item -ItemType Directory -Force $config | Out-Null
[IO.File]::WriteAllText("$config\settings.json", '{"startWithWindows":true,"alwaysStartAsAdmin":true}')
New-Item -Force $runKey -ErrorAction SilentlyContinue | Out-Null
Set-ItemProperty $runKey Puffy "`"$home_\windows-all-in-one-utility.exe`" --autostart"

$app = Start-Process "$home_\windows-all-in-one-utility.exe" -PassThru
Assert (Wait-Until { Test-Path $marker }) 'an elevated start registers the task'
Assert (Wait-Until { -not (Get-ItemProperty $runKey).Puffy }) 'the Run key entry is replaced'
$info = Get-ScheduledTask -TaskPath '\Puffy\' -TaskName $env:USERNAME
Assert ($info.Principal.RunLevel -eq 'Highest') 'the task runs with highest privileges'
Assert ($info.Actions[0].Execute -eq "$safe\windows-all-in-one-utility.exe") 'the task runs the protected copy'
$writers = (Get-Acl "$safe\windows-all-in-one-utility.exe").Access | Where-Object {
  $_.AccessControlType -eq 'Allow' -and ($_.FileSystemRights -band [Security.AccessControl.FileSystemRights]::WriteData) }
$writers | ForEach-Object { Write-Host "  can write: $($_.IdentityReference)" }
Assert (-not ($writers | Where-Object { $_.IdentityReference -match 'Users|Everyone|Authenticated' })) 'standard users cannot change the copy'
Stop-Process -Id $app.Id -Force

# _?= keeps the uninstaller in this process, so -Wait really waits.
Start-Process "$home_\uninstall.exe" "/S _?=$home_" -Wait
Assert (-not (Test-Path $marker)) 'uninstalling removes the task file'
Assert (-not (Get-ScheduledTask -TaskPath '\Puffy\' -ErrorAction SilentlyContinue)) 'uninstalling removes the task'
Assert (-not (Test-Path $safe)) 'uninstalling removes the protected copy'
Assert (-not (Test-Path "$home_\windows-all-in-one-utility.exe")) 'uninstalling removes the app'
Assert (-not (Get-Process utility-widgets* -ErrorAction SilentlyContinue)) 'uninstalling ends the widgets'
Assert (-not (Test-Path "$home_\utility-widgets.exe")) 'uninstalling removes the widgets'
