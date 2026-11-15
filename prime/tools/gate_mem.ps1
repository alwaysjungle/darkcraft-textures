# tools/gate.sh: peak working set of the given exe while it runs (gate 3 RAM)
param([string]$Exe, [int]$Secs = 900)
$max = 0; $seen = $false; $t0 = Get-Date
while (((Get-Date) - $t0).TotalSeconds -lt $Secs) {
  $p = Get-CimInstance Win32_Process -Filter "name='worldplanner.exe'" | Where-Object { $_.ExecutablePath -eq $Exe }
  if ($p) { $seen = $true; $ws = ($p | Measure-Object WorkingSetSize -Sum).Sum; if ($ws -gt $max) { $max = $ws } }
  elseif ($seen) { break }
  Start-Sleep -Milliseconds 1000
}
"peak working set: {0:F0} MB" -f ($max / 1MB)
