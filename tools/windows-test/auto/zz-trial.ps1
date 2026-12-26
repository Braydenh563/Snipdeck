# TRIAL BRANCH ONLY, never merged: before step 9, tries the ways of sending the keys (see trial_send in the app).
$script:TrialHeld = ${function:Invoke-RcTriggerHeld}
function Invoke-RcTriggerHeld($Ctx) {
    Assert-RcApp $Ctx
    $how = 'C:\Users\Public\trial-keys.txt'
    $out = Join-Path $Ctx.RepoRoot 'spikes-results\trial-keys.txt'
    $null = Set-RcPanel $Ctx $false
    $np = Open-S1Notepad $Ctx
    $lines = @("front windows of Notepad: $(@(Get-Process Notepad -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Path) '$($_.MainWindowTitle)'" }) -join '; ')")
    # Five numbers: see trial_send. 'polled' reads Notepad all the time, as the check does; the others leave it alone.
    foreach ($way in '0 0 0 0 0 polled', '0 0 0 0 0', '0 0 0 0 1', '0 10 0 0 0', '0 0 150 0 0', '0 10 100 0 0', '0 10 100 10 0', '0 10 100 10 1', '0 30 150 30 1', '0 0 0 0 0') {
        [IO.File]::WriteAllText($how, $way.Replace(' polled', ''))
        $seen = @{}
        for ($i = 0; $i -lt 20; $i++) {
            $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
            if ($way -like '*polled') { $np = Open-S1Notepad $Ctx; $first = "$((Invoke-RcTypeTrigger $Ctx 'word ').Text)" }
            else { $np = Enter-RcNotepad $Ctx 'word '; Send-AutoTyped $script:RcTrigger; Wait-Auto 2500; $first = "$(Read-RcNotepad $np)" }
            Wait-Auto 1500
            $last = "$(Read-RcNotepad $np)"
            $k = if ($first -ceq $last) { "'$last'" } else { "'$first' then '$last'" }
            $seen[$k] = 1 + [int]$seen[$k]
        }
        $lines += '{0,-18} {1}' -f $way, (($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')
        [IO.File]::WriteAllLines($out, $lines)
    }
    Remove-Item $how
    [IO.File]::WriteAllLines($out, $lines + @('') + @(Get-Content 'C:\Users\Public\trial-keys-log.txt' -ErrorAction SilentlyContinue))
    $lines | ForEach-Object { Write-Host "  [trial] $_" }
    return (& $script:TrialHeld $Ctx)
}
