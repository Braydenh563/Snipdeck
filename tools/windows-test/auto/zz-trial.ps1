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

# Before step 6: the step itself 20 times over, and a typed trigger into Command Prompt 20 times.
$script:TrialTerminal = ${function:Invoke-RcTerminal}
function Invoke-RcTerminal($Ctx) {
    $good = 0; $n = 20; $last = $null; $why = @()
    for ($i = 0; $i -lt $n; $i++) {
        $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
        try {
            $r = & $script:TrialTerminal $Ctx
            if ($r.status -eq 'pass') { $good++ } else { $why += $r.evidence }
            if (-not $last -or $r.status -ne 'pass') { $last = $r }
        } catch { $why += "$_" }
    }
    Write-Host "  [trial] paste into Command Prompt: $good of $n right. $(($why | Group-Object | ForEach-Object { "$($_.Count)x $($_.Name)" }) -join '; ')"
    $seen = @{}
    for ($i = 0; $i -lt $n; $i++) {
        $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
        try {
            $dir = Split-Path -Parent (New-AutoScratchFile $Ctx 'trial-term')
            $made = Join-Path $dir "trial-term-$i.out"
            Remove-Item $made -ErrorAction SilentlyContinue
            $p = Start-AutoProcess 'cmd.exe' @("/v:on /k title snipdeck-trial-$i&set /p x=&echo [!x!]>`"$made`"&exit")
            $w = Wait-AutoWindow -TitleLike "*snipdeck-trial-$i*" -TimeoutMs 10000
            if (-not $w) { throw 'no window' }
            Wait-Auto 700
            $null = Set-AutoForeground $w.Hwnd
            if (-not (Wait-AutoForeground $w.Hwnd 2000)) { throw 'not in front' }
            Send-AutoTyped "word $($script:RcTrigger)"
            Wait-Auto 1800
            Send-AutoKeys @('Enter')
            Wait-Auto 700
            $k = if (Test-Path $made) { "$(Get-Content $made -Raw)".Trim() } else { 'nothing' }
        } catch { $k = "$_" }
        $seen[$k] = 1 + [int]$seen[$k]
    }
    Write-Host "  [trial] trigger in Command Prompt: $(($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')"
    return $last
}
