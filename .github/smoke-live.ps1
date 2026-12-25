# Часть 25 проверки (0.36): живой перевод. «Фильм» (film.cs) показывает субтитры поверх движущейся картинки, потом «игру», где
# реплика печатается по буквам. Обводим место, скачиваем переводчик его же кнопкой и смотрим, что и через сколько переведено.
# Запускается из smoke.ps1: внутри полной проверки или одна (ручной запуск с smoke=live); Shot, Tap, Full, Pull — оттуда.
"--- live ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
$root = $PWD.Path
function Say($text) { "live: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
# Что прочитано с отметки LogMark: сами реплики через « | ».
function Heard { @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match '^live text' } | ForEach-Object { $_ -replace '^live text .*? reads=\d+: ' }) -join ' | ' }
$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
& $csc /nologo /codepage:65001 /target:winexe /out:"$root\film.exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll .github\film.cs | Out-File -Append shots\info.txt
function Film($mode, $at = '0 0 1000 600') {
  Remove-Item "$root\film.log", "$root\grow.txt" -ErrorAction SilentlyContinue
  $script:film = Start-Process "$root\film.exe" -ArgumentList "$mode $at" -PassThru -WorkingDirectory $root
  Start-Sleep 2
}
# Сколько процессора (в процентах одного ядра) и памяти берут Saar и его страницы за $secs секунд.
function Load($secs) {
  $all = { Get-CimInstance Win32_Process | Where-Object { $_.Name -in 'saar.exe', 'msedgewebview2.exe' } | ForEach-Object { [pscustomobject]@{ id = $_.ProcessId; name = $_.Name; cpu = ($_.KernelModeTime + $_.UserModeTime) / 1e7; mb = [int]($_.PrivatePageCount / 1MB) } } }
  $was = & $all; Start-Sleep $secs; $now = & $all
  $cpu = @{}; $mb = @{}
  foreach ($q in $now) { $w = $was | Where-Object id -eq $q.id | Select-Object -First 1; $cpu[$q.name] += $q.cpu - [double]$w.cpu; $mb[$q.name] += $q.mb }
  ($cpu.Keys | Sort-Object | ForEach-Object { "$_ $([int](100 * $cpu[$_] / $secs))% $($mb[$_]) MB" }) -join ' · '
}

[M]::SetCursorPos(200, 700) | Out-Null
if (-not (Test-Path shots\selftest.log)) { New-Item shots\selftest.log -ItemType File | Out-Null }
$had = [bool](LastLog 'words get ready')      # переводчик уже скачала другая часть на этой машине: ждать нечего
LogMark; $mkLive = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
WaitLog 'ui: map' 40 | Out-Null; Start-Sleep 6

# --- Субтитры: «live» в строке, обвести, скачать переводчик ---
Film 'subs'
[M]::SetCursorPos(500, 300) | Out-Null; Click; Start-Sleep 1
AltSpace; Start-Sleep 3; Keys "live" 1; Shot "220-live-quick"; Keys "{ENTER}" 3; Full "221-live-choose"
LogMark; Pull 20 440 980 590; Start-Sleep 2; Full "222-live-offer"
Keys "{ENTER}" 1; Full "223-live-getting"
Say "translator: $(if ($had) { 'уже был' } else { WaitLog 'words get ready' 120 }) $(LastLog 'words get')"
Say "on: $(WaitLog 'live on ' 10) $(LastLog 'live on ')"
WaitLog 'ui: live shown' 40 | Out-Null; [M]::SetCursorPos(60, 700) | Out-Null; Start-Sleep 1
foreach ($i in 1..4) { Full "224-live-subs-$i"; Start-Sleep -Milliseconds 1700 }
Say "load while watching a film: $(Load 12)"
Tap "open" 3; Tap "tab:live" 2; Shot "225-live-card"
LogMark; Tap "live-pause" 1; Start-Sleep 5; Shot "226-live-paused"
Say "said while paused: [$(Heard)]"
# Карточка лежит поверх места: свои кнопки Saar не читает, даже когда курсор ушёл с неё. Свернули — перевод идёт дальше.
LogMark; Tap "live-pause" 1; [M]::SetCursorPos(60, 700) | Out-Null; Start-Sleep 6; Say "reads its own card: [$(Heard)]"
LogMark; Tap "collapse" 1; [M]::SetCursorPos(60, 700) | Out-Null; Say "goes on after a pause: $(WaitLog 'live text' 16)"

# --- Окно закрыли — перевод ждёт; «игра» открылась на том же месте — следит дальше ---
"--- film subs" | Out-File -Append -Encoding utf8 shots\film.txt; Get-Content film.log -Encoding utf8 | Out-File -Append -Encoding utf8 shots\film.txt
LogMark; Stop-Process -Id $film.Id -Force; Say "waits: $(WaitLog 'live waits' 8)"; Start-Sleep 1; Full "227-live-waits"
Film 'game'; Say "follows the new window: $(WaitLog 'live adopts' 8)"
[M]::SetCursorPos(500, 300) | Out-Null; Click; Start-Sleep 1
AltSpace; Start-Sleep 3; Keys "live" 1; Keys "{ENTER}" 2; Say "same phrase stops: $(LastLog 'live off|ui: quick live')"
AltSpace; Start-Sleep 3; Keys "live" 1; Keys "{ENTER}" 3; Full "228-live-again"      # прежнее место — пунктиром
LogMark; Pull 130 434 870 564; WaitLog 'live on ' 10 | Out-Null; [M]::SetCursorPos(60, 700) | Out-Null
WaitLog 'ui: live shown' 20 | Out-Null
foreach ($i in 1..5) { Full "229-live-game-$i"; Start-Sleep -Milliseconds 1100 }
Say "load while a game talks: $(Load 12)"
"--- film game" | Out-File -Append -Encoding utf8 shots\film.txt; Get-Content film.log -Encoding utf8 | Out-File -Append -Encoding utf8 shots\film.txt

