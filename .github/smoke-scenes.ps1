# Части 19–20: капля с действиями и сценарии.
# Запускается из smoke.ps1 (smoke=scenes или полная проверка); Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
AllowToasts
# --- Часть 19: капля с действиями (0.29) — текст и «В заметку», наведение, ссылка → QR-код и мини-окно, снимок → Claude, текст со снимка, загрузка → полка ---
"--- drop ---" | Out-File -Append -Encoding utf8 shots\selftest.log
StartSaar
$script:shotH = 140; Shot "120d-drop-start"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'Встреча перенесена на четверг, 15:30'
WaitLog 'drop clip acts=claude,google,note' 6 | Out-Null; Start-Sleep 1; Shot "121-drop-text"
Hover "drop:google"; Shot "121b-drop-hover"
LogMark
Tap "drop:note" 2; WaitLog 'drop note' 4 | Out-Null; Shot "122-drop-note"
# Ссылка: QR-код на карточке (снимок потом читается rqrr), «Скопировать ссылку»; другая ссылка — в мини-окне.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'https://github.com/LGF5411/Saar'
WaitLog 'drop clip acts=open,qr,mini' 6 | Out-Null; Start-Sleep 1; Hover "drop:qr"; Shot "123-drop-link"
Tap "drop:qr" 3; WaitLog 'drop qr len=\d+ ver=[1-9]' 4 | Out-Null
$script:shotH = 740; Shot "123q-drop-qr"; $script:shotH = 140
Set-Clipboard 'x'; Tap "qr-copy" 2
"clipboard after qr-copy: $(Get-Clipboard)" | Out-File -Append shots\info.txt
Tap "collapse" 2
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'https://github.com/LGF5411/Saar/releases'
WaitLog 'drop clip acts=open,qr,mini' 6 | Out-Null; Start-Sleep 1; Hover "drop:mini"
Tap "drop:mini" 8; WaitLog 'mini_open link' 4 | Out-Null
$script:shotH = 740; Shot "123b-drop-link-mini"; $script:shotH = 140
ShellBtn 0 3
# Снимок без текста: «Спросить Claude» — окно Claude и подсказка Ctrl+V (снимок уже в буфере).
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
# (photo.png не годится: на нём снимок Блокнота с текстом — рисуем картинку без букв.)
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object System.Drawing.Bitmap 640, 360; `$g = [System.Drawing.Graphics]::FromImage(`$b); `$g.Clear([System.Drawing.Color]::FromArgb(40, 60, 90)); `$g.FillEllipse([System.Drawing.Brushes]::Orange, 220, 70, 200, 200); `$g.FillRectangle([System.Drawing.Brushes]::SeaGreen, 0, 290, 640, 70); [System.Windows.Forms.Clipboard]::SetImage(`$b)"
WaitLog 'drop img\S+ acts=mark,claude,shelf' 8 | Out-Null; Start-Sleep 1; Hover "drop:claude"     # курсор на капле — она ждёт распознавания
WaitLog 'drop img\S+ text letters' 10 | Out-Null; Shot "124-drop-image"
Tap "drop:claude" 3; WaitLog 'ask claude ok=true .*text=false' 10 | Out-Null
Start-Sleep 6; $script:shotH = 740; Shot "124b-drop-claude"; $script:shotH = 140
"drop: clipboard has image = $(& $ps5 -NoProfile -STA -Command 'Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Clipboard]::ContainsImage()')" | Out-File -Append shots\info.txt
ShellBtn 0 3
# Снимок с коротким текстом не на чужом языке: первой встаёт «Скопировать текст со снимка».
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object System.Drawing.Bitmap 700, 140; `$g = [System.Drawing.Graphics]::FromImage(`$b); `$g.Clear([System.Drawing.Color]::White); `$g.DrawString('Downloads Settings 2026', (New-Object System.Drawing.Font('Segoe UI', 28)), [System.Drawing.Brushes]::Black, 20, 40); [System.Windows.Forms.Clipboard]::SetImage(`$b)"
WaitLog 'drop img\S+ more=mark,text' 12 | Out-Null; Start-Sleep 1; Hover "drop:text"; Shot "125-drop-image-text"
Tap "drop:text" 2
"clipboard after drop text from image: $(Get-Clipboard)" | Out-File -Append shots\info.txt
# Загрузка: «Загружено» и капля — открыть, папка, на полку.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
$tmp = Join-Path $dl "saar-drop-test.zip.crdownload"
[System.IO.File]::WriteAllBytes($tmp, (New-Object byte[] (3MB)))
Start-Sleep 4
Rename-Item $tmp "saar-drop-test.zip"
WaitLog 'drop dl\d+ acts=open,folder,shelf' 10 | Out-Null; Start-Sleep 1; Hover "drop:shelf"; Shot "126-drop-download"
Tap "drop:shelf" 3; WaitLog 'shelf add 1/1 from=download' 4 | Out-Null; Shot "126b-drop-download-shelf"
# Не трогал — капля сама втягивается обратно.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'Купить молоко'
WaitLog 'drop clip' 6 | Out-Null
WaitLog 'drop gone clip' 14 | Out-Null; Start-Sleep 1; Shot "127-drop-gone"
$log = Get-Content shots\selftest.log -Encoding utf8
"drop: $(($log | Where-Object { $_ -match 'ui: drop |claude clip|ask claude|mini_open link|shelf add' } | Select-Object -Last 40) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive19=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
# --- Часть 20: сценарии (вечер, фокус, созвон, игра), карточка по ситуации, подсказка жучка, «?» в строке (0.31) ---
# SAAR_SCENE_TEST: вечер наступает по переключателю, подсказка — одна, сразу после первого фокуса, для «игры» (powershell.exe)
# выбраны SaarAsk (при закрытии спрашивает про сохранение) и SaarTray (прячется в трей) — собираются здесь же из closeapps.cs.
$apps = "$env:TEMP\saarapps"; New-Item -ItemType Directory -Force $apps | Out-Null
& $ps5 -NoProfile -Command "Add-Type -Path .github\closeapps.cs -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly $apps\SaarAsk.exe -OutputType WindowsApplication" 2>&1 | Out-File -Append shots\info.txt
Copy-Item "$apps\SaarAsk.exe" "$apps\SaarTray.exe"; Copy-Item "$apps\SaarAsk.exe" "$apps\Lobby.exe"
"--- scenes ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$env:SAAR_SCENE_TEST = "1"
$script:shotH = 720
[M]::SetCursorPos(200, 600) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 12
LogMark; $scMark = $script:mark
# Страница «Сценарии» (Система → Сценарии); вечер: выключить и включить — в проверке это «наступил вечер».
Tap "open" 3; Tap "page:scenes" 3; Shot "130-scenes"
Tap "scene:evening" 2; Tap "scene:evening" 3
WaitLog 'scene evening start' 6 | Out-Null; Shot "131-scenes-evening"
Tap "collapse" 2
# Фокус из строки: «focus 1» — минута; сообщение за это время ждёт, потом жучок зовёт размяться, пришедшее — одной строкой.
# На это время Saar включает «Не беспокоить» в самом Windows (на машине сборки оно включено всегда — сначала сделать как на обычном ПК).
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\quiet.ps1 -Set Unrestricted 2>&1 | Out-File -Append -Encoding utf8 shots\info.txt
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 -Title 'Before focus' 2>&1 | Out-File -Append shots\info.txt
Full "131b-screen-loud"; Start-Sleep 7
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3
Keys "focus 1"; Shot "132-quick-focus"
Keys "{ENTER}" 2
WaitLog 'scene focus start min=1' 5 | Out-Null
$script:shotH = 140; Shot "133-focus"
WaitLog 'scene focus quiet=on' 5 | Out-Null
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\quiet.ps1 2>&1 | Out-File -Append -Encoding utf8 shots\info.txt
LogMark
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 2>&1 | Out-File -Append shots\info.txt
Full "134b-screen-quiet"
WaitLog 'msg held why=focus' 15 | Out-Null; Start-Sleep 1; Shot "134-focus-held"
# Таймер кончился — карточка раскрывается сама (как у любого таймера): «Фокус окончен», пришедшее и «Перерыв 5 минут».
WaitLog 'scene focus end' 80 | Out-Null
WaitLog 'msg summary why=focus' 4 | Out-Null
WaitLog 'scene focus quiet=off' 5 | Out-Null
Start-Sleep 2; $script:shotH = 720; Shot "135-focus-end"
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\quiet.ps1 2>&1 | Out-File -Append -Encoding utf8 shots\info.txt
TapFirst "focus-msgs:" 3; Shot "136-focus-msgs"
TapFirst "msg-read:" 2; Tap "collapse" 2
# Подсказка жучка (обычно раз в день, с 10:00, после 15 минут за компьютером; в проверке — сразу после фокуса).
[M]::SetCursorPos(200, 600) | Out-Null
WaitLog 'hint shown' 45 | Out-Null
Start-Sleep 1; $script:shotH = 140; Shot "137-hint"; $script:shotH = 720
Tap "open" 3; Shot "138-hint-card"
TapFirst "dismiss:" 2
# «?» в строке: что она умеет — примеры кнопками; нажал пример — он в строке.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3
Keys "?" 2; Shot "139-quick-help"
TapFirst "quick-ex:" 2; Shot "139b-quick-ex"
Keys "{ESC}" 2
# Карточка по ситуации: скопировал — раскрытый островок сразу на «только что скопировал»; снимок в буфере — так же.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'Созвон с командой в пятницу в 11:00'
WaitLog 'drop clip acts=' 6 | Out-Null
Tap "open" 3
WaitLog 'open how=click page=fresh why=text' 4 | Out-Null; Shot "140-fresh-text"
Tap "fresh:note" 2
WaitLog 'fresh tap text note' 4 | Out-Null; Start-Sleep 1; $script:shotH = 140; Shot "140b-fresh-note"; $script:shotH = 720
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object System.Drawing.Bitmap 720, 150; `$g = [System.Drawing.Graphics]::FromImage(`$b); `$g.Clear([System.Drawing.Color]::White); `$g.DrawString('Settings Downloads 2026', (New-Object System.Drawing.Font('Segoe UI', 28)), [System.Drawing.Brushes]::Black, 24, 44); [System.Windows.Forms.Clipboard]::SetImage(`$b)"
WaitLog 'drop img\S+ text letters' 12 | Out-Null
Tap "open" 3
WaitLog 'open how=click page=fresh why=image' 4 | Out-Null; Shot "141-fresh-image"
Tap "collapse" 2
# Созвон: программа «Lobby» держит микрофон (такую же запись в реестре делает Windows) — капсула маленькая, сообщения ждут.
$lobby = Start-Process "$apps\Lobby.exe" -PassThru -WindowStyle Minimized
$mk = "HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged\$("$apps\Lobby.exe" -replace '\\', '#')"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
New-Item $mk -Force | Out-Null
New-ItemProperty $mk -Name LastUsedTimeStart -Value ([DateTime]::Now.ToFileTime()) -PropertyType QWord -Force | Out-Null
New-ItemProperty $mk -Name LastUsedTimeStop -Value ([long]0) -PropertyType QWord -Force | Out-Null
WaitLog 'scene call start app=Lobby' 15 | Out-Null
Start-Sleep 1; $script:shotH = 140; Shot "142-call"
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 2>&1 | Out-File -Append shots\info.txt
WaitLog 'msg held why=call' 15 | Out-Null; Start-Sleep 1; Shot "142b-call-held"; $script:shotH = 720
Tap "open" 3; Shot "143-call-card"; Tap "collapse" 2
LogMark
Set-ItemProperty $mk -Name LastUsedTimeStop -Value ([DateTime]::Now.ToFileTime()) -Type QWord
WaitLog 'scene call end' 10 | Out-Null
WaitLog 'msg summary why=call' 4 | Out-Null
Start-Sleep 1; $script:shotH = 140; Shot "144-call-end"; $script:shotH = 720
Remove-Item $mk -Force -ErrorAction SilentlyContinue
Stop-Process -Id $lobby.Id -Force -ErrorAction SilentlyContinue
# Игра: «игра» (powershell.exe) на весь экран — Saar закрывает SaarTray и Edge, а SaarAsk спрашивает про сохранение и остаётся;
# высокая производительность (в проверке — только журнал), сообщения ждут; закрыл игру — вернуть одной кнопкой,
# Edge — с теми же двумя окнами и вкладками.
$procs = { "ask=$(@(Get-Process SaarAsk -ErrorAction SilentlyContinue).Count) tray=$(@(Get-Process SaarTray -ErrorAction SilentlyContinue).Count) edge=$([M]::Titles('msedge'))" }
foreach ($t in 'one', 'two', 'three') { "<!doctype html><title>Saar tab $t</title><h1>$t</h1>" | Out-File -Encoding utf8 "$apps\$t.html" }
$tabs = "file:///" + ($apps -replace '\\', '/')
Start-Process $edge -ArgumentList "--no-first-run", "$tabs/one.html", "$tabs/two.html"; Start-Sleep 7
Start-Process $edge -ArgumentList "--new-window", "$tabs/three.html"; Start-Sleep 3
Start-Process "$apps\SaarAsk.exe"; Start-Process "$apps\SaarTray.exe"; Start-Sleep 2
"scene game apps before: $(& $procs)" | Out-File -Append -Encoding utf8 shots\info.txt
LogMark
$gp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$PSScriptRoot\gameform.ps1"
Start-Sleep 4
[M]::SetCursorPos(500, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 2
for ($i = 0; $i -lt 8; $i++) { [M]::SetCursorPos(400 + $i * 15, 620) | Out-Null; Start-Sleep -Milliseconds 150 }
WaitLog 'scene game start exe=powershell.exe' 15 | Out-Null
WaitLog 'scene game closed' 30 | Out-Null      # SaarAsk спрашивает — Saar ждёт ответа 20 с
"scene game apps in game: $(& $procs)" | Out-File -Append -Encoding utf8 shots\info.txt
ShotTop "145-scene-game"; Full "145b-scene-game-screen"
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 2>&1 | Out-File -Append shots\info.txt
WaitLog 'msg held why=game' 15 | Out-Null
LogMark
Stop-Process -Id $gp.Id -Force -ErrorAction SilentlyContinue
WaitLog 'scene game end why=exit' 15 | Out-Null
WaitLog 'drop game acts=back' 4 | Out-Null
Start-Sleep 1; $script:shotH = 140; Shot "146-game-over"; $script:shotH = 720
Tap "open" 3; Shot "147-game-over-card"
TapFirst "game-back:" 3
WaitLog 'apps_back .*true' 6 | Out-Null; Start-Sleep 7
"scene game apps back: $(& $procs)" | Out-File -Append -Encoding utf8 shots\info.txt
Full "148-game-apps-back"
Stop-Process -Name SaarAsk, SaarTray, msedge -Force -ErrorAction SilentlyContinue
$log = @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $scMark)
"scenes: $(($log | Where-Object { $_ -match 'ui: (scene |msg (held|summary|hold)|hint |open how|fresh tap|quick focus|drop game)|^close_apps|^apps_back|^power_|^quiet ' } | Select-Object -Last 80) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive20=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_SCENE_TEST
