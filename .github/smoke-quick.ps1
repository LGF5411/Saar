# Быстрая строка, когда раскладка не та: русская, а клавиши нажаты английские. «live» выходит как «дшму» и должно включать живой
# перевод, хотя в Windows 11 есть программа Live captions; таймер запускается, программы по-прежнему находятся по имени. smoke=quick.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
function Say($text) { "quick: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
# Нажать клавиши: что из них выйдет, решает раскладка.
function Press($keys) { foreach ($c in $keys.ToUpper().ToCharArray()) { [M]::keybd_event([byte]$c, 0, 0, [UIntPtr]::Zero); [M]::keybd_event([byte]$c, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 } }
# Открыть строку, набрать, снять, нажать Enter и посмотреть, что вышло.
function Ask($keys, $want, $shot) {
  AltSpace; Start-Sleep 3; Press $keys; Start-Sleep 2; Shot $shot
  LogMark; Keys "{ENTER}" 1
  Say "$keys → $(WaitLog $want 8) $(LastLog '^ui: quick ')"
}
& "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command { $l = New-WinUserLanguageList ru-RU; $l.Add('en-US'); Set-WinUserLanguageList $l -Force }
Start-Sleep 2
LogMark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
WaitLog 'ui: map' 40 | Out-Null; Start-Sleep 8
[M]::SetCursorPos(200, 500) | Out-Null; Click; Start-Sleep 1
Ask "live" 'snip start mode=live' "260-quick-live"; Start-Sleep 1; Full "261-quick-live-choose"; Keys "{ESC}" 2
Ask "timer 5" 'ui: quick timer 5' "262-quick-timer"
Ask "notepad" 'ui: quick app Notepad' "263-quick-app"; Start-Sleep 3
AltSpace; Start-Sleep 3; Press "live cap"; Start-Sleep 2; Shot "264-quick-captions"; Keys "{ESC}" 1
Say "программы с live в имени: $((Get-StartApps | Where-Object { $_.Name -match 'live' }).Name -join ', ')"
Say "layout: $(LastLog '^kbd lang') alive=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
# Вернуть английскую: следующая часть на этой машине печатает по-английски.
& "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command { Set-WinUserLanguageList (New-WinUserLanguageList en-US) -Force }
Start-Sleep 2