# --- То же место в этой же программе — по Enter; «Убрать перевод» в карточке ---
Tap "open" 3; Tap "tab:live" 2; Tap "live-move" 3; LogMark; Keys "{ENTER}" 1; Say "Enter follows the same place: $(WaitLog 'live on ' 6) $(LastLog 'live on ')"
WaitLog 'ui: live shown' 20 | Out-Null
Tap "open" 3; Tap "tab:live" 2; Shot "230-live-card-game"; LogMark; Tap "live-stop" 1; Say "off: $(WaitLog 'live off' 6)"; Start-Sleep 1; Full "231-live-off"

# --- Одной клавишей, не уходя из окна: Ctrl+Alt+Shift+T — следить на том же месте, ещё раз — выключить ---
[M]::SetCursorPos(500, 300) | Out-Null; Click; Start-Sleep 1; [M]::SetCursorPos(60, 700) | Out-Null
LogMark; Hotkey 0x54 -shift; Say "the key follows: $(WaitLog 'live on ' 6) $(LastLog 'live on ')"; Start-Sleep -Milliseconds 700; Full "231b-live-key"
Say "the key translates: $(WaitLog 'ui: live shown' 20)"
LogMark; Hotkey 0x54 -shift; Say "the key stops: $(WaitLog 'live off' 6)"

# --- Обвели всё окно вместе с капсулой: капсулу не читает, только реплики ---
[M]::SetCursorPos(500, 300) | Out-Null; Click; Start-Sleep 1
AltSpace; Start-Sleep 3; Keys "live" 1; Keys "{ENTER}" 3; LogMark; Pull 4 4 994 594; WaitLog 'live on ' 10 | Out-Null; [M]::SetCursorPos(60, 700) | Out-Null
Start-Sleep 11; Full "231c-live-whole-window"; Say "whole window: [$(Heard)]"; LogMark; Hotkey 0x54 -shift; WaitLog 'live off' 6 | Out-Null

# --- Видео развернули: субтитры крупнее и в другом месте — Saar находит их сам; свернули — следит на прежнем; новый размер — по долям ---
Stop-Process -Id $film.Id -Force; Film 'grow' '0 0 800 480'
[M]::SetCursorPos(400, 200) | Out-Null; Click; Start-Sleep 1
AltSpace; Start-Sleep 3; Keys "live" 1; Keys "{ENTER}" 3; LogMark; Pull 20 330 780 474; WaitLog 'live on ' 10 | Out-Null; [M]::SetCursorPos(60, 700) | Out-Null
LogMark; WaitLog 'ui: live shown' 16 | Out-Null; LogMark; WaitLog 'ui: live shown' 16 | Out-Null
LogMark; New-Item "$root\grow.txt" -ItemType File | Out-Null
Say "the window grew: $(WaitLog 'live resized' 12) $(LastLog 'live resized')"; Say "reads there: $(WaitLog 'ui: live shown' 14)"; Start-Sleep 1; Full "231d-live-grown"
LogMark; Remove-Item "$root\grow.txt"; Say "the window shrank: $(WaitLog 'live resized' 12) $(LastLog 'live resized')"; Say "reads there: $(WaitLog 'ui: live shown' 14)"; Full "231e-live-shrunk"
"--- film grow" | Out-File -Append -Encoding utf8 shots\film.txt; Get-Content film.log -Encoding utf8 | Out-File -Append -Encoding utf8 shots\film.txt
# Без щелчка: новое окно той же программы выходит вперёд само. Перестало выходить — Saar после выделения отправил ввод от себя (activate_window).
LogMark; Stop-Process -Id $film.Id -Force; Film 'subs' '0 0 900 560'
Say "another size: $(WaitLog 'live resized' 12) $(LastLog 'live resized')"; Say "reads there: $(WaitLog 'ui: live shown' 14)"; LogMark; Hotkey 0x54 -shift; WaitLog 'live off' 6 | Out-Null
# Угаданное место запомнилось: в окне этого размера хватит клавиши. Вместо кино чернота — подсказать; субтитры поверх неё — перевести.
Stop-Process -Id $film.Id -Force; Film 'black' '0 0 900 560'; [M]::SetCursorPos(450, 200) | Out-Null; Click; Start-Sleep 1; [M]::SetCursorPos(60, 700) | Out-Null
LogMark; Hotkey 0x54 -shift; Say "a black picture: $(WaitLog 'live black' 12) $(LastLog 'live on ')"; Start-Sleep 1; Full "231f-live-black"
Say "subtitles over black: $(WaitLog 'ui: live shown' 14)"; LogMark; Hotkey 0x54 -shift; WaitLog 'live off' 6 | Out-Null

# --- Перевод с экрана: рядом с ним «Следить»; переводит сам ПК ---
Stop-Process -Id $film.Id -Force; Film 'youtube'; Start-Sleep 2; Hotkey 0x54; Start-Sleep 3; LogMark; Pull 20 460 980 590
WaitLog 'snip tr (shown|no text|failed)' 25 | Out-Null; Start-Sleep 1; Full "232-tr-follow"
Keys "{ESC}" 1
Tap "open" 3; Tap "page:settings" 3; Shot "233-words-settings"
Stop-Process -Id $film.Id -Force -ErrorAction SilentlyContinue

Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $mkLive | Where-Object { $_ -match 'live |words |snip ' } | Out-File -Encoding utf8 shots\live.txt
Say "alive25=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
