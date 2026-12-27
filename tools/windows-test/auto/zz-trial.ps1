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
    public static void Left(int n) { for (int i = 0; i < n; i++) { INPUT d = Ev(0x25, false), u = Ev(0x25, true); d.ki.flags |= 1; u.ki.flags |= 1; SendInput(2, new INPUT[] { d, u }, Marshal.SizeOf(typeof(INPUT))); Thread.Sleep(40); } }
    // Thread.Sleep(5) really takes up to 15.6 ms.
    static void Exact(int ms) { Stopwatch w = Stopwatch.StartNew(); while (w.Elapsed.TotalMilliseconds < ms) Thread.SpinWait(50); }
    // count Backspaces after wait ms, gap ms apart (0: in one call). Returns events taken.
    public static uint Erase(int count, int wait, int gap) {
        Thread.Sleep(wait); uint ok = 0;
        if (gap == 0) { INPUT[] a = new INPUT[count * 2]; for (int i = 0; i < count; i++) { a[2 * i] = Ev(8, false); a[2 * i + 1] = Ev(8, true); } ok = SendInput((uint)a.Length, a, Marshal.SizeOf(typeof(INPUT))); }
        // 5000: repeats of one held key; 5001: Shift+Left over the code, then one Backspace; 5002: as text (U+0008);
        // 5003: Shift+Left over the code, then a letter; 5004: Backspaces without scan codes.
        else if (gap >= 5000) {
            System.Collections.Generic.List<INPUT> l = new System.Collections.Generic.List<INPUT>();
            if (gap == 5000) { for (int i = 0; i < count; i++) l.Add(Ev(8, false)); l.Add(Ev(8, true)); }
            if (gap == 5001 || gap == 5003) {
                l.Add(Ev(0x10, false));
                for (int i = 0; i < count; i++) { INPUT d = Ev(0x25, false), u = Ev(0x25, true); d.ki.flags |= 1; u.ki.flags |= 1; l.Add(d); l.Add(u); }
                l.Add(Ev(0x10, true)); ushort k = gap == 5001 ? (ushort)8 : (ushort)0x5A; l.Add(Ev(k, false)); l.Add(Ev(k, true));
            }
            if (gap == 5002) for (int i = 0; i < count; i++) { INPUT d = Ev(8, false), u = Ev(8, true); d.ki.vk = 0; d.ki.scan = 8; d.ki.flags = 4; u.ki.vk = 0; u.ki.scan = 8; u.ki.flags = 6; l.Add(d); l.Add(u); }
            if (gap == 5004) for (int i = 0; i < count; i++) { INPUT d = Ev(8, false), u = Ev(8, true); d.ki.scan = 0; u.ki.scan = 0; l.Add(d); l.Add(u); }
            INPUT[] a = l.ToArray(); return SendInput((uint)a.Length, a, Marshal.SizeOf(typeof(INPUT))) == a.Length ? (uint)(2 * count) : 0;
        }
        else for (int i = 0; i < count; i++) { INPUT[] a = new INPUT[] { Ev(8, false), Ev(8, true) }; ok += SendInput(2, a, Marshal.SizeOf(typeof(INPUT))); Exact(gap); }
        return ok;
    }
    [DllImport("user32.dll")] static extern short VkKeyScanW(char c);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr p);
    [StructLayout(LayoutKind.Sequential)] struct GUI { public int size; public uint flags; public IntPtr active, focus, capture, menu, move, caret; public int l, t, r, b; }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint t, ref GUI g);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder b, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageTimeoutW")] static extern IntPtr SendText(IntPtr h, uint m, IntPtr w, string l, uint f, uint ms, out IntPtr r);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
    // Waits for Ctrl to go down (Snipdeck's paste) and types letter at that moment, as a person who types on.
    public static string TypeDuringPaste(ushort letter) {
        Stopwatch w = Stopwatch.StartNew();
        while (GetAsyncKeyState(0x11) >= 0) { if (w.ElapsedMilliseconds > 3000) return "Ctrl never seen"; Thread.SpinWait(20); }
        One(letter, false); bool still = GetAsyncKeyState(0x11) < 0; One(letter, true); return still ? "Ctrl still down" : "Ctrl let go of";
    }
    public static string Focus() { GUI g = new GUI(); g.size = Marshal.SizeOf(typeof(GUI)); GetGUIThreadInfo(GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero), ref g); System.Text.StringBuilder b = new System.Text.StringBuilder(80); GetClassNameW(g.focus, b, 80); return b.ToString(); }
    // Types text after the erase: how 1: one send for each letter, gap ms apart; 2: real keys in one send.
    public static void TypeOver(int count, int settle, int how, int gap, string text) {
        Erase(count, 0, 5001); Exact(settle); System.Collections.Generic.List<INPUT> l = new System.Collections.Generic.List<INPUT>();
        foreach (char c in text) {
            if (how == 1) { INPUT d = Ev(0, false), u = Ev(0, true); d.ki.scan = c; u.ki.scan = c; d.ki.flags = 4; u.ki.flags = 6; l.Add(d); l.Add(u); Send(l); Exact(gap); }
            else { ushort k = (ushort)(VkKeyScanW(c) & 0xFF); l.Add(Ev(k, false)); l.Add(Ev(k, true)); }
        }
        Send(l);
    }
    // By messages to the edit control: select the count characters before the caret, put text there.
    public static string ByMessage(int count, string text) {
        GUI g = new GUI(); g.size = Marshal.SizeOf(typeof(GUI)); GetGUIThreadInfo(GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero), ref g);
        IntPtr r; if (SendMessageTimeoutW(g.focus, 0xB0, IntPtr.Zero, IntPtr.Zero, 2, 2000, out r) == IntPtr.Zero) return "no EM_GETSEL";
        int end = (int)((r.ToInt64() >> 16) & 0xFFFF); if (end < count) return "caret at " + end;
        SendMessageTimeoutW(g.focus, 0xB1, new IntPtr(end - count), new IntPtr(end), 2, 2000, out r);
        return SendText(g.focus, 0xC2, new IntPtr(1), text, 2, 2000, out r) == IntPtr.Zero ? "no EM_REPLACESEL" : "";
    }
    static void Send(System.Collections.Generic.List<INPUT> l) { INPUT[] a = l.ToArray(); if (a.Length > 0) SendInput((uint)a.Length, a, Marshal.SizeOf(typeof(INPUT))); l.Clear(); }
    // Selects count characters (left: Backspaces instead), deletes them if del, then settle ms later (-1: in the
    // same call) sends Ctrl+V, Ctrl up hold ms after V (0: in the same call), or types text.
    public static void Replace(int count, bool select, bool del, int settle, int hold, string text) {
        System.Collections.Generic.List<INPUT> l = new System.Collections.Generic.List<INPUT>();
        if (select) {
            l.Add(Ev(0x10, false));
            for (int i = 0; i < count; i++) { INPUT d = Ev(0x25, false), u = Ev(0x25, true); d.ki.flags |= 1; u.ki.flags |= 1; l.Add(d); l.Add(u); }
            l.Add(Ev(0x10, true)); if (del) { l.Add(Ev(8, false)); l.Add(Ev(8, true)); }
        } else for (int i = 0; i < count; i++) { l.Add(Ev(8, false)); l.Add(Ev(8, true)); }
        if (settle >= 0) { Send(l); Exact(settle); }
        if (text == "INS") { INPUT d = Ev(0x2D, false), u = Ev(0x2D, true); d.ki.flags |= 1; u.ki.flags |= 1; l.Add(Ev(0x10, false)); l.Add(d); if (hold > 0) { Send(l); Exact(hold); } l.Add(u); l.Add(Ev(0x10, true)); }
        else if (text == "MSG") { Send(l); GUI g = new GUI(); g.size = Marshal.SizeOf(typeof(GUI)); GetGUIThreadInfo(GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero), ref g); IntPtr r; SendMessageTimeoutW(g.focus, 0x302, IntPtr.Zero, IntPtr.Zero, 2, 2000, out r); }
        else if (text != "") foreach (char c in text) { INPUT d = Ev(0, false), u = Ev(0, true); d.ki.scan = c; u.ki.scan = c; d.ki.flags = 4; u.ki.flags = 6; l.Add(d); l.Add(u); }
        else { l.Add(Ev(0x11, false)); l.Add(Ev(0x56, false)); if (hold > 0) { Send(l); Exact(hold); } l.Add(Ev(0x56, true)); l.Add(Ev(0x11, true)); }
        Send(l);
    }
}
"@
function Get-TrialErase($Ctx) {
    # name, wait before, gap between, code. Nothing reads Notepad until 900 ms after.
    foreach ($v in @('one call', 20, 0, ';qxyzw'), @('held key repeats', 20, 5000, ';qxyzw'), @('Shift+Left, Backspace', 20, 5001, ';qxyzw'), @('Shift+Left, letter', 20, 5003, ';qxyzw'), @('as text', 20, 5002, ';qxyzw'), @('no scan code', 20, 5004, ';qxyzw'), @('10 apart', 20, 10, ';qxyzw'), @('16 apart', 20, 16, ';qxyzw'), @('one call again', 20, 0, ';qxyzw')) {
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
        'erase only, {0,-22} {1}' -f $v[0], (($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')
    }
}
# Does Shift+Left still take the code, and not what is behind it, once Notepad reads from right to left?
# Without Snipdeck: which way of erasing and pasting does Notepad always take? The clipboard never changes here.
function Get-TrialReplace($Ctx) {
    Set-Clipboard -Value 'Text of Check Two: 7350.'
    $long = 'Text of Check Two: 7350.'
    # name, what is replaced, select, delete, settle, hold, text to type
    $rows = @(
        @('long: real keys', $long, 2, 0, 0, 0, ';qx'), @('long: by message', $long, 3, 0, 0, 0, ';qx'))
    foreach ($v in $rows) {
        $seen = @{}
        for ($i = 0; $i -lt 40; $i++) {
            $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
            $np = Enter-RcNotepad $Ctx 'word '
            Send-AutoTyped $v[1]; Wait-Auto 150; $n = $v[1].Length; $more = ''
            if ($v[2] -is [bool]) { [TrialKeys]::Replace($n, $v[2], $v[3], $v[4], $v[5], $v[6]) }
            elseif ($v[2] -eq 3) { $more = " $([TrialKeys]::Focus()) $([TrialKeys]::ByMessage($n, $v[6]))" }
            else { [TrialKeys]::TypeOver($n, 30, $v[2], 20, $v[6]) }
            Wait-Auto 1500
            $k = "'$(Read-RcNotepad $np)'$more"
            $seen[$k] = 1 + [int]$seen[$k]
        }
        'replace, {0,-36} {1}' -f $v[0], (($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')
    }
}
function Switch-TrialReadingOrder($Np) {
    $w = Get-AutoWindowInfo $Np.Hwnd
    $c = Get-AutoRectCenter $w.Rect
    Invoke-AutoRightClick $c.X $c.Y
    Wait-Auto 900
    foreach ($o in @(Get-AutoWindows | Where-Object { $_.Pid -eq $w.Pid -or $_.Class -like '*Popup*' -or $_.Class -eq '#32768' })) {
        if (Invoke-AutoUiaPress $o.Hwnd '*ight to left*') { Wait-Auto 600; return 'switched' }
    }
    $has = @(Get-AutoWindows | Where-Object { $_.Pid -eq $w.Pid -or $_.Class -like '*Popup*' -or $_.Class -eq '#32768' } | ForEach-Object { "[$($_.Class)] " + (@(Get-AutoUiaElements $_.Hwnd 60 | Where-Object { "$($_.Name)" } | ForEach-Object { "$($_.Name)" }) -join ', ') }) -join ' | '
    Send-AutoKeys @('Esc'); Wait-Auto 300
    return "no such menu item, only: $has"
}
function Get-TrialReadingOrder($Ctx) {
    $on = ''
    foreach ($order in 'left to right', 'right to left') {
        $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
        $np = Enter-RcNotepad $Ctx ''
        if ($order -eq 'right to left') { $on = Switch-TrialReadingOrder $np }
        $seen = @{}
        for ($i = 0; $i -lt 5; $i++) {
            $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
            $np = Enter-RcNotepad $Ctx ''
            Send-AutoTyped 'a;qxyzwbcd'
            [TrialKeys]::Left(3); Wait-Auto 300
            $null = [TrialKeys]::Erase(6, 20, 5001)
            Wait-Auto 700
            $k = "'$(Read-RcNotepad $np)'"
            $seen[$k] = 1 + [int]$seen[$k]
        }
        "reading $order $on, 'abcd' is right: " + (($seen.GetEnumerator() | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')
    }
    if ($on -eq 'switched') { "reading order back: $(Switch-TrialReadingOrder (Enter-RcNotepad $Ctx ''))" }
}
$script:TrialHeld = ${function:Invoke-RcTriggerHeld}
function Invoke-RcTriggerHeld($Ctx) {
    Assert-RcApp $Ctx
    $out = Join-Path $Ctx.RepoRoot 'spikes-results\trial-keys.txt'
    $null = Set-RcPanel $Ctx $false
    $np = Open-S1Notepad $Ctx
    $lines = @("front windows of Notepad: $(@(Get-Process Notepad -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Path) '$($_.MainWindowTitle)'" }) -join '; ')")
    # The app as it ships. 'polled' reads Notepad all the time, as the check does; the other leaves it alone.
    foreach ($way in 'app', 'app, then undone') {
        $seen = @{}
        for ($i = 0; $i -lt 40; $i++) {
            $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
            if ($way -like '*polled') { $np = Open-S1Notepad $Ctx; $first = "$((Invoke-RcTypeTrigger $Ctx 'word ').Text)" }
            else { $np = Enter-RcNotepad $Ctx 'word '; Send-AutoTyped $script:RcTrigger; Wait-Auto 2500; $first = "$(Read-RcNotepad $np)" }
            Wait-Auto 1500
            $last = "$(Read-RcNotepad $np)"
            if ($way -like '*undone') { $script:AutoVk['Backspace'] = 8; Send-AutoKeys @('Backspace'); Wait-Auto 1800; $last = "$(Read-RcNotepad $np)" }
            $k = if ($first -ceq $last) { "'$last'" } else { "'$first' then '$last'" }
            $seen[$k] = 1 + [int]$seen[$k]
        }
        $lines += '{0,-18} {1}' -f $way, (($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')
        [IO.File]::WriteAllLines($out, $lines)
    }
    [IO.File]::WriteAllLines($out, $lines)
    try { $lines += @(Get-TrialReplace $Ctx) } catch { $lines += "replace: $_" }
    [IO.File]::WriteAllLines($out, $lines)
    # W typed in the middle of the paste must not become Ctrl+W, which closes the tab.
    $seen = @{}
    for ($i = 0; $i -lt 20; $i++) {
        $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
        $np = Enter-RcNotepad $Ctx 'word '; Send-AutoTyped $script:RcTrigger; $c = [TrialKeys]::TypeDuringPaste(0x57)
        Wait-Auto 2500
        $k = "$c '$(Read-RcNotepad $np)'"; $seen[$k] = 1 + [int]$seen[$k]
    }
    $lines += 'app, w typed during its paste: ' + (($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')
    [IO.File]::WriteAllLines($out, $lines)
    $lines | ForEach-Object { Write-Host "  [trial] $_" }
    return (& $script:TrialHeld $Ctx)
}

# Before step 6: the step itself 20 times over, and a typed trigger into Command Prompt 20 times.
$script:TrialTerminal = ${function:Invoke-RcTerminal}
# Without Snipdeck: 26 letters typed into Command Prompt and erased again, in one call or in groups.
function Get-TrialTerminalErase($Ctx) {
    $file = New-AutoScratchFile $Ctx 'trial-term-erase'; $made = "$file.out"
    $null = Start-AutoProcess 'cmd.exe' @("/v:on /k title snipdeck-erase&for /l %i in (1,1,400) do @(set x=&set /p x=&echo [!x!]>>`"$made`")")
    $w = Wait-AutoWindow -TitleLike '*snipdeck-erase*' -TimeoutMs 10000
    if (-not $w) { throw 'no window' }
    Wait-Auto 700; $null = Set-AutoForeground $w.Hwnd
    if (-not (Wait-AutoForeground $w.Hwnd 2000)) { throw 'not in front' }
    foreach ($v in @(@('all in one call', 26, 0), @('groups of 8, 16 ms', 8, 16), @('groups of 4, 16 ms', 4, 16), @('groups of 2, 16 ms', 2, 16), @('groups of 4, 30 ms', 4, 30))) {
        $seen = @{}
        for ($i = 0; $i -lt 30; $i++) {
            $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
            Send-AutoTyped 'word abcdefghijklmnopqrstuvwxyz'; Wait-Auto 150
            for ($left = 26; $left -gt 0; $left -= $v[1]) { $null = [TrialKeys]::Erase([Math]::Min($left, $v[1]), $v[2], 0) }
            Wait-Auto 60; Send-AutoTyped 'ok'; Wait-Auto 150; Send-AutoKeys @('Enter'); Wait-Auto 150
            $k = "$(Get-Content $made -Tail 1 -ErrorAction SilentlyContinue)"
            $seen[$k] = 1 + [int]$seen[$k]
        }
        Write-Host "  [trial] erase in Command Prompt, $($v[0]): $(($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')"
    }
    Close-AutoWindow $w.Hwnd; Wait-Auto 700
}

# Without Snipdeck: which keys paste in this Terminal, and what its settings.json says about them.
function Get-TrialTerminalPaste($Ctx) {
    foreach ($f in @(Get-ChildItem "$env:LOCALAPPDATA\Packages\Microsoft.WindowsTerminal*\LocalState\settings.json" -ErrorAction SilentlyContinue)) {
        $t = Get-Content $f.FullName -Raw
        Write-Host "  [trial] Terminal settings $($f.Length) bytes, written $($f.LastWriteTime.ToString('s')), ctrl+v: $(([regex]::Matches($t, '[^\n]*ctrl\+v[^\n]*') | ForEach-Object { $_.Value.Trim() }) -join ' / ')"
        Write-Host "  [trial] Terminal settings text: $(($t -replace '\s+', ' ').Substring(0, [Math]::Min(1500, ($t -replace '\s+', ' ').Length)))"
    }
    foreach ($key in 'Ctrl+V', 'Ctrl+Shift+V', 'Shift+Insert') {
        $file = New-AutoScratchFile $Ctx 'trial-term-paste'; $made = "$file.out"
        $null = Start-AutoProcess 'cmd.exe' @("/v:on /k title snipdeck-paste&set /p x=&echo [!x!]>`"$made`"&exit")
        $w = Wait-AutoWindow -TitleLike '*snipdeck-paste*' -TimeoutMs 10000
        if (-not $w) { throw 'no window' }
        Wait-Auto 700; $null = Set-AutoForeground $w.Hwnd; $null = Wait-AutoForeground $w.Hwnd 2000
        Set-AutoClipboard 'by hand'; Wait-Auto 300
        Send-AutoKeys @($key); Wait-Auto 700; Send-AutoKeys @('Enter'); Wait-Auto 700
        Write-Host "  [trial] $key by hand in Command Prompt: $(if (Test-Path $made) { "$(Get-Content $made -Raw)".Trim() } else { 'nothing' })"
        Close-AutoWindow $w.Hwnd; Wait-Auto 300
    }
}

function Invoke-RcTerminal($Ctx) {
    try { Get-TrialTerminalPaste $Ctx } catch { Write-Host "  [trial] keys in Command Prompt: $_" }
    $good = 0; $n = 15; $last = $null; $why = @()
    for ($i = 0; $i -lt $n; $i++) {
        $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
        try {
            $r = & $script:TrialTerminal $Ctx
            if ($r.status -eq 'pass') { $good++ } else { $why += $r.evidence }
            if (-not $last -or $r.status -ne 'pass') { $last = $r }
        } catch { $why += "$_" }
    }
    Write-Host "  [trial] paste into Command Prompt: $good of $n right. $(($why | Group-Object | ForEach-Object { "$($_.Count)x $($_.Name)" }) -join '; ')"
    foreach ($undo in $false, $true) {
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
            [TrialClip]::Start()
            Send-AutoTyped "word $($script:RcTrigger)"
            Wait-Auto 1800
            $trace = [TrialClip]::Stop()
            if ($undo) { $null = [TrialKeys]::Erase(1, 20, 0); Wait-Auto 1800 }
            Send-AutoKeys @('Enter')
            Wait-Auto 700
            $k = if (Test-Path $made) { "$(Get-Content $made -Raw)".Trim() } else { 'nothing' }
        } catch { $k = "$_" }
        if ($i -eq 0 -or ($k -cne '[word Text of Check Two: 7350.]' -and $k -cne '[word ;rc]' -and $i -lt 6)) { Write-Host "  [trial] clipboard trace, $k`: $trace" }
        $seen[$k] = 1 + [int]$seen[$k]
    }
    Write-Host "  [trial] trigger in Command Prompt$(if ($undo) { ', then undone' }): $(($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x $($_.Key)" }) -join '  ')"
    }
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
            try { Set-AutoClipboard "after$i" } catch { }
            Wait-Auto 1200
            try { Set-AutoClipboard "later$i" } catch { }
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

# Who holds the clipboard when it cannot be set (r22: 5 s twice in the virtual machine).
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class TrialClip {
    [DllImport("user32.dll")] static extern IntPtr GetOpenClipboardWindow();
    [DllImport("user32.dll")] static extern IntPtr GetClipboardOwner();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder b, int n);
    static string Name(IntPtr h) {
        if (h == IntPtr.Zero) return "nobody";
        uint p; GetWindowThreadProcessId(h, out p); StringBuilder b = new StringBuilder(128); GetClassNameW(h, b, 128);
        string n = "?"; try { n = System.Diagnostics.Process.GetProcessById((int)p).ProcessName; } catch (Exception) { }
        return n + "/" + b;
    }
    [DllImport("user32.dll")] static extern uint GetClipboardSequenceNumber();
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
    static System.Threading.Thread watcher; static volatile bool stop; static System.Text.StringBuilder seen;
    // Notes every change of: who has the clipboard open, its number, and whether V is down.
    public static void Start() {
        stop = false; seen = new StringBuilder(); StringBuilder to = seen;
        watcher = new System.Threading.Thread(delegate() {
            System.Diagnostics.Stopwatch w = System.Diagnostics.Stopwatch.StartNew(); IntPtr open = new IntPtr(-1); uint n = 0; bool v = false;
            while (!stop && w.ElapsedMilliseconds < 20000 && to.Length < 6000) {
                IntPtr o = GetOpenClipboardWindow(); uint m = GetClipboardSequenceNumber(); bool d = GetAsyncKeyState(0x56) < 0;
                if (o != open || m != n || d != v) {
                    long t = w.ElapsedMilliseconds;
                    if (d != v) to.Append(t + (d ? ":V-down " : ":V-up "));
                    if (m != n) to.Append(t + ":no" + m + " ");
                    if (o != open && o != IntPtr.Zero) to.Append(t + ":" + Name(o) + " ");
                    open = o; n = m; v = d;
                }
                System.Threading.Thread.SpinWait(200);
            }
        }); watcher.IsBackground = true; watcher.Start();
    }
    public static string Stop() { stop = true; watcher.Join(500); return seen.ToString(); }
    public static string Who() { return "open by " + Name(GetOpenClipboardWindow()) + ", owner " + Name(GetClipboardOwner()); }
}
'@
function Set-AutoClipboard([string]$Text) {
    $w = [Diagnostics.Stopwatch]::StartNew()
    for ($i = 0; $i -lt 5; $i++) {
        try { Set-Clipboard -Value $Text -ErrorAction Stop; if ($i) { Write-Host "  [trial] clipboard set at try $($i + 1) after $($w.ElapsedMilliseconds) ms" }; return }
        catch { Write-Host "  [trial] clipboard busy at $($w.ElapsedMilliseconds) ms: $([TrialClip]::Who()); $($_.Exception.Message)"; Start-Sleep -Milliseconds 60 }
    }
    for ($i = 0; $i -lt 40; $i++) { Start-Sleep -Milliseconds 500; try { Set-Clipboard -Value $Text -ErrorAction Stop; break } catch { } }
    Write-Host "  [trial] clipboard free again after $($w.ElapsedMilliseconds) ms (try $i); $([TrialClip]::Who())"
    throw 'could not set the clipboard'
}

$script:TrialPaste = ${function:Invoke-RcPaste}
function Invoke-RcPaste($Ctx) {
    $first = $null; $good = 0
    for ($i = 0; $i -lt 10; $i++) {
        $script:AutoState.Deadline = (Get-Date).AddSeconds(150)
        [TrialClip]::Start()
        try { $r = & $script:TrialPaste $Ctx } catch { $r = $null; if (-not $first) { throw }; Write-Host "  [trial] paste into Notepad: $_" }
        $trace = [TrialClip]::Stop()
        if (-not $r) { continue }
        if (-not $first -or $r.status -ne 'pass') { $first = $r }
        if ($r.status -eq 'pass') { $good++ }
        if ($i -eq 0 -or $r.status -ne 'pass') { Write-Host "  [trial] clipboard trace, Notepad $($r.status) $($r.evidence): $trace" }
    }
    Write-Host "  [trial] paste into Notepad: $good of 10 right"
    return $first
}
