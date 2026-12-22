# Часть 21б проверки (0.32): новогодний островок — снег, отсчёт, салют. Раздачи — отдельно, smoke-free.ps1.
# Запускается из smoke.ps1: внутри полной проверки или одна (ручной запуск с smoke=ny); Shot, Tap, Full, [M] — оттуда.
# SAAR_NY_TEST: Saar делает вид, что до полуночи столько секунд. В Windows на машине сборки анимации выключены,
# поэтому сначала включается «Движение» — иначе снег лежит, но не идёт.
"--- new year ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
LogMark; $nyMark = $script:mark
$env:SAAR_NY_TEST = "135"
StartSaar; Start-Sleep 2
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
"ny: $(($log | Where-Object { $_ -match '^salute|ui: (ny|motion) ' } | Select-Object -Last 60) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive21b=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_NY_TEST
