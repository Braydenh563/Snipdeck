# TRIAL BRANCH ONLY, never merged: before step 9, types a trigger 80 times.
# Without Snipdeck: does Notepad lose a Backspace when something reads its text at that moment?
Add-Type -TypeDefinition @"
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class TrialKeys {
    [StructLayout(LayoutKind.Sequential)] struct KI { public ushort vk; public ushort scan; public uint flags; public uint time; public IntPtr extra; public uint pad1; public uint pad2; }
    [StructLayout(LayoutKind.Explicit)] struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI ki; }
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, INPUT[] i, int size);
    [DllImport("user32.dll")] static extern uint MapVirtualKeyW(uint c, uint t);
    static void One(ushort vk, bool up) { SendInput(1, new INPUT[] { Ev(vk, up) }, Marshal.SizeOf(typeof(INPUT))); }
    // Ctrl+Alt+C, letting go of Alt first and of Ctrl gap ms later, as a hand does.
    public static void Capture(int gap) { One(0x11, false); Thread.Sleep(15); One(0x12, false); Thread.Sleep(15); One(0x43, false); Thread.Sleep(40); One(0x43, true); One(0x12, true); if (gap > 0) Thread.Sleep(gap); One(0x11, true); }
    static INPUT Ev(ushort vk, bool up) { INPUT i = new INPUT(); i.type = 1; i.ki.vk = vk; i.ki.scan = (ushort)MapVirtualKeyW(vk, 0); i.ki.flags = up ? 2u : 0u; return i; }
    // Thread.Sleep(5) really takes up to 15.6 ms.
    static void Exact(int ms) { Stopwatch w = Stopwatch.StartNew(); while (w.Elapsed.TotalMilliseconds < ms) Thread.SpinWait(50); }
    // count Backspaces after wait ms, gap ms apart (0: in one call). Returns events taken.
    public static uint Erase(int count, int wait, int gap) {
        Thread.Sleep(wait); uint ok = 0;
        if (gap == 0) { INPUT[] a = new INPUT[count * 2]; for (int i = 0; i < count; i++) { a[2 * i] = Ev(8, false); a[2 * i + 1] = Ev(8, true); } ok = SendInput((uint)a.Length, a, Marshal.SizeOf(typeof(INPUT))); }
        // gap 1000 + n: only the first one apart by n; 2000 + n: only the last one.
        else if (gap >= 1000) { int n = gap % 1000; int head = gap < 2000 ? 1 : count - 1; ok = Erase(head, 0, 0); Exact(n); ok += Erase(count - head, 0, 0); }
        else for (int i = 0; i < count; i++) { INPUT[] a = new INPUT[] { Ev(8, false), Ev(8, true) }; ok += SendInput(2, a, Marshal.SizeOf(typeof(INPUT))); Exact(gap); }
        return ok;
    }
}
"@
function Get-TrialErase($Ctx) {
    # name, wait before, gap between, code. Nothing reads Notepad until 900 ms after.
    foreach ($v in @('one call', 20, 0, ';qxyzw'), @('2 apart', 20, 2, ';qxyzw'), @('5 apart', 20, 5, ';qxyzw'), @('10 apart', 20, 10, ';qxyzw'), @('16 apart', 20, 16, ';qxyzw'), @('first 16 apart', 20, 1016, ';qxyzw'), @('last 16 apart', 20, 2016, ';qxyzw'), @('one call again', 20, 0, ';qxyzw')) {
        $seen = @{}
        for ($i = 0; $i -lt 40; $i++) {
            $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
            $np = Enter-RcNotepad $Ctx 'word '
            Send-AutoTyped $v[3]
            $took = [TrialKeys]::Erase($v[3].Length, $v[1], $v[2])
            Wait-Auto 900
            $k = "'$(Read-RcNotepad $np)'"; if ($took -ne 2 * $v[3].Length) { $k += " took $took" }
            $seen[$k] = 1 + [int]$seen[$k]
        }
        'erase only, {0,-20} {1}' -f $v[0], (($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')
    }
}
$script:TrialHeld = ${function:Invoke-RcTriggerHeld}
function Invoke-RcTriggerHeld($Ctx) {
    Assert-RcApp $Ctx
    $out = Join-Path $Ctx.RepoRoot 'spikes-results\trial-keys.txt'
    $null = Set-RcPanel $Ctx $false
    $np = Open-S1Notepad $Ctx
    $lines = @("front windows of Notepad: $(@(Get-Process Notepad -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Path) '$($_.MainWindowTitle)'" }) -join '; ')")
    # The app as it ships. 'polled' reads Notepad all the time, as the check does; the other leaves it alone.
    foreach ($way in , 'app') {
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
    try { $lines += @(Get-TrialErase $Ctx) } catch { $lines += "erase only: $_" }
    [IO.File]::WriteAllLines($out, $lines)
    $lines | ForEach-Object { Write-Host "  [trial] $_" }
    return (& $script:TrialHeld $Ctx)
}

# Before step 6: the step itself 20 times over, and a typed trigger into Command Prompt 20 times.
$script:TrialTerminal = ${function:Invoke-RcTerminal}
function Invoke-RcTerminal($Ctx) {
    $good = 0; $n = 5; $last = $null; $why = @()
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

# After step 13: Ctrl+Alt+C 30 times, with Ctrl let go of a little after Alt. The selected word must stay and be the item.
$script:TrialCapture = ${function:Invoke-RcCapture}
function Invoke-RcCapture($Ctx) {
    $r = & $script:TrialCapture $Ctx
    $seen = @{}
    try {
        for ($i = 0; $i -lt 30; $i++) {
            $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
            $gap = @(0, 5, 10, 15, 20, 25, 30, 40, 60, 120)[$i % 10]
            $null = Set-RcPanel $Ctx $false
            $np = Enter-RcNotepad $Ctx "again$i"
            Send-AutoKeys @('Ctrl+A')
            [TrialKeys]::Capture($gap)
            Wait-Auto 1200
            $left = "$(Read-RcNotepad $np)"
            $null = Set-RcPanel $Ctx $true
            # The new item is the first row, which may be out of sight: the message says that it was saved.
            $new = [bool](Wait-RcElement $Ctx 'Saved to *' '' 1500 'Snipdeck')
            $k = if ($left -ceq "again$i" -and $new) { 'right' } else { "gap $gap`: text '$left', saved $new" }
            $seen[$k] = 1 + [int]$seen[$k]
            if ($left -ceq "again$i") { $null = New-RcUndoCheck $Ctx "again$i" }
        }
    } catch { $seen["$_"] = 1 }
    Write-Host "  [trial] capture: $(($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')"
    $null = Set-RcPanel $Ctx $false
    return $r
}
