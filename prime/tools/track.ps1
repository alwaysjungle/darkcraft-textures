# tools/track.ps1: the R1 clean-track check (tools/heavy.sh --track, tools/gate.sh G3/G7). Samples the PC for
# -Seconds (10) and prints ONE line, then exits 0 CLEAN / 1 LOADED:
#   TRACK CLEAN|LOADED out_cpu N% (total N%, ours N%) out_gpu N% (util N%, ours N%) Ns | culprits: ... | gpu mem: ...
# out_cpu: CPU of every process outside -Root's tree (our heavy job and everything it started) and this script,
# in % of all logical CPUs (Get-Process CPU-time deltas). out_gpu: nvidia-smi utilization.gpu (1 Hz) minus our
# processes' 3D/compute engine share (GPU Engine counters). LOADED when out_cpu > -CpuMax (20) or out_gpu > -GpuMax (15).
# Culprits: the top outside processes by CPU + GPU, "<name>#<pid> cpu N% gpu N% "<command line>"". gpu mem: the
# per-process GPU memory of compute apps (nvidia-smi --query-compute-apps). READ-ONLY: it never stops, kills or
# touches another process (the user's own Blender renders share this PC); it only stops the nvidia-smi it started.
# -Vram <file>: VRAM sampler instead: every 2 s appends "unix_s,pid,dedicated_MB" (GPU Process Memory counter) for
# the first -Name process it sees, until that process is gone (or -MaxSeconds).
param([int]$Seconds = 10, [int]$Root = 0, [double]$CpuMax = 20, [double]$GpuMax = 15,
      [string]$Vram = '', [string]$Name = 'worldplanner', [int]$MaxSeconds = 3600)
$ErrorActionPreference = 'SilentlyContinue'
function UnixNow { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() / 1000.0 }

if ($Vram) {
  $t0 = Get-Date; $id = 0
  while (((Get-Date) - $t0).TotalSeconds -lt $MaxSeconds) {
    if ($id -eq 0) { $p = Get-Process -Name $Name | Select-Object -First 1; if ($p) { $id = $p.Id } }
    elseif (-not (Get-Process -Id $id)) { break }
    if ($id -ne 0) {
      $s = (Get-Counter "\GPU Process Memory(pid_$($id)_*)\Dedicated Usage").CounterSamples | Measure-Object CookedValue -Sum
      if ($s -and $s.Count -gt 0) { Add-Content -Path $Vram -Value ('{0:F3},{1},{2:F1}' -f (UnixNow), $id, ($s.Sum / 1MB)) }
    }
    Start-Sleep -Seconds 2
  }
  exit 0
}

$n = [Environment]::ProcessorCount
$procs = @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine)
$info = @{}; $kids = @{}
foreach ($p in $procs) {
  $id = [int]$p.ProcessId; $pp = [int]$p.ParentProcessId; $info[$id] = $p
  if (-not $kids.ContainsKey($pp)) { $kids[$pp] = New-Object System.Collections.ArrayList }
  [void]$kids[$pp].Add($id)
}
# ours: this script and the tree under -Root (the heavy job's bash)
$ours = @{}; $ours[$PID] = 1
$stack = New-Object System.Collections.Stack
if ($Root -gt 0) { $stack.Push($Root) }
while ($stack.Count -gt 0) {
  $q = $stack.Pop()
  if ($ours.ContainsKey($q) -and $q -ne $Root) { continue }
  $ours[$q] = 1
  if ($kids.ContainsKey($q)) { foreach ($c in $kids[$q]) { if ($c -ne $q -and -not $ours.ContainsKey($c)) { $stack.Push($c) } } }
}

$cpu0 = @{}; foreach ($p in Get-Process) { $cpu0[$p.Id] = $p.TotalProcessorTime.TotalSeconds }
$t0 = Get-Date
$tmp = [IO.Path]::GetTempFileName()
$smi = Start-Process -FilePath nvidia-smi -ArgumentList '--query-gpu=utilization.gpu', '--format=csv,noheader,nounits', '-lms', '1000' -RedirectStandardOutput $tmp -WindowStyle Hidden -PassThru
if ($smi) { $ours[$smi.Id] = 1 }
$gs = @(Get-Counter '\GPU Engine(*)\Utilization Percentage' -SampleInterval 2 -MaxSamples ([Math]::Max(1, [int]($Seconds / 2))))
if ($gs.Count -eq 0) { Start-Sleep -Seconds $Seconds }
if ($smi) { Stop-Process -Id $smi.Id -Force }
$dt = [Math]::Max(1.0, ((Get-Date) - $t0).TotalSeconds)

