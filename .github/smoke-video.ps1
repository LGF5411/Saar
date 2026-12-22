# Живой перевод в настоящем браузере (0.36): видео с субтитрами в Edge (film.html), а не наш «фильм». Развернули на весь экран — Saar
# сам находит субтитры, хотя островок в кино прячется; клавиша выключает и включает, не выходя из полного экрана; свернули — прежнее место.
# Запускается отдельно (ручной запуск с smoke=video); Shot, Full, Pull, Hotkey — из smoke.ps1.
"--- video ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
function Say($text) { "video: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function LastLog($pattern) { Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match $pattern } | Select-Object -Last 1 }
# Что прочитано с отметки LogMark: сами реплики через « | ».
function Heard { @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match '^live text' } | ForEach-Object { $_ -replace '^live text .*? reads=\d+: ' }) -join ' | ' }

New-Item -Path HKLM:\SOFTWARE\Policies\Microsoft\Edge -Force | Out-Null
New-ItemProperty -Path HKLM:\SOFTWARE\Policies\Microsoft\Edge -Name HideFirstRunExperience -Value 1 -PropertyType DWord -Force | Out-Null
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$page = "file:///" + ("$PWD\.github\film.html" -replace '\\', '/')
$edgeArgs = "--no-first-run", "--no-default-browser-check", "--user-data-dir=$env:TEMP\saar-video", "--window-position=0,0", "--window-size=1000,740", $page
function VideoReady($secs) {
  for ($i = 0; $i -lt $secs; $i++) {
    if (Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like 'Saar video test*' }) { return $true }
    Start-Sleep 1
  }
  return $false
}
Start-Process $edge -ArgumentList $edgeArgs
if (-not (VideoReady 25)) {
  Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 3
  Start-Process $edge -ArgumentList $edgeArgs; VideoReady 30 | Out-Null
}
Start-Sleep 3; Full "240-video-page"
LogMark; $mkVideo = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
WaitLog 'ui: map' 40 | Out-Null; Start-Sleep 6

# --- В окне: «live» в строке, обвести субтитры (они у нижнего края видео), скачать переводчик ---
[M]::SetCursorPos(880, 640) | Out-Null; Click; Start-Sleep 1
AltSpace; Start-Sleep 3; Keys "live" 1; Keys "{ENTER}" 3
LogMark; Pull 20 430 760 540; Start-Sleep 2; Full "241-video-choose"; Keys "{ENTER}" 1
Say "translator: $(WaitLog 'words get ready' 120)"
Say "on: $(WaitLog 'live on ' 12) $(LastLog 'live on ')"; [M]::SetCursorPos(880, 640) | Out-Null
Say "in a window: $(WaitLog 'ui: live shown' 40)"; LogMark; WaitLog 'ui: live shown' 14 | Out-Null; Full "242-video-window"
Say "read: [$(Heard)]"

# --- На весь экран: щелчок по видео сразу после новой реплики ---
LogMark; [M]::SetCursorPos(380, 250) | Out-Null; Start-Sleep -Milliseconds 300; Click
Say "full screen: $(WaitLog 'live resized' 14) $(LastLog 'live resized')"
Say "reads there: $(WaitLog 'ui: live shown' 14) [$(Heard)]"; Start-Sleep 1; Full "243-video-full"
Start-Sleep 7; Say "goes on: [$(Heard)]"; Full "244-video-full-next"
LogMark; Hotkey 0x54 -shift; Say "the key stops: $(WaitLog 'live off' 6)"; Start-Sleep 2; Full "245-video-stopped"
LogMark; Hotkey 0x54 -shift; Say "the key follows: $(WaitLog 'live on ' 8) $(LastLog 'live on ')"
Say "translates: $(WaitLog 'ui: live shown' 14) [$(Heard)]"; Full "246-video-key"

# --- Обратно в окно и ещё раз на весь экран: оба места знакомы ---
LogMark; Keys "{ESC}" 1; Say "window again: $(WaitLog 'live resized' 14) $(LastLog 'live resized')"
Say "reads there: $(WaitLog 'ui: live shown' 14) [$(Heard)]"; Start-Sleep 1; Full "247-video-window-again"
LogMark; [M]::SetCursorPos(380, 250) | Out-Null; Start-Sleep -Milliseconds 300; Click
Say "full screen again: $(WaitLog 'live resized' 14) $(LastLog 'live resized')"
Say "reads there: $(WaitLog 'ui: live shown' 14) [$(Heard)]"; Start-Sleep 1; Full "248-video-full-again"
LogMark; Hotkey 0x54 -shift; Say "off: $(WaitLog 'live off' 6)"; Keys "{ESC}" 2; Full "249-video-after"

Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $mkVideo | Where-Object { $_ -match '^live |ui: live|^words|fullscreen|ui: mode' } | Out-File -Encoding utf8 shots\live.txt
Say "alive=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
