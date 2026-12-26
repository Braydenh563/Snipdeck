# ---- trial only: answers in place of a person (see tools/windows-trial/drive.ps1)
function Read-Choice([string]$Prompt, [string]$Keys, [string]$EnterKey = '') {
    $a = $EnterKey
    if (-not $a -and $Keys.StartsWith('pfs')) { $a = Get-TrialPersonAnswer $spike $t }
    if (-not $a) { if ($Keys.Contains('s')) { $a = 's' } else { $a = $Keys.Substring(0, 1) } }
    Write-Host "$Prompt [trial answers: $a]"
    return $a
}
function Read-Host([string]$Prompt) { Write-Host "$Prompt [trial: empty]"; return '' }
function Pause-Enter([string]$Text = '') { Write-Host "$Text [trial goes on]" }
function Build-Spike($SpikeDef, [int]$N = 1, [int]$Of = 1) {
    $exe = Join-Path $RepoRoot 'target\release\snipdeck-app.exe'
    Write-Host "  Built before this step: $exe"
    return (Test-Path -LiteralPath $exe)
}
# The Explorer entry (step 22) is looked for in the real right-click menu of the file.
function Test-TrialExplorerEntry([string]$File) {
    $w = $null
    for ($i = 0; $i -lt 20 -and -not $w; $i++) { Start-Sleep -Milliseconds 500; $w = @(Get-AutoWindows -ClassName 'CabinetWClass')[0] }
    if (-not $w) { Write-Host '  no Explorer window'; return $false }
    $null = Set-AutoForeground $w.Hwnd
    Start-Sleep -Seconds 3
    # Right-click the file itself: with nothing chosen in the list, the menu would be the folder's.
    $base = [IO.Path]::GetFileNameWithoutExtension($File)
    $row = $null
    for ($i = 0; $i -lt 8 -and -not $row; $i++) {
        $row = @(Get-AutoUiaElements $w.Hwnd 800 | Where-Object { $_.Type -eq 'ListItem' -and $_.Rect -and $_.Name -like "$base*" })[0]
        if (-not $row) { Start-Sleep -Milliseconds 500 }
    }
    if (-not $row) { Write-Host "  no row for $base in the folder"; Close-AutoWindow $w.Hwnd; return $false }
    Invoke-AutoRightClick ($row.Rect.L + 40) ([int](($row.Rect.T + $row.Rect.B) / 2))
    Start-Sleep -Seconds 3
    # Server and Windows 10 have only the full menu: a right-click that opened nothing is made again.
    if ([Environment]::OSVersion.Version.Build -lt 22000 -and -not @(Get-AutoWindows -ClassName '#32768').Count) {
        Write-Host '  no menu came: right-click again'
        $null = Set-AutoForeground $w.Hwnd; Start-Sleep -Seconds 2
        Invoke-AutoRightClick ($row.Rect.L + 40) ([int](($row.Rect.T + $row.Rect.B) / 2))
        Start-Sleep -Seconds 4
    }
    if (-not @(Get-AutoWindows -ClassName '#32768').Count) {
        # Windows 11 shows its short menu first; its "Show more options" opens the full one.
        Write-Host '  the short menu is open: Show more options'
        $more = $null
        foreach ($x in @(Get-AutoWindows)) {
            if ($more -or $x.Class -like 'CASCADIA*' -or $x.Class -like 'Chrome*') { continue }
            $more = @(Get-AutoUiaElements $x.Hwnd 300 | Where-Object { $_.Name -eq 'Show more options' -and $_.Rect })[0]
        }
        if ($more) {
            $null = Invoke-AutoClick ([int](($more.Rect.L + $more.Rect.R) / 2)) ([int](($more.Rect.T + $more.Rect.B) / 2))
        } else { Write-Host '  not found by name: its key W'; Send-AutoKeys @('W') }
        Start-Sleep -Seconds 3
    }
    $found = $false
    foreach ($m in @(Get-AutoWindows -ClassName '#32768')) {
        $names = @([Trial]::MenuWords($m.Hwnd))
        Write-Host "  the menu: $($names -join ' | ')"
        if (@($names | Where-Object { $_ -like '*Save contents to Snipdeck*' }).Count) { $found = $true }
    }
    Start-Sleep -Seconds 3
    Send-AutoKeys @('Esc')
    Close-AutoWindow $w.Hwnd
    return $found
}
# What only a person can judge is never confirmed here: the step then counts as "not sure".
function Ask-YesNo([string]$Question, [bool]$Default = $true) {
    if ($Question -match 'the file (rc-explorer-\d+\.txt)\. Right-click it') {
        $yes = Test-TrialExplorerEntry $Matches[1]
        Write-Host "  $Question [trial looked in the menu: $yes]"
        return $yes
    }
    $yes = $Default -and ($Question -ne 'Is that right?')
    Write-Host "  $Question [trial answers: $(if ($yes) { 'yes' } else { 'no' })]"
    return $yes
}
