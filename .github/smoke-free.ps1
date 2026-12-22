# Часть 21 проверки (0.32): раздачи игр — настоящий ответ магазинов. Новогодний островок — отдельно, smoke-ny.ps1.
# Запускается из smoke.ps1: внутри полной проверки или одна (ручной запуск с smoke=free); Shot, Tap, Full, [M] — оттуда.
# SAAR_FREE_TEST: спросить магазины сразу после запуска. В остальных частях раздачи молчат, чтобы не мешать.
"--- free ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$env:SAAR_FREE_TEST = "1"
[M]::SetCursorPos(200, 600) | Out-Null
if (-not (Test-Path shots\selftest.log)) { New-Item shots\selftest.log -ItemType File | Out-Null }
LogMark; $frMark = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 4; Click                            # раздачу Saar показывает, только когда человек за компьютером
WaitLog '^free: epic=' 45 | Out-Null            # программа: сколько раздач у кого и кто не ответил
WaitLog 'ui: free time now=' 10 | Out-Null
$shown = WaitLog 'ui: free shown' 45
$script:shotH = 140; Start-Sleep 1
if ($shown) { Hover "drop:get" }
Shot "150-free-capsule"
[M]::SetCursorPos(200, 600) | Out-Null; WaitLog 'drop gone free' 20 | Out-Null; Start-Sleep 1; Shot "150b-free-waiting"
$script:shotH = 720
Tap "open" 5; Shot "151-free-card"              # обложки приходят с серверов магазинов
Tap "page:home" 3; Shot "152-free-home"
Tap "page:game" 3; Shot "153-free-game"
Tap "page:free" 3
# «Забрать»: страница игры в браузере (на машине сборки Steam нет — и раздачи Steam открылись бы там же).
TapFirst "free-get:" 14; Full "154-free-store"
"free: browser windows = $([M]::Titles('msedge'))" | Out-File -Append -Encoding utf8 shots\info.txt
Stop-Process -Name msedge -Force -ErrorAction SilentlyContinue; Start-Sleep 2
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3
Keys "free games"; Shot "155-free-quick"
Keys "{ENTER}" 3; Shot "156-free-got"
Tap "page:settings" 3; Shot "157-free-settings"
Tap "collapse" 2
# Строка Alt+Пробел, потом вкладка мышью: карточка остаётся открытой.
AltSpace; Start-Sleep 2
Tap "page:pc" 3; Shot "157b-quick-tab"
Tap "collapse" 2
$log = @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $frMark)
"free: $(($log | Where-Object { $_ -match '^free:|ui: free ' } | Select-Object -Last 40) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive21=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_FREE_TEST
