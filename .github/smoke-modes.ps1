# Часть 28 (0.43): режимы — Работа, Игра, Отдых. Минуты идут как секунды, а занятие замеряется в двадцать раз быстрее (SAAR_MODE_TEST):
# рабочая программа видна через 10 с, отдых — через 15, о незнакомой Saar спросит через 30; между двумя вопросами — 45 с.
# Запускается из smoke.ps1: внутри полной проверки или одна (smoke=modes); Shot, Tap, WaitLog, [M] — оттуда.
"--- modes ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$env:SAAR_MODE_TEST = "1"
$script:shotH = 700
function Say($text) { "modes: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Say "${what}: not in order" } }      # такие строки попадают в check.txt
# Окно с именем программы: занятие Saar узнаёт по имени файла. code — редактор кода, lightburn ему незнаком.
$apps = "$env:TEMP\modeapps"; New-Item -ItemType Directory -Force $apps | Out-Null
foreach ($name in 'code', 'lightburn') {
  & $ps5 -NoProfile -Command "Add-Type -Path .github\seatapps.cs -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly $apps\$name.exe -OutputType WindowsApplication" 2>&1 | Out-File -Append shots\info.txt
}
function Work-In($name) {
  $script:app = Start-Process "$apps\$name.exe" -PassThru
  for ($i = 0; $i -lt 40 -and -not [M]::Shown($name); $i++) { Start-Sleep -Milliseconds 500 }
  [M]::SetCursorPos(110, 330) | Out-Null; Start-Sleep -Milliseconds 300; Click
}
function Work-Over { Stop-Process -Id $script:app.Id -Force -ErrorAction SilentlyContinue }
# Вопрос рядом с капсулой: дождаться, снять, ответить «Да».
function Answer($shot, $secs, $mode) {
  $asked = WaitLog 'drop mode acts=yes,no' $secs
  Start-Sleep 1; Shot $shot
  Hover "drop:yes"; LogMark; Tap "drop:yes" 1
  $set = WaitLog "mode $mode how=answer" 5
  Say "$shot asked=$asked $mode=$set"
}
StartSaar

# --- Три «Главные»: выбрать режим руками ---
Tap "open" 3; Tap "page:home" 1; Shot "320-modes-first"
foreach ($mode in 'game', 'work', 'rest') { LogMark; Tap "mode:$mode" 2; WaitLog "mode $mode how=hand" 4 | Out-Null; Shot "321-home-$mode" }
Tap "collapse" 1

# --- Открылась рабочая программа: в первый раз спросит, «Да» — переключит ---
LogMark; Work-In 'code'
WaitLog 'doing Now .*Work.*code' 40 | Out-Null
Answer "322-ask-work" 30 'work'
Shot "323-work-on"
Tap "open" 2; Shot "324-work-home"; Tap "collapse" 1
Work-Over

# --- Видео в браузере: занятие видно по вкладке ---
"<!doctype html><meta charset=utf-8><title>Short film - YouTube</title><body style='background:#111;color:#eee;font:28px sans-serif'>film" | Out-File -Encoding utf8 "$src\film-tab.html"
LogMark
Start-Process $edge -ArgumentList "--no-first-run", "--no-default-browser-check", "--user-data-dir=$env:TEMP\saar-edge-modes", "--window-position=60,80", "--window-size=900,600", "file:///$("$src\film-tab.html" -replace '\\', '/')"
for ($i = 0; $i -lt 40 -and [M]::Titles('msedge') -notmatch 'YouTube'; $i++) { Start-Sleep -Milliseconds 500 }
[M]::SetCursorPos(110, 560) | Out-Null; Start-Sleep -Milliseconds 300; Click
WaitLog 'doing Now .*Rest.*YouTube' 60 | Out-Null
Answer "325-ask-rest" 70 'rest'
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

# --- Снова рабочая программа: теперь сам, без вопроса ---
LogMark; Work-In 'code'
WaitLog 'mode work how=auto was=rest' 70 | Out-Null
Start-Sleep -Milliseconds 500      # капсула меняет ширину
Shot "326-work-again"
Must "no second question about work" (-not (WaitLog 'drop mode' 1 -quiet))

# --- Игра на весь экран: сразу и без вопроса ---
$game = GameOn ".github\gameform.ps1"
WaitLog 'mode game how=auto was=work' 40 | Out-Null
ShotTop "327-in-game"
Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; Work-Over
Start-Sleep 4; Tap "open" 2; Shot "328-after-game"; Tap "collapse" 1

# --- Незнакомая программа: один вопрос, ответ запомнен и после перезапуска ---
LogMark; Work-In 'lightburn'
WaitLog 'doing New .*lightburn' 60 | Out-Null
Answer "329-ask-new" 60 'work'
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 2
StartSaar
[M]::SetCursorPos(110, 330) | Out-Null; Start-Sleep -Milliseconds 300; Click
$known = WaitLog 'doing Now .*Work.*lightburn' 40; $silent = -not (WaitLog 'doing New|drop mode' 1 -quiet)
Tap "open" 2; Tap "page:home" 1; $back = [bool](Pos "focus-start:25"); Shot "330-remembered"
Say "after restart: known=$known silent=$silent work-home=$back"
Must "the answer is remembered" ($known -and $silent); Must "the mode is remembered" $back
Tap "page:settings" 2; [M]::SetCursorPos($cx, 420) | Out-Null; Start-Sleep -Milliseconds 400
1..14 | ForEach-Object { Wheel -120; Start-Sleep -Milliseconds 120 }; Start-Sleep 1; Shot "331-settings"
Tap "collapse" 1; Work-Over

$log = Get-Content shots\selftest.log -Encoding utf8
$from = [array]::LastIndexOf($log, '--- modes ---')
Say "log: $(($log | Select-Object -Skip $from | Where-Object { $_ -match '^doing |ui: (mode |drop )' } | Select-Object -Last 60) -join ' | ')"
"alive28=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_MODE_TEST -ErrorAction SilentlyContinue
