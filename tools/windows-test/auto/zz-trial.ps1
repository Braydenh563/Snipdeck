# TRIAL BRANCH ONLY, never merged: before step 9, tries the ways of sending the keys (see trial_send in the app).
$script:TrialHeld = ${function:Invoke-RcTriggerHeld}
function Invoke-RcTriggerHeld($Ctx) {
    Assert-RcApp $Ctx
    $how = 'C:\Users\Public\trial-keys.txt'
    $out = Join-Path $Ctx.RepoRoot 'spikes-results\trial-keys.txt'
    $null = Set-RcPanel $Ctx $false
    $np = Open-S1Notepad $Ctx
    $lines = @("front windows of Notepad: $(@(Get-Process Notepad -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Path) '$($_.MainWindowTitle)'" }) -join '; ')")
    $bad = $false
    foreach ($way in 'plain', 'before 100', 'before 300', 'split 30', 'split 100', 'ctrl 30', 'vup 30', 'up 30', 'plain') {
        [IO.File]::WriteAllText($how, $way)
        $seen = @{}
        $times = if ($way -eq 'plain') { 30 } else { 15 }
        for ($i = 0; $i -lt $times; $i++) {
            $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
            $r = Invoke-RcTypeTrigger $Ctx 'word '
            $seen["$($r.Text)"] = 1 + [int]$seen["$($r.Text)"]
        }
        $lines += '{0,-12} {1}' -f $way, (($seen.GetEnumerator() | ForEach-Object { "$($_.Value)x '$($_.Key)'" }) -join '  ')
        if ($seen.Count -ne 1) { $bad = $true }
        if (-not $bad) { break }
    }
    Remove-Item $how
    [IO.File]::WriteAllLines($out, $lines + @('') + @(Get-Content 'C:\Users\Public\trial-keys-log.txt' -ErrorAction SilentlyContinue))
    $lines | ForEach-Object { Write-Host "  [trial] $_" }
    return (& $script:TrialHeld $Ctx)
}
