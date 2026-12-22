# Часть 13: строка Alt+Пробел и капля после копирования.
# Запускается из smoke.ps1: одна (smoke=line) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
StartSaar
# --- Часть 13: быстрая строка (Alt+Пробел) и подсказки при копировании ---
"--- quick ---" | Out-File -Append -Encoding utf8 shots\selftest.log
# Курсор далеко от островка: строку открывает клавиша, а не мышь. Сначала щелчок по Блокноту — после Enter фокус должен вернуться к нему.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 2
AltSpace; Start-Sleep 3; Shot "60-quick-open"
Keys "timer 1 tea"; Shot "61-quick-timer"
Keys "{ENTER}" 3; Shot "62-quick-timer-started"
"--- quick: after enter ---" | Out-File -Append -Encoding utf8 shots\selftest.log
AltSpace; Start-Sleep 3
Keys "15{%} of 2400"; Shot "63-quick-calc"
Keys "{ESC}"
AltSpace; Start-Sleep 3
Keys "notepad" 3; Shot "64-quick-app"
$before = @(Get-Process notepad -ErrorAction SilentlyContinue).Count
Keys "{ENTER}" 5
"quick app: notepad processes before=$before after=$(@(Get-Process notepad -ErrorAction SilentlyContinue).Count)" | Out-File -Append shots\info.txt
Shot "65-quick-app-launched"
# Капля с действиями (0.29): сумма (курсы могут прийти не сразу — тогда капля появится после них), цвет, текст на английском.
Tap "collapse" 2
LogMark
Set-Clipboard '$49.99'; WaitLog 'drop clip acts=copy' 10 | Out-Null; Start-Sleep 1; Hover "drop:copy"; Shot "66-drop-money"
Tap "drop:copy" 2
"clipboard after drop money: $(Get-Clipboard)" | Out-File -Append shots\info.txt
LogMark
Set-Clipboard '#ff8800'; WaitLog 'drop clip acts=hex' 6 | Out-Null; Start-Sleep 1; Hover "drop:hsl"; Shot "68-drop-color"
Tap "drop:hsl" 2
"clipboard after drop color: $(Get-Clipboard)" | Out-File -Append shots\info.txt
LogMark
Set-Clipboard 'The quick brown fox jumps over the lazy dog'; WaitLog 'drop clip acts=tr' 6 | Out-Null; Start-Sleep 1; Hover "drop:tr"; Shot "69-drop-translate"
Tap "drop:tr" 8; Shot "70-tip-translated"
Tap "tip-copy:out" 2
"clipboard after tip copy: $(Get-Clipboard)" | Out-File -Append shots\info.txt
Tap "page:settings" 3; Shot "71-settings"
Tap "collapse" 2
"alive13=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