$cpu = @{}
foreach ($p in Get-Process) {
  if ($p.Id -eq 0) { continue }
  $a = 0.0; if ($cpu0.ContainsKey($p.Id)) { $a = $cpu0[$p.Id] }
  $cpu[$p.Id] = [Math]::Max(0.0, $p.TotalProcessorTime.TotalSeconds - $a) / $dt / $n * 100.0
}
$gp = @{}
foreach ($set in $gs) {
  foreach ($s in $set.CounterSamples) {
    if ($s.InstanceName -match 'pid_(\d+)_.*engtype_(3d|compute)') { $k = [int]$matches[1]; $gp[$k] = [double]$gp[$k] + $s.CookedValue / $gs.Count }
  }
}
$u = @(Get-Content $tmp | Where-Object { $_ -match '^\s*\d+' } | ForEach-Object { [double]$_.Trim() })
Remove-Item $tmp
$gpuTot = -1.0; if ($u.Count -gt 0) { $gpuTot = ($u | Measure-Object -Average).Average }
$gpuOurs = 0.0; foreach ($k in $gp.Keys) { if ($ours.ContainsKey($k)) { $gpuOurs += $gp[$k] } }
$gpuOut = [Math]::Max(0.0, $gpuTot - $gpuOurs)
$cpuTot = 0.0; $cpuOurs = 0.0
foreach ($k in $cpu.Keys) { $cpuTot += $cpu[$k]; if ($ours.ContainsKey($k)) { $cpuOurs += $cpu[$k] } }
$cpuOut = $cpuTot - $cpuOurs

$cand = @{}
foreach ($k in $cpu.Keys) { if (-not $ours.ContainsKey($k) -and $cpu[$k] -ge 2) { $cand[$k] = [double]$cpu[$k] + [double]$gp[$k] } }
foreach ($k in $gp.Keys) { if (-not $ours.ContainsKey($k) -and $gp[$k] -ge 3) { $cand[$k] = [double]$cpu[$k] + [double]$gp[$k] } }
$cul = @($cand.Keys | Sort-Object { - $cand[$_] } | Select-Object -First 4 | ForEach-Object {
  $i = $info[$_]; $nm = '?'; $cl = ''
  if ($i) { $nm = $i.Name; if ($i.CommandLine) { $cl = ($i.CommandLine -replace '\s+', ' ').Trim() } }
  if ($cl.Length -gt 110) { $cl = $cl.Substring(0, 40) + ' ... ' + $cl.Substring($cl.Length - 65) }
  '{0}#{1} cpu {2:F0}% gpu {3:F0}% "{4}"' -f $nm, $_, [double]$cpu[$_], [double]$gp[$_], $cl
})
$ca = @(& nvidia-smi --query-compute-apps=pid,process_name,used_memory --format=csv,noheader 2>$null | Where-Object { $_ -match ',' } | ForEach-Object {
  $f = $_ -split ',\s*'; '{0}#{1} {2}' -f (Split-Path $f[1] -Leaf), $f[0].Trim(), $f[2].Trim()
})
$st = 'CLEAN'; if ($cpuOut -gt $CpuMax -or $gpuOut -gt $GpuMax) { $st = 'LOADED' }
$cs = 'none'; if ($cul.Count -gt 0) { $cs = $cul -join '; ' }
$cm = 'no compute apps'; if ($ca.Count -gt 0) { $cm = $ca -join '; ' }
'TRACK {0} out_cpu {1:F0}% (total {2:F0}%, ours {3:F0}%) out_gpu {4:F0}% (util {5:F0}%, ours {6:F0}%) {7:F0}s | culprits: {8} | gpu mem: {9}' -f $st, $cpuOut, $cpuTot, $cpuOurs, $gpuOut, $gpuTot, $gpuOurs, $dt, $cs, $cm
if ($st -eq 'LOADED') { exit 1 }
exit 0
