# Часть 15: игровая строка и FPS.
# Запускается из smoke.ps1: одна (smoke=game) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
StartSaar
# --- Часть 15: игровая строка — «игра» на весь экран, строка справа сверху, Ctrl+Shift+стрелки, FPS, пинг ---
"--- game bar ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$pm = "src-tauri\target\release\bin\PresentMon.exe"
if (Test-Path $pm) {
  $sig = Get-AuthenticodeSignature $pm
  "presentmon: $((Get-Item $pm).Length) bytes sha256=$((Get-FileHash $pm -Algorithm SHA256).Hash) sig=$($sig.Status) $($sig.SignerCertificate.Subject)" | Out-File -Append shots\info.txt
} else { "presentmon: missing $pm" | Out-File -Append shots\info.txt }
$gp = GameOn "$PSScriptRoot\gameform.ps1"
Start-Sleep 3
for ($i = 0; $i -lt 12; $i++) { [M]::SetCursorPos(400 + $i * 15, 620) | Out-Null; Start-Sleep -Milliseconds 120; if ($i % 4 -eq 3) { Click } }
Start-Sleep 5
ShotTop "80-game-right"
"game d3d: $((Get-Content "$env:TEMP\saar-game-d3d.txt" -ErrorAction SilentlyContinue | Select-Object -First 1)) $((Get-Content "$env:TEMP\saar-game-d3d.txt" -ErrorAction SilentlyContinue | Select-Object -Last 1))" | Out-File -Append shots\info.txt
if (Test-Path $pm) {
  # Что видит PresentMon на этой машине: полное слежение по «игре», «только кадры» по ней же и по всем процессам.
  $lite = @('--no_track_display', '--no_track_gpu', '--no_track_input')
  foreach ($probe in @(@('full', @('--process_id', "$($gp.Id)")), @('lite', (@('--process_id', "$($gp.Id)") + $lite)), @('lite-all', $lite))) {
    $pa = $probe[1]
    $out = & $pm $pa --output_stdout --no_console_stats --stop_existing_session --session_name SaarProbe --timed 3 --terminate_after_timed 2>&1 | Select-Object -First 3
    "presentmon probe $($probe[0]): $($out -join ' || ')" | Out-File -Append shots\info.txt
  }
}
CtrlShift 0x25; CtrlShift 0x25; ShotTop "81-game-left"
CtrlShift 0x26; ShotTop "82-game-info-left"
CtrlShift 0x28; CtrlShift 0x28; ShotTop "83-game-modest-left"
CtrlShift 0x27; CtrlShift 0x27; CtrlShift 0x26; Start-Sleep 3; ShotTop "84-game-standard-right"
CtrlShift 0x20 0; Start-Sleep 1; ShotTop "85-game-island-shown" 140
CtrlShift 0x20 0; Start-Sleep 1; ShotTop "86-game-bar-again"
WaitLog '^fps start' 1 | Out-Null; WaitLog '^fps now' 20 | Out-Null; WaitLog '^ping ms=' 1 | Out-Null      # счётчик и пинг — сразу, а не через минуту
# Рядом со счётчиком — никого: консоль ему не нужна. А нагрузка — та же, что видит сама Windows.
$counter = Get-CimInstance Win32_Process -Filter "Name='PresentMon.exe'" | Select-Object -First 1
"fps counter: running=$([bool]$counter) alone=$(-not ($counter -and (Get-CimInstance Win32_Process -Filter "ParentProcessId=$($counter.ProcessId)")))" | Out-File -Append shots\info.txt
$load = Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^probe stats=' } | Select-Object -Last 1
$ram = [double]([regex]::Match("$load", 'ram_total_gb: ([\d.]+)').Groups[1].Value + '0')
"load: ram=$([math]::Abs($ram - (Get-CimInstance Win32_OperatingSystem).TotalVisibleMemorySize / 1MB) -lt 0.2) $load" | Out-File -Append -Encoding utf8 shots\info.txt
Stop-Process -Id $gp.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 5; ShotTop "87-after-game"
# Кнопка «Разрешить» запускает копию Saar с правами администратора; здесь проверка и так от администратора — сразу копия.
$sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$gr = Start-Process "src-tauri\target\release\saar.exe" -ArgumentList "--saar-perf-access", $sid -PassThru -Wait
$member = & $ps5 -NoProfile -Command "[bool](Get-LocalGroupMember -SID 'S-1-5-32-559' -ErrorAction SilentlyContinue | Where-Object { `$_.SID.Value -eq '$sid' })"
"perf grant direct: exit=$($gr.ExitCode) member=$member" | Out-File -Append shots\info.txt
$log = Get-Content shots\selftest.log -Encoding utf8
"game bar: $(($log | Where-Object { $_ -match 'game=|game monitor|bar |fps |ping |perf |fullscreen exe' }) -join ' | ')" | Out-File -Append shots\info.txt
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 6
"alive2=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
