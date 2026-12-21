# Live probes for Windows-only Strongbox features.
# Uses made-up strings only. Does not lock the workstation or sleep the PC.

$ErrorActionPreference = "Stop"

Write-Host "=== OS ==="
Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber | Format-List

Write-Host "=== DPAPI / Hello / clipboard live Rust probes ==="
Write-Host "Run: cargo test --locked --test windows_live -- --nocapture --test-threads=1"

if (-not ("StrongboxWin32" -as [type])) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class StrongboxWin32 {
    [DllImport("user32.dll")]
    public static extern bool GetWindowDisplayAffinity(IntPtr hWnd, out uint dwAffinity);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
}
"@
}

Write-Host "=== Capture exclusion ==="
$proc = Get-Process strongbox -ErrorAction SilentlyContinue | Select-Object -First 1
$hwnd = if ($proc) { $proc.MainWindowHandle } else { [IntPtr]::Zero }
if ($hwnd -eq [IntPtr]::Zero) {
    $hwnd = [StrongboxWin32]::FindWindow($null, "Strongbox")
}
if ($hwnd -eq [IntPtr]::Zero) {
    Write-Host "STRONGBOX_WINDOW_NOT_FOUND"
} else {
    $affinity = [uint32]0
    $ok = [StrongboxWin32]::GetWindowDisplayAffinity($hwnd, [ref]$affinity)
    Write-Host ("HWND={0} GetWindowDisplayAffinity_ok={1} affinity=0x{2:X}" -f $hwnd, $ok, $affinity)
    if ($affinity -eq 0x11) {
        Write-Host "WDA_EXCLUDEFROMCAPTURE_ACTIVE"
    } elseif ($affinity -eq 0x1) {
        Write-Host "WDA_MONITOR_FALLBACK_ACTIVE"
    } else {
        Write-Host "CAPTURE_EXCLUSION_NOT_ACTIVE"
    }
}
