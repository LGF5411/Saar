# Часть 7: «Экран» — снимки и текст с экрана; погода, «Игра», ИИ и поиск.
# Запускается из smoke.ps1: одна (smoke=screen) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
StartSaar
Tap "open" 3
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
