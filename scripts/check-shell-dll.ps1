# Loads the Explorer menu DLL the way Explorer does and checks its two COM entry points.
# Usage: scripts/check-shell-dll.ps1 <path to snipdeck_shell.dll>
param([Parameter(Mandatory = $true)][string]$Dll)
$ErrorActionPreference = 'Stop'
$full = (Resolve-Path -LiteralPath $Dll).Path
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ShellDllProbe {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr LoadLibraryW(string path);
    [DllImport("kernel32.dll", CharSet = CharSet.Ansi, SetLastError = true)]
    public static extern IntPtr GetProcAddress(IntPtr module, string name);
    [DllImport("kernel32.dll")]
    public static extern bool FreeLibrary(IntPtr module);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)]
    public delegate int CanUnload();
}
'@
$module = [ShellDllProbe]::LoadLibraryW($full)
if ($module -eq [IntPtr]::Zero) { throw "LoadLibrary failed for $full (error $([Runtime.InteropServices.Marshal]::GetLastWin32Error()))" }
foreach ($name in 'DllGetClassObject', 'DllCanUnloadNow') {
    if ([ShellDllProbe]::GetProcAddress($module, $name) -eq [IntPtr]::Zero) { throw "$full does not export $name" }
}
# Nothing was created, so the DLL must say it can be unloaded (S_OK = 0).
$proc = [ShellDllProbe]::GetProcAddress($module, 'DllCanUnloadNow')
$can = [Runtime.InteropServices.Marshal]::GetDelegateForFunctionPointer($proc, [ShellDllProbe+CanUnload])
$hr = $can.Invoke()
if ($hr -ne 0) { throw "DllCanUnloadNow returned $hr with no object alive, expected S_OK (0)" }
[void][ShellDllProbe]::FreeLibrary($module)
Write-Output "ok: $full loads and exports DllGetClassObject and DllCanUnloadNow"
