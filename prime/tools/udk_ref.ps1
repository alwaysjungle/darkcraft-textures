# udk_ref.ps1 - grab the running UDK 3 editor's windows as UI reference (user: "i love the ui of UDK 3 ... co-opt it ... refer to it at any time").
#   powershell -File tools/udk_ref.ps1 [-Name tag] [-Front]
# Writes docs/ui_ref/udk_<tag>_<n>.png for every visible top-level UDK window (main frame, Content Browser, Properties, ...).
# PrintWindow grabs windows even when covered; -Front also restores/raises the main frame.
param([string]$Name = "now", [switch]$Front)
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class UW {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public struct RECT { public int L, T, R, B; }
}
"@
Add-Type -AssemblyName System.Drawing
$p = Get-Process UDK -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { "UDK not running: start D:\UDK\Custom\Binaries\Win64\UDK.exe editor"; exit 1 }
$main = $p.MainWindowHandle
if ($Front -and $main -ne 0) {
  if ([UW]::IsIconic($main)) { [UW]::ShowWindow($main, 9) | Out-Null }
  [UW]::SetForegroundWindow($main) | Out-Null; Start-Sleep -Milliseconds 700
}
$wins = New-Object System.Collections.ArrayList
$cb = [UW+EnumProc] { param($h, $l) $id = 0; [UW]::GetWindowThreadProcessId($h, [ref]$id) | Out-Null
  if ($id -eq $p.Id -and [UW]::IsWindowVisible($h)) { [void]$wins.Add($h) }; return $true }
[UW]::EnumWindows($cb, [IntPtr]::Zero) | Out-Null
$dir = Join-Path $PSScriptRoot "..\docs\ui_ref"; New-Item -ItemType Directory -Force $dir | Out-Null
$n = 0
foreach ($h in $wins) {
  $r = New-Object UW+RECT; [UW]::GetWindowRect($h, [ref]$r) | Out-Null
  $w = $r.R - $r.L; $hh = $r.B - $r.T; if ($w -lt 200 -or $hh -lt 120) { continue }
  $t = New-Object System.Text.StringBuilder 256; [UW]::GetWindowText($h, $t, 256) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap $w, $hh; $g = [System.Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
  [UW]::PrintWindow($h, $dc, 2) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
  $out = Join-Path $dir ("udk_{0}_{1}.png" -f $Name, $n); $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
  "{0}  {1}x{2}  '{3}'" -f (Resolve-Path $out), $w, $hh, $t.ToString(); $n++
}
