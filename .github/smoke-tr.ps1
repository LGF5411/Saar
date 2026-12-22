# Часть 14: перевод с экрана.
# Запускается из smoke.ps1: одна (smoke=tr) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 560
StartSaar
# --- Часть 14: перевод с экрана — Ctrl+Alt+T, слово «translate» в строке, подсказка у скриншота в буфере ---
"--- translate ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 560
$trForm = @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.TopMost = $true; $f.ShowInTaskbar = $false
$f.Location = New-Object System.Drawing.Point(120, 110); $f.Size = New-Object System.Drawing.Size(760, 130)
$f.BackColor = [System.Drawing.Color]::White
$l = New-Object System.Windows.Forms.Label
$l.Text = "The new season brings three maps and a free weapon skin for every player."
$l.Font = New-Object System.Drawing.Font('Segoe UI', 20)
$l.ForeColor = [System.Drawing.Color]::Black; $l.AutoSize = $false; $l.Dock = 'Fill'; $l.Padding = New-Object System.Windows.Forms.Padding(14)
$f.Controls.Add($l)
[System.Windows.Forms.Application]::Run($f)
'@
$trForm | Out-File -Encoding utf8 "$src\trform.ps1"
$tp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$src\trform.ps1"
Start-Sleep 5
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
Hotkey 0x54; Start-Sleep 3; Shot "72-tr-hint"
Drag 125 115 875 235; Start-Sleep 10; Shot "73-tr-result"
Set-Clipboard 'saar before tr'; Start-Sleep 2
Keys "{ENTER}" 3
"clipboard after tr enter: $(Get-Clipboard)" | Out-File -Append shots\info.txt
Shot "74-tr-closed"
# 0.31.1: тот же текст ещё раз (окно выделения прятали и показали снова), потом ещё раз, не закрывая перевод, и из строки.
# До 0.31.1 со второго раза снимок выходил чёрным — «Текст не найден» (его находка).
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
Hotkey 0x54; Start-Sleep 3
LogMark; Drag 125 115 875 235; WaitLog 'snip tr (shown|no text|failed)' 14 | Out-Null; Start-Sleep 1; Shot "74-tr-second"
LogMark; Drag 125 115 875 235; WaitLog 'snip tr (shown|no text|failed)' 14 | Out-Null; Start-Sleep 1; Shot "74-tr-third"
Keys "{ESC}" 2
AltSpace; Start-Sleep 3
Keys "translate" 2; Shot "75-quick-translate"
Keys "{ENTER}" 4; Shot "76-tr-from-quick"
LogMark; Drag 125 115 875 235; WaitLog 'snip tr (shown|no text|failed)' 14 | Out-Null; Start-Sleep 1; Shot "76-tr-fourth"
Keys "{ESC}" 2
Stop-Process -Id $tp.Id -Force -ErrorAction SilentlyContinue
# Скриншот с английским текстом в буфере → капля «Снимок в буфере», нашёлся текст — первой встаёт «Перевести» → перевод.
Tap "collapse" 2
LogMark
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object System.Drawing.Bitmap 900, 160; `$g = [System.Drawing.Graphics]::FromImage(`$b); `$g.Clear([System.Drawing.Color]::White); `$g.DrawString('Your order has shipped. It will arrive on Tuesday between nine and noon.', (New-Object System.Drawing.Font('Segoe UI', 20)), [System.Drawing.Brushes]::Black, 16, 50); [System.Windows.Forms.Clipboard]::SetImage(`$b)"
WaitLog 'drop img\S+ more=tr' 12 | Out-Null; Start-Sleep 1; Hover "drop:tr"; Shot "77-drop-shot"
Tap "drop:tr" 9; Shot "78-tip-shot-translated"
Tap "collapse" 2
$script:shotH = 420
$log = Get-Content shots\selftest.log -Encoding utf8
"quick and tips: $(($log | Where-Object { $_ -match 'hotkey quick|quick open|quick |tip |drop |start apps|rates ' }) -join ' | ')" | Out-File -Append shots\info.txt
"translate repeats: $(@($log | Where-Object { $_ -match 'snip done mode=tr ok=true' }).Count) of 4 read, $(@($log | Where-Object { $_ -match 'snip tr shown' }).Count) of 4 shown, $(@($log | Where-Object { $_ -match 'snip tr no text|snip flat' }).Count) empty" | Out-File -Append shots\info.txt
"translate: $(($log | Where-Object { $_ -match 'hotkey tr|snip start mode=tr|snip done mode=tr|snip tr|snip copy|snip cancel|clip image text|tip tr-shot|drop img|tip translated|translate probe|own=true' }) -join ' | ')" | Out-File -Append shots\info.txt
"alive14=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
