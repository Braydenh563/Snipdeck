# ---- trial only: what a person does in steps 24 to 30, as far as a virtual machine can do it. Each returns checks as the
# wizard's own steps do. Keys on the sign-in screen are pressed by the host (vm/host.py): no program inside Windows can.
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Trial {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct HC { public uint size; public uint flags; public string scheme; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool SystemParametersInfoW(uint a, uint b, ref HC c, uint d);
  [DllImport("user32.dll", EntryPoint="SystemParametersInfoW", SetLastError=true)] static extern bool Spi(uint a, int b, IntPtr c, uint d);
  public static bool Contrast(bool on, string scheme) { var h = new HC(); h.size = (uint)Marshal.SizeOf(typeof(HC)); h.flags = on ? 0x7Fu : 0x7Eu; h.scheme = scheme; return SystemParametersInfoW(0x43, h.size, ref h, 3); }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetMenuStringW(IntPtr m, uint i, System.Text.StringBuilder s, int n, uint f);
  // The words of an open classic menu (window class #32768): MN_GETHMENU, then each entry by its place.
  public static string[] MenuWords(long hwnd) {
    var o = new System.Collections.Generic.List<string>(); IntPtr m;
    if (SendMessageTimeoutW(new IntPtr(hwnd), 0x01E1, IntPtr.Zero, IntPtr.Zero, 2, 2000, out m) == IntPtr.Zero || m == IntPtr.Zero) return o.ToArray();
    int n = GetMenuItemCount(m);
    for (int i = 0; i < n; i++) { var s = new System.Text.StringBuilder(256); if (GetMenuStringW(m, (uint)i, s, 256, 0x400) > 0) o.Add(s.ToString().Replace("&", "")); }
    return o.ToArray();
  }
  // Settings > Display > Scale, in steps from the recommended one.
  public static bool Scale(int steps) { return Spi(0x9F, steps, IntPtr.Zero, 1); }
  [DllImport("user32.dll")] static extern bool IsHungAppWindow(IntPtr h);
  public static bool Hung(long hwnd) { return IsHungAppWindow(new IntPtr(hwnd)); }
  [DllImport("dbghelp.dll", SetLastError=true)] static extern bool MiniDumpWriteDump(IntPtr p, uint id, Microsoft.Win32.SafeHandles.SafeFileHandle f, uint kind, IntPtr a, IntPtr b, IntPtr c);
  public static bool Dump(int pid, string path) {
    using (var p = System.Diagnostics.Process.GetProcessById(pid)) using (var f = System.IO.File.Create(path)) return MiniDumpWriteDump(p.Handle, (uint)pid, f.SafeFileHandle, 0x1000, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
  }
}
'@
$script:TrialAsk = '\\host.lan\Data\ask'
$script:TrialPeople = @{ '24' = 'Invoke-TrialSolid'; '25' = 'Invoke-TrialWinL'; '26' = 'Invoke-TrialUnsaved'; '28' = 'Invoke-TrialScale'; '29' = 'Invoke-TrialContrast'; '30' = 'Invoke-TrialNarrator' }
$script:TrialShot = 0

function Save-TrialShot([string]$Name, $Rect = $null) {
    if (-not $Rect) { $Rect = Get-AutoVirtualScreen }
    $dir = Join-Path $RepoRoot 'spikes-results\people'; $null = New-Item -ItemType Directory -Force -Path $dir
    $script:TrialShot++
    return (Get-AutoScreenPixels $Rect (Join-Path $dir ('{0:d3}-{1}.png' -f $script:TrialShot, $Name)))
}

# How much of a window (without its outer 12 pixels) shows the bright pink window behind it, 0 to 1.
function Measure-TrialPink([long]$Hwnd, [string]$Name) {
    $r = Get-AutoFrameRect $Hwnd
    $img = Save-TrialShot $Name $r
    $n = 0; $pink = 0
    # The rounded corners and the frame's last pixels are not the window's own; a folded Panel is only a few pixels wide.
    $w = $r.R - $r.L; $h = $r.B - $r.T
    $mx = [Math]::Min(12, [int][Math]::Floor($w / 3)); $my = [Math]::Min(12, [int][Math]::Floor($h / 3))
    $sx = $(if ($w -lt 60) { 1 } else { 9 })
    for ($y = $my; $y -lt ($h - $my); $y += 9) {
        for ($x = $mx; $x -lt ($w - $mx); $x += $sx) {
            $c = Get-AutoPixel $img $x $y
            if (-not $c) { continue }
            $n++
            if ($c[0] -gt 200 -and $c[1] -lt 60 -and $c[2] -gt 200) { $pink++ }
        }
    }
    if ($n -eq 0) { return 1.0 }
    return ($pink / $n)
}

# Snipdeck's windows a person can see: not the 16 x 16 pixel helper window without a title.
# When a window of the app stopped answering: what each of its threads is doing, once.
$script:TrialFrozen = $false
function Test-TrialFrozen($Ctx, [string]$When) {
    $id = $Ctx.App.proc.Id
    if (-not @(Get-AutoWindows -ProcessId $id | Where-Object { [Trial]::Hung($_.Hwnd) }).Count) { return $false }
    if ($script:TrialFrozen) { return $true }
    $script:TrialFrozen = $true
    $dir = Join-Path $RepoRoot 'spikes-results\people'; $null = New-Item -ItemType Directory -Force -Path $dir
    $a = (Get-Process -Id $id).TotalProcessorTime; Start-Sleep -Seconds 2; $b = (Get-Process -Id $id).TotalProcessorTime
    Write-Host "  [trial] FROZEN $When; busy $([int](($b - $a).TotalMilliseconds)) ms of 2000"
    $null = Save-TrialShot 'frozen'
    try { Write-Host "  [trial] dump: $([Trial]::Dump($id, (Join-Path $dir 'frozen.dmp')))" } catch { Write-Host "  [trial] no dump: $_" }
    $cdb = @(Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\Debuggers\*\cdb.exe' -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match "\\$(if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' })\\" })[0]
    if (-not $cdb) { Write-Host '  [trial] no cdb.exe'; return $true }
    for ($i = 1; $i -le 3; $i++) {
        $t = Join-Path $dir "stacks-$i.txt"
        & $cdb.FullName -pv -p $id -y (Join-Path $RepoRoot 'target\release') -lines -c "$(if ($i -eq 1) { '~*k 90' } else { '~0k 90' }); q" 2>&1 | Out-File -LiteralPath $t -Encoding utf8
        Get-Content -LiteralPath $t | Select-String -Pattern '^[0-9a-f]{2} |^\s*#|^\.?\s+\d+\s+Id' | Select-Object -First $(if ($i -eq 1) { 140 } else { 45 }) | ForEach-Object { Write-Host "  [stack$i] $_" }
        Start-Sleep -Milliseconds 700
    }
    return $true
}

# Opens an item's editor from the Panel.
function Open-TrialEditor($Ctx, [string]$Item) {
    if (-not (Show-RcChecks $Ctx)) { throw 'no Panel' }
    $row = Find-RcItem $Ctx $Item
    if (-not $row) { $null = Save-TrialShot 'panel'; throw "no $Item in the Panel" }
    $null = Invoke-RcClick $Ctx $row @() -Right
    Assert-RcPress $Ctx 'Edit?' 'ListItem' 3000
    if (Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Unlock *' -TimeoutMs 2500) { $null = Invoke-RcUnlock $Ctx $script:RcPassword }
    $ed = Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Edit item*' -TimeoutMs 6000
    if (-not $ed) { throw 'the editor did not open' }
}

function Get-TrialSeen($Ctx) {
    foreach ($o in @(Get-AutoWindows -ProcessId $Ctx.App.proc.Id)) {
        $f = Get-AutoFrameRect $o.Hwnd
        if (-not $o.Title -and ($f.R - $f.L) -le 16 -and ($f.B - $f.T) -le 16) { Write-Host "  [trial] helper window $($o.Class) at $($f.L),$($f.T)"; continue }
        $o
    }
}

function Invoke-TrialSolid($Ctx) {
    $form = 'Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $f = New-Object Windows.Forms.Form; $f.Text = ''trial-pink''; $f.BackColor = [Drawing.Color]::Magenta; $f.FormBorderStyle = ''None''; $f.WindowState = ''Maximized''; [Windows.Forms.Application]::Run($f)'
    $p = Start-Process powershell.exe -PassThru -WindowStyle Hidden -ArgumentList @('-NoProfile', '-Command', "`"$form`"")
    try {
        $back = Wait-AutoWindow -TitleLike 'trial-pink' -TimeoutMs 15000
        if (-not $back) { throw 'the pink window did not open' }
        $null = Set-AutoForeground $back.Hwnd
        if (-not (Show-RcChecks $Ctx)) { throw 'no Panel' }
        $w = Get-RcPanel $Ctx
        $worst = 0.0; $moved = @{}; $v = Get-AutoVirtualScreen; $sw = $v.R - $v.L
        $x = [int](($w.Rect.L + $w.Rect.R) / 2); $y = $w.Rect.T + 12
        Move-AutoMouse $x $y; Invoke-AutoSleep 200
        [void][SnipAuto.Native]::MouseButton($true)
        try {
            for ($i = 0; $i -lt 48; $i++) {
                $a = $i * [Math]::PI / 12
                Move-AutoMouse ([int]($sw * (0.5 + 0.12 * [Math]::Cos($a)))) ([int](130 + 100 * [Math]::Sin($a)))
                Invoke-AutoSleep 40
                $now = Get-RcPanel $Ctx
                if (-not $now) { continue }
                $moved["$($now.Rect.L),$($now.Rect.T)"] = $true
                $worst = [Math]::Max($worst, (Measure-TrialPink $now.Hwnd 'drag'))
            }
            Move-AutoMouse ($v.R - 4) 4; Invoke-AutoSleep 300
        } finally { [void][SnipAuto.Native]::MouseButton($false) }
        Move-AutoMouse ([int]($sw * 0.3)) 600
        Wait-Auto 3000
        $checks = @(New-AutoCheck 'the Panel follows the pointer' ($moved.Count -gt 20) "$($moved.Count) places"
            New-AutoCheck 'the Panel is solid while it is dragged' ($worst -lt 0.002) ('{0:p2} see-through at worst' -f $worst) $true)
        $null = Save-TrialShot 'docked'
        foreach ($o in (Get-TrialSeen $Ctx)) { $s = Measure-TrialPink $o.Hwnd 'after-dock'; $checks += New-AutoCheck "'$($o.Title)' is solid at the corner" ($s -lt 0.002) ('{0:p2} see-through' -f $s) $true }
        if (-not (Show-RcChecks $Ctx)) { throw 'no Panel after docking' }
        $null = Invoke-RcClick $Ctx (Find-RcItem $Ctx 'Check one') @() -Right
        Assert-RcPress $Ctx 'Edit?' 'ListItem' 3000
        $ed = Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Edit item*' -TimeoutMs 6000
        if (-not $ed) { throw 'the editor did not open' }
        Wait-Auto 700
        $s = Measure-TrialPink $ed.Hwnd 'editor'
        $checks += New-AutoCheck 'the editor is solid' ($s -lt 0.002) ('{0:p2} see-through' -f $s) $true
        Write-Host "  [trial] editor: $(@(Get-RcElements $Ctx '*' '' 'Edit item*' | ForEach-Object { "$($_.Type) '$(Format-AutoShort $_.Name 30)'" }) -join '; ')"
        # A letter more in the text; the title stays, later steps look for it.
        $f = @(Get-RcElements $Ctx '*' 'Edit' 'Edit item*' | Where-Object { "$($_.Value)".Contains($script:RcText['Check one']) })[0]
        if (-not $f) { throw 'the text field of the editor was not found' }
        $null = Invoke-RcClick $Ctx $f; Send-AutoKeys @('Ctrl+End'); Send-AutoTyped 'x'; Wait-Auto 500
        $s = Measure-TrialPink $ed.Hwnd 'editor-typed'
        $checks += New-AutoCheck 'the editor is solid after typing' ($s -lt 0.002) ('{0:p2} see-through' -f $s) $true
        $checks += New-AutoCheck 'Save works' (Invoke-RcPress $Ctx 'Save*' 'Button' 3000 'Edit item*')
        Wait-Auto 1200
        foreach ($o in (Get-TrialSeen $Ctx)) { $s = Measure-TrialPink $o.Hwnd 'after-save'; $checks += New-AutoCheck "'$($o.Title)' is solid after Save" ($s -lt 0.002) ('{0:p2} see-through' -f $s) $true }
        return Resolve-AutoChecks $checks
    } finally { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
}

# Win+L, then the password of the virtual machine, pressed by the host. $Caps: Caps Lock goes on at the lock screen.
function Invoke-TrialLockScreen([bool]$Caps) {
    if (-not (Test-Path $script:TrialAsk)) { throw 'no host that can press keys on the sign-in screen' }
    $name = 'lock-' + (Get-Date -Format HHmmss)
    $keys = @('key meta_l l', 'wait 8', 'key spc', 'wait 4')
    if ($Caps) { $keys += @('key caps_lock', 'wait 1', 'type ADMIN') } else { $keys += 'type admin' }
    $keys += @('wait 1', 'key ret', 'wait 8')
    [IO.File]::WriteAllLines("$script:TrialAsk\$name.tmp", $keys); Rename-Item "$script:TrialAsk\$name.tmp" "$name.txt"
    $locked = $false
    for ($i = 0; $i -lt 120; $i++) {
        Start-Sleep -Milliseconds 500
        if (Get-Process LogonUI -ErrorAction SilentlyContinue) { $locked = $true }
        if ((Test-Path "$script:TrialAsk\$name.ok") -and -not (Get-Process LogonUI -ErrorAction SilentlyContinue)) { break }
    }
    $script:AutoState.Deadline = (Get-Date).AddSeconds(600)
    if (-not $locked) { throw 'Windows was not locked' }
    if (Get-Process LogonUI -ErrorAction SilentlyContinue) { throw 'still locked: the sign-in did not work' }
    Start-Sleep -Seconds 2
}

function Open-TrialSecret($Ctx) {
    $null = Set-RcPanel $Ctx $false
    $null = Enter-RcNotepad $Ctx
    Invoke-RcUseItem $Ctx 'Check secret'
    return [bool](Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Unlock *' -TimeoutMs 5000)
}

function Invoke-TrialWinL($Ctx) {
    Close-RcWindows $Ctx
    if (Open-TrialSecret $Ctx) { if ((Invoke-RcUnlock $Ctx $script:RcPassword) -ne 'open') { throw 'the password did not open it' }; Wait-Auto 1500 }
    $null = Set-RcPanel $Ctx $false
    Invoke-TrialLockScreen $true
    $checks = @(New-AutoCheck 'Caps Lock is on after signing in' (Get-AutoCapsLock) '' $false $false)
    Set-AutoCapsLock $false
    $r = Invoke-RcTypeTrigger $Ctx 'word '
    $checks += New-RcTriggerCheck ';rc after Win+L' $r.Text 'word '
    $checks += New-AutoCheck 'Check secret asks for the password again' (Open-TrialSecret $Ctx) '' $true
    $null = Save-TrialShot 'after-lock'
    if (@(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike 'Unlock *').Count) { $null = Invoke-RcUnlock $Ctx $script:RcPassword }
    return Resolve-AutoChecks $checks
}

function Invoke-TrialUnsaved($Ctx) {
    Open-TrialEditor $Ctx 'Check secret'
    $secret = $script:RcText['Check secret']
    $find = { @(Get-RcElements $Ctx '*' 'Edit' 'Edit item*' | Where-Object { "$($_.Value)".Contains($secret) })[0] }
    # Windows gives a new window's names only some time after they were first asked for.
    $f = $null
    for ($i = 0; $i -lt 24 -and -not $f; $i++) { $f = & $find; if (-not $f) { Wait-Auto 250 } }
    if (-not $f) { Write-Host "  [trial] editor: $(@(Get-RcElements $Ctx '*' '' 'Edit item*' | ForEach-Object { "$($_.Type) '$($_.Name)' $("$($_.Value)".Length)" }) -join '; ')"; $null = Save-TrialShot 'editor'; throw 'the text field was not found' }
    $null = Invoke-RcClick $Ctx $f
    Send-AutoKeys @('Ctrl+End'); Send-AutoTyped ' unsaved'; Wait-Auto 1500
    $checks = @(New-AutoCheck 'the word is typed' ("$((& $find).Value)" -like '*unsaved') '' $false)
    Invoke-TrialLockScreen $false
    $null = Save-TrialShot 'signed-in'
    # The lock closes the editor and Snipdeck keeps the text until the library is unlocked.
    $checks += New-AutoCheck 'the secret text is off the screen after the lock' (-not (& $find)) '' $true
    if (-not (Open-TrialSecret $Ctx)) { $null = Save-TrialShot 'no-question'; throw 'Snipdeck did not ask for the password' }
    if ((Invoke-RcUnlock $Ctx $script:RcPassword) -ne 'open') { throw 'the password did not open it' }
    $null = Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Edit item*' -TimeoutMs 6000
    Wait-Auto 1500
    $null = Save-TrialShot 'unlocked'
    $v = "$((& $find).Value)"
    $checks += New-AutoCheck 'the unsaved word is still there' ($v -like '*unsaved') "read $($v.Length) letters"
    return Resolve-AutoChecks $checks
}

function Invoke-TrialScale($Ctx) {
    $null = Set-RcPanel $Ctx $true
    # With an editor open too: the Server 2022 machine froze with one.
    if (-not (Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike 'Edit item*')) { try { Open-TrialEditor $Ctx 'Check secret' } catch { Write-Host "  [trial] step 28 without an editor: $_" } }
    $null = Set-RcPanel $Ctx $true
    $w = Get-RcPanel $Ctx
    $was = Get-AutoDpiScale $w.Hwnd
    $checks = @()
    try {
        foreach ($step in 1, 2, 0) {
            $null = [Trial]::Scale($step); Wait-Auto 3500
            $null = Set-RcPanel $Ctx $false; Wait-Auto 500
            $up = Set-RcPanel $Ctx $true; Wait-Auto 800
            $w = Get-RcPanel $Ctx
            $null = Save-TrialShot "scale-$step"
            Wait-Auto 1500
            $checks += New-AutoCheck "Snipdeck still answers at step $step" (-not (Test-TrialFrozen $Ctx "at scale step $step")) '' $true
            if (-not $up -or -not $w) { $checks += New-AutoCheck "the Panel opens at step $step" $false '' $true; continue }
            $scale = Get-AutoDpiScale $w.Hwnd; $a = Get-AutoWorkArea $w.Hwnd; $f = Get-AutoFrameRect $w.Hwnd
            $in = ($f.L -ge $a.L - 1 -and $f.T -ge $a.T - 1 -and $f.R -le $a.R + 1 -and $f.B -le $a.B + 1)
            $checks += New-AutoCheck "the Panel is whole and above the taskbar at $([int]($scale * 100)) %" $in "Panel $($f.L),$($f.T),$($f.R),$($f.B) in $($a.L),$($a.T),$($a.R),$($a.B)" $true
            if ($step) { $checks += New-AutoCheck "the scale really changed ($step)" ($scale -ne $was) "$was to $scale" }
        }
        # A freeze needs bad luck with the timing: many more changes, quickly.
        $bad = 0; $n = 0
        if (-not (Test-TrialFrozen $Ctx 'before the many changes')) {
            foreach ($round in 1..12) { foreach ($step in 1, 2, 1, 0) { $null = [Trial]::Scale($step); $n++; Wait-Auto (300 + 150 * $round) }; if (Test-TrialFrozen $Ctx "after $n quick changes") { $bad++; break } }
            Write-Host "  [trial] quick scale changes: $n, frozen $bad"
            $checks += New-AutoCheck "Snipdeck still answers after $n quick changes" ($bad -eq 0) '' $true
        }
    } finally { $null = [Trial]::Scale(0) }
    # Unplugging a second screen is not possible here.
    $checks += New-AutoCheck 'a second screen is unplugged' $null 'this machine has one screen'
    return Resolve-AutoChecks $checks
}

function Invoke-TrialContrast($Ctx) {
    $null = Set-RcPanel $Ctx $false
    $null = [Trial]::Contrast($true, 'High Contrast Black')
    try {
        Wait-Auto 5000
        Open-RcSettings $Ctx
        foreach ($w in @(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike 'Settings')) { Close-AutoWindow $w.Hwnd; Wait-Auto 400 }
        $main = @(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike '* - Snipdeck')[0]
        $null = Set-AutoForeground $main.Hwnd
        if (-not (Invoke-RcPress $Ctx 'Manage lists*' '' 2500 '* - Snipdeck')) {
            Write-Host "  [trial] Main: $(@(Get-RcElements $Ctx '*' 'Button' '* - Snipdeck' | ForEach-Object { Format-AutoShort $_.Name 30 }) -join '; ')"
            Send-AutoKeys @('Ctrl+K'); Wait-Auto 600; Send-AutoTyped 'manage lists'; Wait-Auto 600; Send-AutoKeys @('Enter')
        }
        $lists = Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Manage lists*' -TimeoutMs 6000
        if (-not $lists) { $null = Save-TrialShot 'no-manage-lists'; throw 'Manage lists did not open' }
        $null = Set-AutoForeground $lists.Hwnd; Wait-Auto 800
        $r = Get-AutoFrameRect $lists.Hwnd
        $before = Save-TrialShot 'contrast-0' $r
        $seen = 0; $why = @()
        for ($i = 1; $i -le 6; $i++) {
            Send-AutoKeys @('Tab'); Wait-Auto 500
            $now = Save-TrialShot "contrast-$i" $r
            $strong = 0
            for ($y = 2; $y -lt ($r.B - $r.T - 2); $y += 3) { for ($x = 2; $x -lt ($r.R - $r.L - 2); $x += 3) {
                $p = Get-AutoPixel $before $x $y; $q = Get-AutoPixel $now $x $y
                if ($p -and $q -and [Math]::Abs((Get-AutoLuminance $p) - (Get-AutoLuminance $q)) -gt 90) { $strong++ }
            } }
            $why += $strong
            if ($strong -ge 20) { $seen++ }
            $before = $now
        }
        return Resolve-AutoChecks @(New-AutoCheck 'each Tab moves a mark that stands out' ($seen -eq 6) "strongly changed points per Tab: $($why -join ', ')")
    } finally { $null = [Trial]::Contrast($false, 'High Contrast Black'); Wait-Auto 3000; Close-RcWindows $Ctx }
}

# Narrator puts the last thing it said on the clipboard with Narrator+Ctrl+X.
function Get-TrialSpoken {
    Set-AutoClipboard 'NOTHING'
    $n = [SnipAuto.Native]
    foreach ($k in 0x2D, 0xA2, 0x58) { [void]$n::Key($k, $false); Invoke-AutoSleep 40 }
    foreach ($k in 0x58, 0xA2, 0x2D) { [void]$n::Key($k, $true); Invoke-AutoSleep 40 }
    Wait-Auto 700
    return (Get-AutoClipboard)
}

function Invoke-TrialNarrator($Ctx) {
    $home1 = 'HKCU:\Software\Microsoft\Narrator\NarratorHome'
    $null = New-Item -Path $home1 -Force; Set-ItemProperty $home1 AutoStart 0 -Type DWord
    $null = Set-RcPanel $Ctx $false
    $null = Enter-RcNotepad $Ctx
    Send-AutoKeys @('Win+Ctrl+Enter')
    for ($i = 0; $i -lt 30 -and -not (Get-Process Narrator -ErrorAction SilentlyContinue); $i++) { Wait-Auto 500 }
    if (-not (Get-Process Narrator -ErrorAction SilentlyContinue)) { throw 'Narrator did not start' }
    try {
        Wait-Auto 8000
        foreach ($w in @(Get-AutoWindows -TitleLike '*Narrator*')) { Write-Host "  [trial] Narrator window '$($w.Title)' ($($w.Class))"; if ($w.Class -eq '#32770') { Write-Host "  [trial] it holds: $(@(Get-AutoUiaElements $w.Hwnd 40 | ForEach-Object { "$($_.Type) '$($_.Name)'" }) -join '; ')"; $null = Set-AutoForeground $w.Hwnd; Wait-Auto 500; Send-AutoKeys @('Enter'); Wait-Auto 1000; Write-Host "  [trial] after Enter it is there: $([bool]@(Get-AutoWindows | Where-Object { $_.Hwnd -eq $w.Hwnd }).Count)" } elseif ($w.Class -ne 'Shell_TrayWnd') { Close-AutoWindow $w.Hwnd } }
        Wait-Auto 1500
        $null = Enter-RcNotepad $Ctx
        Send-AutoKeys @('Ctrl+Shift+Space'); Wait-Auto 2500
        $said = @("on opening: $(Get-TrialSpoken)")
        Send-AutoTyped 'check'; Wait-Auto 2000
        $said += "after typing: $(Get-TrialSpoken)"
        Send-AutoKeys @('Down'); Wait-Auto 2000; $one = "$(Get-TrialSpoken)"
        Send-AutoKeys @('Down'); Wait-Auto 2000; $two = "$(Get-TrialSpoken)"
        $null = Save-TrialShot 'narrator'
        $said += "Down: $one"; $said += "Down: $two"
        $said | ForEach-Object { Write-Host "  [trial] Narrator said $_" }
        Send-AutoKeys @('Esc')
        return Resolve-AutoChecks @(
            New-AutoCheck 'the search box is read' ($said[0] -match 'earch') $said[0]
            New-AutoCheck 'the first Down reads a result' ($one -match 'Check') $one
            New-AutoCheck 'the second Down reads another result' ($two -match 'Check' -and $two -cne $one) $two)
    } finally { Send-AutoKeys @('Win+Ctrl+Enter'); Wait-Auto 2000; Get-Process Narrator -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue }
}

# The answer for a step that asks a person: 'p' or 'f' when the machine could really tell, else 's'.
function Get-TrialPersonAnswer($SpikeDef, $T) {
    $fn = $script:TrialPeople["$($T.id)"]
    if (-not $fn) { return 's' }
    $script:AutoState.Deadline = (Get-Date).AddSeconds(900)
    try { $r = & $fn (New-AutoCtx $SpikeDef $T) } catch { $r = New-AutoResult 'unsure' "stopped: $($_.Exception.Message) $($_.InvocationInfo.PositionMessage)" }
    $r = @($r)[-1]
    try { $null = Test-TrialFrozen (New-AutoCtx $SpikeDef $T) "after step $($T.id)" } catch { Write-Host "  [trial] frozen? $_" }
    Clear-AutoModifiers
    Write-Host "  [trial] PERSON STEP $($T.id): $($r.status): $($r.evidence)"
    Add-Content -LiteralPath (Join-Path $RepoRoot 'spikes-results\people.txt') "$($T.id) | $($r.status) | $($r.evidence)"
    return $(if ($r.status -eq 'pass') { 'p' } elseif ($r.status -eq 'fail') { 'f' } else { 's' })
}
