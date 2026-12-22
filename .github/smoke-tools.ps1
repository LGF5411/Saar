# Часть 6: буфер обмена и заметки, таймер с названием, настройки, «Текст», «Управление».
# Запускается из smoke.ps1: одна (smoke=tools) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
StartSaar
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
"alive6=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
