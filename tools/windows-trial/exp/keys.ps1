# Trial only: which way of sending "erase the trigger, then Ctrl+V" does Windows 11's Notepad take?
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
$out = Join-Path $root 'trial-out'
$null = New-Item -ItemType Directory -Force -Path $out
. (Join-Path $root 'tools\windows-test\auto\primitives.ps1')
. (Join-Path $root 'tools\windows-test\auto\lib.ps1')
$null = Initialize-AutoPrimitives $out
Get-Process WWAHost, CloudExperienceHostBroker, UserOOBEBroker, wsl, SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Threading;
public static class Exp {
  [StructLayout(LayoutKind.Sequential)] public struct KI { public ushort vk; public ushort scan; public uint flags; public uint time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit)] public struct U { [FieldOffset(0)] public KI ki; [FieldOffset(0)] public long a; [FieldOffset(24)] public long b; }
  [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public U u; }
  [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] i, int size);
  [DllImport("user32.dll")] static extern uint MapVirtualKeyW(uint a, uint b);
  delegate IntPtr Proc(int c, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr SetWindowsHookExW(int id, Proc p, IntPtr m, uint t);
  [DllImport("user32.dll")] static extern IntPtr CallNextHookEx(IntPtr h, int c, IntPtr w, IntPtr l);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern IntPtr GetModuleHandleW(string n);
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w; public IntPtr l; public uint t; public int x; public int y; }
  [DllImport("user32.dll")] static extern int GetMessageW(out MSG m, IntPtr h, uint a, uint b);
  static Proc keep; public static int Seen;
  public static void Hook() { var t = new Thread(() => { keep = (c, w, l) => { Seen++; return CallNextHookEx(IntPtr.Zero, c, w, l); };
      SetWindowsHookExW(13, keep, GetModuleHandleW(null), 0); MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) {} }); t.IsBackground = true; t.Start(); Thread.Sleep(500); }
  static INPUT K(ushort vk, bool up) { var i = new INPUT(); i.type = 1; i.u.ki.vk = vk; i.u.ki.scan = (ushort)MapVirtualKeyW(vk, 0); i.u.ki.flags = up ? 2u : 0u; return i; }
  static void Flush(List<INPUT> q) { if (q.Count > 0) { SendInput((uint)q.Count, q.ToArray(), Marshal.SizeOf(typeof(INPUT))); q.Clear(); } }
  // B = Backspace, C+ C- = Ctrl, V+ V-, S+ S- = Shift, I+ I- = Insert, |n = send what is queued, then wait n ms
  public static void Run(string s) { var q = new List<INPUT>(); foreach (var t in s.Split(' ')) {
      if (t[0] == 'x') { q.Add(K(Convert.ToUInt16(t.Substring(1, 2), 16), t[3] == '-')); }
      else if (t == "B") { q.Add(K(8, false)); q.Add(K(8, true)); }
      else if (t[0] == '|') { Flush(q); int n = int.Parse(t.Substring(1)); if (n > 0) Thread.Sleep(n); }
      else { ushort vk = t[0] == 'C' ? (ushort)0xA2 : t[0] == 'S' ? (ushort)0xA0 : t[0] == 'V' ? (ushort)0x56 : (ushort)0x43; q.Add(K(vk, t[1] == '-')); } } Flush(q); }
}
'@
$file = Join-Path $out 'exp-keys.txt'
[IO.File]::WriteAllText($file, '')
$notepadExe = (Get-Command notepad.exe).Source
Start-Process $notepadExe "`"$file`""
$w = Wait-AutoWindow -TitleLike '*exp-keys*' -TimeoutMs 20000
if (-not $w) { throw 'no Notepad' }
Start-Sleep -Seconds 3
# Windows Search or the Start menu may be open on a new machine, and would take every key.
[Exp]::Run('x1B+ x1B- |300 x1B+ x1B- |300')
"Notepad: $((Get-Process -Name Notepad -ErrorAction SilentlyContinue | Select-Object -First 1).Path), window class $($w.Class)"
Set-Clipboard 'PASTED'
$variants = [ordered]@{
    'chord alone'                      = 'C+ V+ V- C-'
    'as Snipdeck: 3 erase + chord'     = 'B B B C+ V+ V- C-'
    '1 erase + chord'                  = 'B C+ V+ V- C-'
    'erase, next call chord'           = 'B B B |0 C+ V+ V- C-'
    'erase, 10 ms, chord'              = 'B B B |10 C+ V+ V- C-'
    'erase, 30 ms, chord'              = 'B B B |30 C+ V+ V- C-'
    'erase, 100 ms, chord'             = 'B B B |100 C+ V+ V- C-'
    'erase + chord, Ctrl up 10 ms on'  = 'B B B C+ V+ V- |10 C-'
    'erase + chord, Ctrl up 30 ms on'  = 'B B B C+ V+ V- |30 C-'
    'erase + chord, Ctrl up 100 ms on' = 'B B B C+ V+ V- |100 C-'
    '3 erase, Ctrl 30 ms, V'           = 'B B B C+ |30 V+ V- C-'
    '3 erase, 30 ms, Ctrl 30 ms, V'    = 'B B B |30 C+ |30 V+ V- C-'
    '20 erase + chord'                 = (('B ' * 20) + 'C+ V+ V- C-')
    '20 erase, 30 ms, chord'           = (('B ' * 20) + '|30 C+ V+ V- C-')
    '20 erase + chord, Ctrl up 30 on'  = (('B ' * 20) + 'C+ V+ V- |30 C-')
}
foreach ($round in @('with a keyboard hook')) {
    if ($round -like 'with*') { [Exp]::Hook() }
    "`n== $round =="
    foreach ($name in $variants.Keys) {
        $seen = @{}
        for ($i = 0; $i -lt 8; $i++) {
            $typed = ''
            for ($try = 0; $try -lt 4 -and $typed -ne 'abcdefghijklmnopqrstuvw'; $try++) {
                $null = Set-AutoForeground $w.Hwnd; Start-Sleep -Milliseconds 200
                $f = Get-AutoForeground
                if ($f.Hwnd -ne $w.Hwnd) { "  in front: '$($f.Title)' ($($f.Class))"; [Exp]::Run('x1B+ x1B- |300'); Get-Process SystemSettings, wsl -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; continue }
                [Exp]::Run('x1B+ x1B- |100 xA2+ x41+ x41- |20 xA2- |50 x2E+ x2E- |150')
                Send-AutoTyped 'abcdefghijklmnopqrstuvw'
                Start-Sleep -Milliseconds 300
                $typed = (Get-AutoEditText $w.Hwnd).Text
            }
            if ($typed -ne 'abcdefghijklmnopqrstuvw') { "  not typed: '$typed'"; continue }
            [Exp]::Run($variants[$name])
            Start-Sleep -Milliseconds 700
            $t = (Get-AutoEditText $w.Hwnd).Text
            $seen["$t"] = 1 + [int]$seen["$t"]
        }
        '{0,-34} {1}' -f $name, (($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x '$($_.Key)'" }) -join '  ')
    }
}
