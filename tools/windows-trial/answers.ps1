# ---- trial only: answers in place of a person (see tools/windows-trial/drive.ps1)
function Read-Choice([string]$Prompt, [string]$Keys, [string]$EnterKey = '') {
    $a = $EnterKey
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
# The Explorer entry (step 22) is looked for in the real right-click menu of the file: Shift+F10 opens the full one.
function Test-TrialExplorerEntry([string]$File) {
    $w = $null
    for ($i = 0; $i -lt 20 -and -not $w; $i++) { Start-Sleep -Milliseconds 500; $w = @(Get-AutoWindows -ClassName 'CabinetWClass')[0] }
    if (-not $w) { Write-Host '  no Explorer window'; return $false }
    $null = Set-AutoForeground $w.Hwnd
    Start-Sleep -Seconds 3
    $script:AutoVk['F10'] = 0x79
    Send-AutoKeys @('Shift+F10')
    Start-Sleep -Seconds 3
    if (-not @(Get-AutoWindows -ClassName '#32768').Count) {
        # Windows 11 shows its short menu first: W is its "Show more options".
        Write-Host '  the short menu is open: Show more options'
        Send-AutoKeys @('W')
        Start-Sleep -Seconds 3
    }
    $found = $false
    foreach ($m in @(Get-AutoWindows -ClassName '#32768')) {
        $names = @(Get-AutoUiaElements $m.Hwnd 200 | ForEach-Object { $_.Name })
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
