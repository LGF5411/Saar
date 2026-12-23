# Части 1–5: островок, музыка, полный экран, окно Claude, «Главная» с погодой и доком.
# Запускается из smoke.ps1: одна (smoke=base) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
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
# С 23:00 до 5:00 (время машины сборки) привета нет — музыка в капсуле сразу. Без звуковой карты Server 2022 плеера не показывает — уступать некому.
if (-not (Night) -and (WaitLog 'hello shown' 25) -and (LastLog 'probe media=') -notmatch 'media=None') { WaitLog 'notice yield' 30 | Out-Null }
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
"alive5=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
