# Сколько Saar занимает со всеми своими процессами: память (как в «Диспетчере задач») и процессор. Подключается из частей light,
# lightgame и hear; Say — оттуда, $script:p — запущенный Saar, $script:ver — подпись в строке.
# Saar и все его потомки (страницы, видео, сеть — это процессы WebView2).
function Family($root) {
  $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, CommandLine, KernelModeTime, UserModeTime)
  $list = New-Object System.Collections.Generic.List[object]
  $list.Add(($all | Where-Object { $_.ProcessId -eq $root }))
  for ($i = 0; $i -lt $list.Count; $i++) { foreach ($q in $all) { if ($q.ParentProcessId -eq $list[$i].ProcessId -and $q.ProcessId -ne $q.ParentProcessId) { $list.Add($q) } } }
  $dwm = $all | Where-Object { $_.Name -eq 'dwm.exe' } | Select-Object -First 1
  return @{ list = $list; dwm = $dwm }
}
function Kind($q) {
  if ($q.Name -eq 'saar.exe') { return 'saar' }
  $c = "$($q.CommandLine)"
  if ($c -match '--type=renderer') { return 'page' }
  if ($c -match '--type=gpu-process') { return 'gpu' }
  if ($c -match '--utility-sub-type=([\w.]+)') { return ($Matches[1] -split '\.')[-1] }
  if ($c -match 'crashpad') { return 'crash' }
  if ($q.Name -eq 'msedgewebview2.exe') { return 'browser' }
  return $q.Name
}
# Замер: $secs секунд ничего не трогать. МБ — своя память, % — от одного ядра, переключения потоков в секунду — сколько раз будит процессор.
$script:rows = @()
function Cost($what, $secs) {
  $a = Family $script:p.Id
  $sa = Switches ($a.list | ForEach-Object { $_.ProcessId })
  $t = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep $secs
  $b2 = Family $script:p.Id; $s = $t.Elapsed.TotalSeconds
  $sb = Switches ($b2.list | ForEach-Object { $_.ProcessId })
  $mem = @{}; Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate, PrivateBytes | ForEach-Object { $mem["$($_.IDProcess)"] = $_ }
  $was = @{}; foreach ($q in $a.list) { $was["$($q.ProcessId)"] = $q.KernelModeTime + $q.UserModeTime }
  $parts = foreach ($q in $b2.list) {
    $cpu = ($q.KernelModeTime + $q.UserModeTime - [double]($was["$($q.ProcessId)"] ?? 0)) / 1e5 / $s
    $m = $mem["$($q.ProcessId)"]
    [pscustomobject]@{ kind = (Kind $q); mb = [Math]::Round($m.WorkingSetPrivate / 1MB, 1); commit = [Math]::Round($m.PrivateBytes / 1MB, 1); cpu = [Math]::Round($cpu, 2) }
  }
  $dwm = ($b2.dwm.KernelModeTime + $b2.dwm.UserModeTime - $a.dwm.KernelModeTime - $a.dwm.UserModeTime) / 1e5 / $s
  $row = [pscustomobject]@{ ver = $script:ver; what = $what; mb = [Math]::Round(($parts | Measure-Object mb -Sum).Sum); commit = [Math]::Round(($parts | Measure-Object commit -Sum).Sum)
    cpu = [Math]::Round(($parts | Measure-Object cpu -Sum).Sum, 2); wakes = [Math]::Round(($sb - $sa) / $s); dwm = [Math]::Round($dwm, 2); count = @($parts).Count }
  $script:rows += $row
  Say ("{0} {1}: {2} МБ (выделено {3}), процессор {4} %, переключений {5}/с, dwm {6} %, процессов {7}" -f $row.ver, $what, $row.mb, $row.commit, $row.cpu, $row.wakes, $row.dwm, $row.count)
  Say ("   " + (($parts | Sort-Object mb -Descending | ForEach-Object { "$($_.kind) $($_.mb)/$($_.commit) МБ $($_.cpu)%" }) -join ' · '))
}
function Switches($ids) {
  $set = @{}; foreach ($i in $ids) { $set["$i"] = 1 }
  $n = 0.0; Get-CimInstance Win32_PerfRawData_PerfProc_Thread -Property IDProcess, ContextSwitchesPersec | ForEach-Object { if ($set["$($_.IDProcess)"]) { $n += $_.ContextSwitchesPersec } }
  return $n
}
