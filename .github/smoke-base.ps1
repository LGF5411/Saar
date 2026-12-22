# Части 1–7: островок, музыка, полный экран, окно Claude, «Главная», буфер и заметки, «Экран».
# Запускается из smoke.ps1 (smoke=base или полная проверка); Shot, Tap, WaitLog, [M] — оттуда.
# --- Часть 1: капсула, карточка, колесо; пример данных ---
[M]::SetCursorPos(200, 500) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 12
Shot "1-compact"
[M]::SetCursorPos($cx - 20, 26) | Out-Null; Start-Sleep 1; Shot "2-hover"
Click; Start-Sleep 2; Shot "3-open"
Wheel 120; Start-Sleep 2; Shot "4-wheel-up-compact"
Wheel 120; Start-Sleep 2; Shot "5-wheel-up-hidden"
[M]::SetCursorPos(200, 500) | Out-Null; Start-Sleep 1
[M]::SetCursorPos($cx, 7) | Out-Null; Start-Sleep 1; Click; Start-Sleep 2; Shot "6-shown-again"
[M]::SetCursorPos(200, 500) | Out-Null; Start-Sleep 1
"alive=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue

# --- Часть 2: настоящая музыка из браузера, без примера ---
Remove-Item Env:SAAR_DEMO
"--- real media ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$edgeArgs = "--no-first-run", "--no-default-browser-check", "--autoplay-policy=no-user-gesture-required", "--user-data-dir=$env:TEMP\saar-edge", "--window-size=900,600", $page
Start-Process $edge -ArgumentList $edgeArgs
$ready = EdgeReady 25
if (-not $ready) {
  Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 3
  Start-Process $edge -ArgumentList $edgeArgs
  $ready = EdgeReady 30
}
"media page: ready=$ready" | Out-File -Append shots\info.txt
Start-Sleep 3
[M]::SetCursorPos(200, 600) | Out-Null
LogMark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
# Первый запуск за день: Saar здоровается, привет 12 с впереди, потом отдаёт капсулу музыке (в журнале «notice yield»).
# С 23:00 до 5:00 (время машины сборки) привета нет — музыка в капсуле сразу.
if (WaitLog 'hello shown' 25) { WaitLog 'notice yield' 30 | Out-Null }
Start-Sleep 2
Shot "7-real-media"
[M]::SetCursorPos($cx, 26) | Out-Null; Start-Sleep 1; Click; Start-Sleep 2; Shot "8-real-media-open"
[M]::SetCursorPos($cx, 146) | Out-Null; Start-Sleep 1; Click; Start-Sleep 4; Shot "9-real-media-paused"
"media: $((Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match 'probe media=|hello shown|notice yield|kind=media' } | Select-Object -First 8) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 2
# --- Часть 3: полноэкранный режим — островок должен спрятаться и вернуться ---
"--- fullscreen ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$k = Start-Process $edge -PassThru -ArgumentList "--kiosk", "--no-first-run", "--user-data-dir=$env:TEMP\saar-edge-kiosk", $page
Start-Sleep 8
Shot "10-fullscreen"
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep 5
Shot "11-after-fullscreen"
# --- Часть 4: мини-окно Claude — горячая клавиша, развернуть, вернуть, закрыть ---
"--- claude ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 740
Hotkey 0x20; Start-Sleep 14; Shot "13-claude-mini"
ShellBtn 1 5; Shot "14-claude-full"
[M]::SetCursorPos($b.Width - 10 - 8 - 16 - 36, 101) | Out-Null; Start-Sleep -Milliseconds 700; Click; Start-Sleep 4; Shot "15-claude-mini-again"
ShellBtn 0 3; Shot "16-claude-closed"

