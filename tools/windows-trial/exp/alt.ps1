# Trial only: which way of sending "erase the trigger, then Ctrl+V" does Windows 11's Notepad take?
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
$out = Join-Path $root 'trial-out'
$null = New-Item -ItemType Directory -Force -Path $out
. (Join-Path $root 'tools\windows-test\auto\primitives.ps1')
. (Join-Path $root 'tools\windows-test\auto\lib.ps1')
$null = Initialize-AutoPrimitives $out
Get-Process WWAHost, CloudExperienceHostBroker, UserOOBEBroker, wsl -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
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
  [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint vk);
  public static string OnHotkey = ""; public static int Hot;
  // Ctrl+Alt+C as a global shortcut, as Snipdeck has it: the front window never sees the C go down.
  public static void Shortcut() { var t = new Thread(() => { if (!RegisterHotKey(IntPtr.Zero, 1, 0x4003, 0x43)) { Hot = -1000; return; }
      MSG m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) { if (m.m == 0x312) { Hot++; if (OnHotkey != "") Run(OnHotkey); } } }); t.IsBackground = true; t.Start(); Thread.Sleep(500); }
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
"Notepad: $((Get-Process -Name Notepad -ErrorAction SilentlyContinue | Select-Object -First 1).Path), window class $($w.ClassName)"
[Exp]::Shortcut()
$variants = [ordered]@{
    'nothing'                         = ''
    'mask E8'                         = 'xE8+ xE8-'
    'mask FF'                         = 'xFF+ xFF-'
    'mask 07'                         = 'x07+ x07-'
    'right Ctrl tap'                  = 'xA3+ xA3-'
    'Shift tap'                       = 'xA0+ xA0-'
    'F24 tap'                         = 'x87+ x87-'
    'mask E8, let go of Alt'          = 'xE8+ xE8- xA4-'
    'let go of Ctrl, mask, Alt'       = 'xA2- xE8+ xE8- xA4-'
    'let go of Alt'                   = 'xA4-'
}
$press = @{ 'Ctrl+Alt+C, Alt first' = 'xA2+ |20 xA4+ |20 x43+ |60 x43- |40 xA4- |30 xA2-'; 'Ctrl+Alt+C, Ctrl first' = 'xA2+ |20 xA4+ |20 x43+ |60 x43- |40 xA2- |30 xA4-' }
foreach ($way in $press.Keys) {
    "`n== $way =="
    foreach ($name in $variants.Keys) {
        [Exp]::OnHotkey = $variants[$name]
        $seen = @{}; $before = [Exp]::Hot
        for ($i = 0; $i -lt 5; $i++) {
            $null = Set-AutoForeground $w.Hwnd; Start-Sleep -Milliseconds 200
            [Exp]::Run('x1B+ x1B- |100 x1B+ x1B- |100 xA2+ x41+ x41- |20 xA2- |50 x2E+ x2E- |150')
            Send-AutoTyped 'word'
            Start-Sleep -Milliseconds 150
            [Exp]::Run('xA2+ x41+ x41- |20 xA2-')
            Set-Clipboard 'OLD'; Start-Sleep -Milliseconds 200
            [Exp]::Run($press[$way])
            Start-Sleep -Milliseconds 100
            [Exp]::Run('C+ x43+ x43- C-')
            Start-Sleep -Milliseconds 500
            $t = "clip $(Get-Clipboard), text $((Get-AutoEditText $w.Hwnd).Text)"
            $seen[$t] = 1 + [int]$seen[$t]
        }
        '{0,-34} {1}  (shortcut fired {2})' -f $name, (($seen.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Value)x '$($_.Key)'" }) -join '  '), ([Exp]::Hot - $before)
    }
}
