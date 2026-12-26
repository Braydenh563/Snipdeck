# Trial only: runs the 1.0 check without a person. The wizard and its automatic steps are used unchanged; only what
# asks a person is answered here: Enter where Enter is the default, "skip" on a step that needs a person or was not sure.
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
$out = Join-Path $root 'trial-out'
$null = New-Item -ItemType Directory -Force -Path (Join-Path $out 'screens')
# Every second for the first 25 minutes: is the machine itself standing still?
$perf = Join-Path $out 'perf.csv'
Start-Process typeperf.exe -WindowStyle Hidden -RedirectStandardOutput $perf -ArgumentList '"\Memory\Pages Input/sec" "\Memory\Available MBytes" "\PhysicalDisk(_Total)\Avg. Disk sec/Transfer" "\PhysicalDisk(_Total)\Current Disk Queue Length" "\Processor(_Total)\% Processor Time" -si 1 -sc 1500'
$os = Get-CimInstance Win32_OperatingSystem
"Windows: $($os.Caption) $($os.Version) $($os.OSArchitecture), session $((Get-Process -Id $PID).SessionId)"

try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "resolution not changed: $($_.Exception.Message)" }
Add-Type -AssemblyName System.Windows.Forms
"Screen: $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds)"
# Edge's first-start pages would cover the test page.
$edge = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge'
$null = New-Item -Path $edge -Force
Set-ItemProperty $edge HideFirstRunExperience 1 -Type DWord
Get-Process ServerManager -ErrorAction SilentlyContinue | Stop-Process -Force
# Windows 11 greets a new user with a full-screen privacy page that keeps the front. No setting is chosen: it is closed.
$oobe = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE'
$null = New-Item -Path $oobe -Force
Set-ItemProperty $oobe DisablePrivacyExperience 1 -Type DWord
$quiet = 0
for ($i = 0; $i -lt 30 -and $quiet -lt 5; $i++) {
    $page = @(Get-Process WWAHost, CloudExperienceHostBroker, UserOOBEBroker -ErrorAction SilentlyContinue)
    if ($page.Count) { "closing Windows' first-start page: $($page.Name -join ', ')"; $page | Stop-Process -Force -ErrorAction SilentlyContinue; $quiet = 0 } else { $quiet++ }
    Start-Sleep -Seconds 1
}
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { 'starting the desktop'; Start-Process explorer.exe; Start-Sleep -Seconds 8 }
"Windows with a title: $((Get-Process | Where-Object MainWindowTitle | ForEach-Object { "$($_.Name) '$($_.MainWindowTitle)'" }) -join '; ')"
# On these machines Terminal looks for Linux with every start, and Windows' wsl.exe then opens a window of its own over it.
$term = Join-Path $env:LOCALAPPDATA 'Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState'
if (Test-Path $term) {
    $file = Join-Path $term 'settings.json'
    if (Test-Path $file) { "Terminal's settings are left as they are: $((Get-Item $file).Length) bytes" }
    else { [IO.File]::WriteAllText($file, '{"disabledProfileSources":["Windows.Terminal.Wsl"],"profiles":{"defaults":{"closeOnExit":"always"},"list":[]}}'); "Terminal does not look for Linux" }
}
"wsl.exe runs for: $(@(Get-CimInstance Win32_Process -Filter "Name='wsl.exe'" | ForEach-Object { $q = $_.ParentProcessId; "$($_.CommandLine) <- $((Get-Process -Id $q -ErrorAction SilentlyContinue).Name)" }) -join '; ')"
# Something on the Windows 11 machine asks to install Linux every 30 seconds, in a window that takes the keyboard.
$wsl = "$env:SystemRoot\System32\wsl.exe"
if (Test-Path $wsl) {
    $null = & takeown.exe /f $wsl; $null = & icacls.exe $wsl /grant '*S-1-5-32-544:F'
    try { Rename-Item $wsl 'wsl.trial-off' -ErrorAction Stop; 'wsl.exe is out of the way' } catch { "wsl.exe stays: $($_.Exception.Message)" }
}
(New-Object -ComObject Shell.Application).MinimizeAll()
# An open Start menu, Windows Search or Windows' own Settings would take the first clicks and keys.
Get-Process SystemSettings, wsl -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$keys = New-Object -ComObject WScript.Shell
for ($i = 0; $i -lt 2; $i++) { $keys.SendKeys('{ESC}'); Start-Sleep -Milliseconds 500 }
Start-Sleep -Seconds 3

$src = [IO.File]::ReadAllText((Join-Path $root 'tools\windows-test\run-tests.ps1'))
$mark = 'try { $script:CtrlCWas = [Console]::TreatControlCAsInput'
$at = $src.IndexOf($mark)
if ($at -lt 0) { throw 'the main part of the wizard was not found' }
$at = $src.LastIndexOf("try {", $at - 1)
$answers = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'answers.ps1')) + "`r`n" + [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'people.ps1'))
$copy = Join-Path $root 'tools\windows-test\run-tests.trial.ps1'
[IO.File]::WriteAllText($copy, $src.Substring(0, $at) + $answers + "`r`n" + $src.Substring($at), (New-Object Text.UTF8Encoding $true))

$ps = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
$log = Join-Path $out 'wizard.txt'
$rec = Start-Process $ps -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSScriptRoot\record.ps1`"", '-Dir', "`"$out\screens`"")
$cmd = "Start-Transcript -LiteralPath '$log' | Out-Null; & '$copy' -Mode release -Auto -SkipPrereqs; Stop-Transcript | Out-Null"
$p = Start-Process $ps -PassThru -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', "`"$cmd`"")
$null = $p.Handle
$ended = $p.WaitForExit(60 * 60 * 1000)
if (-not $ended) { 'the wizard did not end in 60 minutes'; Stop-Process -Id $p.Id -Force }
Stop-Process -Id $rec.Id -Force -ErrorAction SilentlyContinue
if (Test-Path $log) { Get-Content -LiteralPath $log -Encoding UTF8 }

$state = Join-Path $root 'spikes-results\current\state.json'
if (-not (Test-Path $state)) { throw 'the wizard left no results' }
$r = (Get-Content -Raw -LiteralPath $state | ConvertFrom-Json).results
"`n==== RESULTS ===="
foreach ($k in $r.PSObject.Properties) { '{0} | {1} | {2}' -f $k.Name, $k.Value.status, $k.Value.note }
