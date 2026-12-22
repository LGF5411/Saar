# Часть 21 проверки (0.32): раздачи игр — настоящий ответ магазинов — и новогодний островок: снег, отсчёт, салют.
# Запускается из smoke.ps1: внутри полной проверки или одна (ручной запуск с smoke=ny); Shot, Tap, Full, [M] — оттуда.

# --- Раздачи ---
# SAAR_FREE_TEST: спросить магазины сразу после запуска. В остальных частях раздачи молчат, чтобы не мешать.
"--- free ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$env:SAAR_FREE_TEST = "1"
[M]::SetCursorPos(200, 600) | Out-Null
if (-not (Test-Path shots\selftest.log)) { New-Item shots\selftest.log -ItemType File | Out-Null }
LogMark; $nyMark = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 4; Click                            # раздачу Saar показывает, только когда человек за компьютером
WaitLog '^free: epic=' 45 | Out-Null            # программа: сколько раздач у кого и кто не ответил
WaitLog 'ui: free time now=' 10 | Out-Null
$shown = WaitLog 'ui: free shown' 25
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
# Первый запуск Edge закрывает страницу своим «Make Microsoft Edge your own» — отключить его политикой.
New-Item -Path HKLM:\SOFTWARE\Policies\Microsoft\Edge -Force | Out-Null
New-ItemProperty -Path HKLM:\SOFTWARE\Policies\Microsoft\Edge -Name HideFirstRunExperience -Value 1 -PropertyType DWord -Force | Out-Null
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
"alive21=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_FREE_TEST

# --- Новый год ---
# SAAR_NY_TEST: Saar делает вид, что до полуночи столько секунд. В Windows на машине сборки анимации выключены,
# поэтому сначала включается «Движение» — иначе снег лежит, но не идёт.
"--- new year ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$env:SAAR_NY_TEST = "135"
[M]::SetCursorPos(200, 600) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 13
$script:shotH = 140; Shot "160-ny-capsule"; $script:shotH = 720
LogMark
Tap "open" 3
Tap "page:settings" 3
[M]::SetCursorPos($cx, 420) | Out-Null; Start-Sleep 1; Wheel -600; Start-Sleep 1; Wheel -600; Start-Sleep 2
Tap "motion" 2; WaitLog 'motion on=true' 5 | Out-Null; Shot "161-ny-settings"
Tap "page:home" 4; Shot "162-ny-home"
Tap "page:ny" 3; Shot "163-ny-count"
Tap "collapse" 0; Start-Sleep -Milliseconds 300; Shot "164-ny-collapse"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 4; $script:shotH = 140; Shot "164b-ny-snow"; $script:shotH = 720
# Последняя минута: карточка раскрывается сама; за полторы секунды до полуночи — салют на весь экран.
WaitLog 'ny count' 110 | Out-Null; Start-Sleep 3; Shot "165-ny-last"
WaitLog 'salute start' 70 | Out-Null
WaitLog 'salute shown' 15 | Out-Null
Start-Sleep 2; Full "166a-salute"
# Клики проходят сквозь салют: текст попадает в Блокнот под ним.
[M]::SetCursorPos(120, 640) | Out-Null; Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 300
Keys "typed under fireworks" 1; Full "166b-salute"
Start-Sleep 1; Full "166c-salute"; Start-Sleep 2; Full "166d-salute"; Start-Sleep 2; Full "166e-salute"; Start-Sleep 2; Full "166f-salute"; Start-Sleep 2; Full "166g-salute"
WaitLog 'salute end' 25 | Out-Null; LogMark; Start-Sleep 1; Full "167-after-salute"
WaitLog 'mode=compact' 25 | Out-Null; Start-Sleep 4; $script:shotH = 140; Shot "168-ny-after"; $script:shotH = 720
# Кнопка «Ещё салют» и выключатель: без него — обычный островок.
Tap "open" 3; Tap "page:home" 2; Tap "page:ny" 3; Shot "169-ny-met"
LogMark; Tap "ny-salute" 1; WaitLog 'salute shown' 15 | Out-Null; Start-Sleep 6; Full "169b-salute-button"
WaitLog 'salute end' 30 | Out-Null; Start-Sleep 1
Tap "open" 3; Tap "page:home" 2; Tap "page:ny" 3; Tap "ny-on" 3; Shot "170-ny-off"
Tap "collapse" 3; $script:shotH = 140; Shot "170b-ny-off-capsule"; $script:shotH = 720
Tap "open" 3; Tap "page:settings" 3
[M]::SetCursorPos($cx, 420) | Out-Null; Start-Sleep 1; Wheel -600; Start-Sleep 2      # строка ниже края: страница длинная
TapFirst "ny-on" 2; Shot "171-ny-on-again"
[M]::SetCursorPos($cx, 420) | Out-Null; Start-Sleep 1; Wheel -600; Start-Sleep 2; Tap "motion" 2; Tap "collapse" 2
$log = @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $nyMark)
"free+ny: $(($log | Where-Object { $_ -match '^free:|^salute|ui: (free|ny|motion) ' } | Select-Object -Last 60) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive21b=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_NY_TEST
