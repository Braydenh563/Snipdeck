# TRIAL BRANCH ONLY, never merged: before step 9, types a trigger 80 times.
$script:TrialHeld = ${function:Invoke-RcTriggerHeld}
function Invoke-RcTriggerHeld($Ctx) {
    Assert-RcApp $Ctx
    $out = Join-Path $Ctx.RepoRoot 'spikes-results\trial-keys.txt'
    $null = Set-RcPanel $Ctx $false
    $np = Open-S1Notepad $Ctx
    $lines = @("front windows of Notepad: $(@(Get-Process Notepad -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Path) '$($_.MainWindowTitle)'" }) -join '; ')")
    # The app as it ships. 'polled' reads Notepad all the time, as the check does; the other leaves it alone.
    foreach ($way in 'app polled', 'app') {
        $seen = @{}
        for ($i = 0; $i -lt 40; $i++) {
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
    $lines | ForEach-Object { Write-Host "  [trial] $_" }
    return (& $script:TrialHeld $Ctx)
}