# --- Часть 5: главная, погода, город (ввод с клавиатуры), компьютер, док ---
"--- home ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 740
Tap "open" 3; Shot "17-home"
Tap "page:pc" 5; Shot "18-pc"
Tap "page:home" 2
Tap "page:add" 5; Shot "19-add"
Tap "pin-app:0" 2
Tap "pin-web:0" 2
Tap "page:home" 2; Shot "20-home-with-dock"
Tap "dock:1" 12; $script:shotH = 740; Shot "21-web-mini"; $script:shotH = 740
ShellBtn 0 3
Tap "open" 3
Tap "page:weather" 3; Shot "22-weather"
Tap "page:city" 2
Tap "#city" 2
[System.Windows.Forms.SendKeys]::SendWait("^a"); Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait("Riga"); Start-Sleep 1; Shot "23-city-typing"
[System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 6; Shot "24-weather-riga"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 6

# --- Часть 6: буфер обмена, заметка, таймер с названием ---
"--- tools ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Set-Clipboard "saar first"; Start-Sleep 2
# Пароль из менеджера паролей и копия из инкогнито: Windows помечает «не запоминать» — в историю не попадают.
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms; `$d = New-Object System.Windows.Forms.DataObject; `$d.SetText('saar secret one'); `$d.SetData('ExcludeClipboardContentFromMonitorProcessing', (New-Object System.IO.MemoryStream(,[byte[]](0)))); [System.Windows.Forms.Clipboard]::SetDataObject(`$d, `$true)"
Start-Sleep 2
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms; `$d = New-Object System.Windows.Forms.DataObject; `$d.SetText('saar secret two'); `$d.SetData('CanIncludeInClipboardHistory', (New-Object System.IO.MemoryStream(,[byte[]](0,0,0,0)))); [System.Windows.Forms.Clipboard]::SetDataObject(`$d, `$true)"
Start-Sleep 2
$log = Get-Content shots\selftest.log -Encoding utf8
"private clipboard: skipped=$(($log | Where-Object { $_ -like '*clip private: skipped*' }).Count) leaked=$(($log | Where-Object { $_ -like '*clip len=15*' }).Count)" | Out-File -Append shots\info.txt
Set-Clipboard "saar second"; Start-Sleep 2
Tap "open" 3
Tap "page:home" 2; Shot "25-home-tools"
Tap "page:clip" 3; Shot "26-clipboard"
Tap "clip:1" 3
"clipboard now=$(Get-Clipboard)" | Out-File -Append shots\info.txt
Tap "page:home" 2
Tap "page:note" 2
Tap "#note" 2
[System.Windows.Forms.SendKeys]::SendWait("Buy milk"); Start-Sleep 1; Shot "27-note"
Tap "page:new" 2
Tap "#tname" 2
[System.Windows.Forms.SendKeys]::SendWait("Tea{ENTER}"); Start-Sleep 3; Shot "28-named-timer"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 6; Shot "29-compact-named-timer"
Tap "open" 3
Tap "page:home" 2
Tap "page:settings" 3; Shot "30-settings"
# 0.27.1: движение — как в Windows или своё («Движение» в «Настройках»); туда и обратно, в журнале motion on=…
# Строка внизу длинной страницы: сначала прокрутить (карта кнопок перепишется после прокрутки).
[M]::SetCursorPos([int]($b.Width / 2), 420) | Out-Null; Start-Sleep 1; Wheel -1200; Start-Sleep 2
LogMark; Tap "motion" 2; WaitLog 'motion on=' 6 | Out-Null; Shot "30b-motion"
Tap "motion" 2
Tap "page:home" 2
Tap "page:text" 2
Tap "#text" 2
[System.Windows.Forms.SendKeys]::SendWait("hello world"); Start-Sleep 1
Tap "text-op:1" 2; Shot "32-text-upper"
Tap "page:home" 2
Tap "page:control" 6; Shot "33-control"
# 0.30: под подвкладками «Управление» длиннее карточки — «Питание» внизу: сначала прокрутить (карта перепишется сама)
[M]::SetCursorPos([int]($b.Width / 2), 420) | Out-Null; Start-Sleep 1; Wheel -600; Start-Sleep 2; Shot "33b-control-scrolled"
Tap "power:lock" 2
Tap "open" 3
Tap "page:home" 2
Tap "page:add" 4; Shot "31-add-names"
# --- Часть 7: экран — снимок всего экрана, выделение области, текст с экрана ---
"--- screen ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Tap "page:screen" 3; Shot "34-screen"
Tap "snip:full" 7
Tap "open" 3; Shot "35-screen-full-result"
# 0.34: свежий снимок карточка показывает первым («Карман → Буфер») — к остальным кнопкам через «Экран»
Tap "page:screen" 2
Tap "snip:area" 5; Shot "36-snip-overlay"
Drag 150 250 560 430; Start-Sleep 7
Tap "open" 3; Shot "37-screen-area-result"
Tap "page:screen" 2; Shot "37b-screen-area-row"
Tap "snip:text" 5
Drag 0 20 500 140; Start-Sleep 7; Shot "38-screen-text-result"
Tap "open" 2
Tap "page:weather" 3; Shot "39-weather-new"
Tap "page:game" 5; Shot "40-game"
# 0.27.1: длинная «Игра» прокручивается внутри карточки (в журнале card tall), низ со «Свернуть» на месте
[M]::SetCursorPos([int]($b.Width / 2), 420) | Out-Null; Start-Sleep 1; Wheel -360; Start-Sleep 2; Shot "40b-game-scrolled"
Tap "page:note" 3
Tap "#remind" 2
[System.Windows.Forms.SendKeys]::SendWait("in test"); Start-Sleep 1
Tap "page:home" 2
Tap "page:ai" 3; Shot "42-ai"
Tap "page:home" 2
Tap "#ask" 2
[System.Windows.Forms.SendKeys]::SendWait("saar island test"); Start-Sleep 1
Tap "ask-google" 12; Shot "41-google"
ShellBtn 0 3
Tap "open" 3
"alive7=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
