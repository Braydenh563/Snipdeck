<#
  Checks of the automation layer that need a real Windows, run by crates/snipdeck-platform/tests/windows_test_wizard.rs
  (so CI runs them on Windows PowerShell 5.1). No mouse, no keyboard, no clipboard, and no entry of a real Snipdeck:
  the registry part works on a key of its own. Ends with code 1 and one line for each problem.
#>
$ErrorActionPreference = 'Stop'
$auto = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$Here = Split-Path -Parent $auto
. (Join-Path $auto 'lib.ps1')
. (Join-Path $auto 'primitives.ps1')
$script:Bad = 0
function Expect([bool]$Cond, [string]$What) { if (-not $Cond) { $script:Bad++; Write-Host "PROBLEM: $What" } }

$dir = Join-Path ([IO.Path]::GetTempPath()) ('snipdeck-wizard-test-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $dir
$root = 'Software\SnipdeckWizardTest-' + [Guid]::NewGuid().ToString('N')
$cu = [Microsoft.Win32.Registry]::CurrentUser
try {
    $init = Initialize-AutoPrimitives $dir
    Expect $init.Ok "the Windows helpers do not load: $($init.Reason)"
    Expect ([SnipAuto.Native]::KeyFor([char]'a', 0) -ge 0) 'no key for the letter a'

    # ---- the owner's own entries: every kind comes back as it was, and what was not there goes
    $script:AutoOwnValues = @(@{ Key = "$root\Run"; Name = 'Snipdeck' }, @{ Key = "$root\Approved"; Name = 'Snipdeck' }, @{ Key = "$root\App"; Name = 'DataDirs' }, @{ Key = "$root\None"; Name = 'Snipdeck' })
    $script:AutoOwnTrees = @("$root\Classes\*\shell\Snipdeck.SaveFile", "$root\Classes\*\shell\Snipdeck.SavePath")
    $k = $cu.CreateSubKey("$root\Run"); $k.SetValue('Snipdeck', '"C:\Mine\snipdeck.exe" --autostart'); $k.SetValue('Other', 'stays'); $k.Close()
    $k = $cu.CreateSubKey("$root\Approved"); $k.SetValue('Snipdeck', [byte[]](2, 0, 0, 7), 'Binary'); $k.Close()
    $k = $cu.CreateSubKey("$root\App"); $k.SetValue('DataDirs', [string[]]('C:\One', 'D:\Two'), 'MultiString'); $k.Close()
    $k = $cu.CreateSubKey("$root\Classes\*\shell\Snipdeck.SaveFile"); $k.SetValue('MUIVerb', 'Save'); $k.SetValue('Icon', '%SystemRoot%\x.ico', 'ExpandString'); $k.Close()
    $k = $cu.CreateSubKey("$root\Classes\*\shell\Snipdeck.SaveFile\command"); $k.SetValue('', '"C:\Mine\snipdeck.exe" --save-files "%1"'); $k.Close()

    $read = {
        $all = @()
        foreach ($v in $script:AutoOwnValues) { $e = Read-AutoRegValue $v.Key $v.Name; if ($e) { $all += "$($e.Key)|$($e.Name)|$($e.Kind)|$($e.Data -join ',')" } }
        foreach ($t in $script:AutoOwnTrees) { foreach ($e in @(Read-AutoRegTree $t)) { if ($e) { $all += "$($e.Key)|$($e.Name)|$($e.Kind)|$($e.Data -join ',')" } } }
        ($all | Sort-Object) -join "`n"
    }
    $before = & $read
    Expect (@($before -split "`n").Count -eq 8) "expected 8 entries, read: $before"
    Save-AutoOwnEntries $dir
    Clear-AutoOwnEntries
    Expect ((& $read) -eq '') 'Clear-AutoOwnEntries leaves entries'
    Expect ((Get-AutoRunEntry) -eq '' -and (Get-AutoExplorerCommand) -eq '') 'an entry is read where there is none'
    # What a test copy would write: over an own value, in an own tree, and where the owner had nothing.
    Write-AutoRegValue @{ Key = "$root\Run"; Name = 'Snipdeck'; Kind = 'String'; Data = @('test copy') }
    Write-AutoRegValue @{ Key = "$root\None"; Name = 'Snipdeck'; Kind = 'String'; Data = @('test copy') }
    Write-AutoRegValue @{ Key = "$root\Classes\*\shell\Snipdeck.SaveFile"; Name = 'New'; Kind = 'String'; Data = @('test copy') }
    Write-AutoRegValue @{ Key = "$root\Classes\*\shell\Snipdeck.SavePath\command"; Name = ''; Kind = 'String'; Data = @('test copy') }
    Expect ((Get-AutoRunEntry) -eq 'test copy') 'the start-up entry is not read'
    Expect (Restore-AutoOwnEntries -Keep) 'nothing was put back'
    Expect ((& $read) -eq $before) "not as it was: $(& $read)"
    Expect ((Get-AutoExplorerCommand) -eq '"C:\Mine\snipdeck.exe" --save-files "%1"') 'the command of the menu entry is not read'
    # A run that died: only the file is left, and the next start puts the entries back from it.
    Clear-AutoOwnEntries
    $script:AutoOwnFile = $null
    Expect (Restore-AutoOwnEntries $dir) 'the file of a run that died was not used'
    Expect ((& $read) -eq $before) "not as it was after a restart: $(& $read)"
    Expect (-not (Test-Path (Join-Path $dir 'own-entries-restore.json'))) 'the file is still there'
    $k = $cu.OpenSubKey("$root\Run"); Expect ($k.GetValue('Other') -eq 'stays') 'an entry of another program changed'; $k.Close()

    # ---- the assemblies and calls the steps use
    foreach ($a in 'UIAutomationClient', 'UIAutomationTypes') { try { Add-Type -AssemblyName $a } catch { Expect $false "$a does not load: $($_.Exception.Message)" } }
    $title = 'snipdeck-wizard-test-window'
    $w = $null
    try {
        $w = Start-AutoTextWindow $title
        Expect ([bool]$w) 'the text window does not open'
        if ($w) {
            $all = @(Get-AutoUiaElements $w.Hwnd)
            Expect (@($all | Where-Object { $_.Type -eq 'Edit' }).Count -eq 1) "the text box is not found among $($all.Count) elements: $(@($all | ForEach-Object { $_.Type }) -join ', ')"
        }
    } catch { Expect $false "a window cannot be read: $($_.Exception.Message)" }
    if ($w) {
        Close-AutoWindow $w.Hwnd
        for ($i = 0; $i -lt 50 -and @(Get-AutoWindows -TitleLike $title).Count; $i++) { Start-Sleep -Milliseconds 100 }
        Expect (@(Get-AutoWindows -TitleLike $title).Count -eq 0) 'the text window does not close'
    }

    # ---- a start with another LOCALAPPDATA: the program gets it, this process keeps its own
    $lib = Join-Path $dir 'Snipdeck'
    $null = New-Item -ItemType Directory -Path $lib
    [IO.File]::WriteAllText((Join-Path $lib 'snipdeck.db'), '')
    $own = $env:LOCALAPPDATA
    $out = Join-Path $dir 'seen.txt'
    Invoke-AutoCommandLine ('"' + $env:ComSpec + '" /c echo %LOCALAPPDATA%>"' + $out + '"') $lib
    for ($i = 0; $i -lt 100 -and -not (Test-Path -LiteralPath $out); $i++) { Start-Sleep -Milliseconds 100 }
    Start-Sleep -Milliseconds 300
    Expect ("$(Get-Content -LiteralPath $out -ErrorAction SilentlyContinue)".Trim() -eq [IO.Path]::GetFullPath($dir)) "LOCALAPPDATA was $(Get-Content -LiteralPath $out -ErrorAction SilentlyContinue)"
    Expect ($env:LOCALAPPDATA -eq $own) 'LOCALAPPDATA of the wizard changed'
    $refused = $false; try { Invoke-AutoCommandLine '"x.exe" y' $dir } catch { $refused = $true }
    Expect $refused 'a folder that is no test library was accepted'
} finally {
    $cu.DeleteSubKeyTree($root, $false)
    Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:Bad) { exit 1 }
Write-Host 'Windows checks OK.'
exit 0
