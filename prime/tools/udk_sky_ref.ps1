# udk_sky_ref.ps1 - capture UDK 3's four time-of-day template skies as World Planner sky reference
# (user 2026-11-05: "i also love the way their sky looks for all times of day").
# Starts a SECOND UDK editor per template (the user's open editor and map are never touched), aims the viewport with
# BugItGo (UE3 rotator units, 16384 = 90 deg), PrintWindow-grabs the main frame, then closes that instance.
#   powershell -File tools/udk_sky_ref.ps1 [-Tods Morning,MidDay,Afternoon,Night]
# out: docs/ui_ref/sky_<tod>_<yawdeg>.png (+ _up for a 40 deg look-up), docs/ui_ref/sky_log.txt
param([string[]]$Tods = @("Morning", "MidDay", "Afternoon", "Night"))
Add-Type -Path "D:\UDK\CastleWork\tools\Win.cs" -ErrorAction SilentlyContinue
Add-Type @"
using System; using System.Runtime.InteropServices;
public class SW {
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RR r);
  public struct RR { public int L, T, R, B; }
}
"@
Add-Type -AssemblyName System.Drawing
$EXE = "D:\UDK\Custom\Binaries\Win64\UDK.exe"
$dir = Join-Path $PSScriptRoot "..\docs\ui_ref"; New-Item -ItemType Directory -Force $dir | Out-Null
$log = Join-Path $dir "sky_log.txt"; "start $(Get-Date -Format HH:mm:ss)" | Set-Content $log
function L($s) { $s | Add-Content $log; $s }

function MainWin($id, $match) {
  foreach ($h in [W]::Tops([uint32]$id)) { if ([W]::Txt($h) -match $match) { return $h } }
  return $null
}
function EditBox($main) {
  $best = $null; $by = -1
  foreach ($k in [W]::Kids($main)) {
    if ([W]::Cls($k) -ne 'ComboBox' -or -not [W]::IsWindowVisible($k)) { continue }
    $r = New-Object W+RECT; [void][W]::GetWindowRect($k, [ref]$r)
    if ($r.L -lt 60 -and $r.T -gt $by) { $by = $r.T; $best = $k }
  }
  if (-not $best) { return $null }
  return ([W]::Kids($best) | Where-Object { [W]::Cls($_) -eq 'Edit' } | Select-Object -First 1)
}
function Send($edit, $c) {
  [void][W]::SendMessage($edit, 0x000C, [IntPtr]::Zero, $c)
  [void][W]::SendMessage($edit, 0x0100, [IntPtr]0x0D, [IntPtr]0x001C0001)
  [void][W]::SendMessage($edit, 0x0102, [IntPtr]0x0D, [IntPtr]0x001C0001)
  [void][W]::SendMessage($edit, 0x0101, [IntPtr]0x0D, [IntPtr]0xC01C0001)
}
function Grab($h, $name) {
  $r = New-Object SW+RR; [void][SW]::GetWindowRect($h, [ref]$r)
  $w = $r.R - $r.L; $hh = $r.B - $r.T
  $bmp = New-Object System.Drawing.Bitmap $w, $hh; $g = [System.Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
  [void][SW]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $g.Dispose()
  $out = Join-Path $dir "$name.png"; $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
  L ("  {0} {1}x{2}" -f $name, $w, $hh)
}

foreach ($tod in $Tods) {
  $p = Start-Process $EXE -ArgumentList "editor Template_$tod -d3d11 -FORCELOGFLUSH -NOPAUSE" -PassThru
  try { $p.PriorityClass = 'BelowNormal' } catch {}
  $main = $null
  for ($i = 0; $i -lt 90 -and -not $main; $i++) { Start-Sleep 2; $main = MainWin $p.Id "Template_$tod" }
  if (-not $main) { L "FAIL $tod : no editor window after 180 s"; try { Stop-Process -Id $p.Id -Force } catch {}; continue }
  Start-Sleep 8                                                # shaders/streaming settle
  $edit = EditBox $main
  if (-not $edit) { L "FAIL $tod : no command box"; Stop-Process -Id $p.Id -Force; continue }
  L "$tod pid $($p.Id)"
  foreach ($yaw in 0, 90, 180, 270) {
    Send $edit ("BugItGo 0 0 420 900 {0} 0" -f [int]($yaw * 16384 / 90)); Start-Sleep 3
    Grab $main ("sky_{0}_{1}" -f $tod, $yaw)
  }
  Send $edit "BugItGo 0 0 420 7300 0 0"; Start-Sleep 3; Grab $main ("sky_{0}_up" -f $tod)
  Stop-Process -Id $p.Id -Force; Start-Sleep 4
}
L "done $(Get-Date -Format HH:mm:ss)"
