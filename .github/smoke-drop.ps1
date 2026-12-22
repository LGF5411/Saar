# Часть 19: капля с действиями.
# Запускается из smoke.ps1: одна (smoke=drop) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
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
