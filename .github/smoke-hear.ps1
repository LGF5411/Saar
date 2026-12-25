# Часть 30 (0.45): перевод на слух. Записи английской речи (ветка speech) играют в виртуальную звуковую карту, как видео или стрим, а Saar
# слушает то, что играет на ПК: скачать всё одной кнопкой, субтитры внизу и вверху, пауза, клавиша, чужая речь, кино на весь экран, память.
# Запускается из smoke.ps1; Shot, Full, Tap, WaitLog, [M] — оттуда. Услышанное сверяется с тем, что было сказано.
"--- hear ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
function Say($text) { "hear: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Say "${what}: not in order" } }      # такие строки попадают в check.txt
. "$PSScriptRoot\speech.ps1"
. "$PSScriptRoot\weigh.ps1"
Speech en-1 en-2 en-3 en-4 en-5 en-6 ru-1 ru-2 ru-3; Join-Wav 'all' 'en-1', 'en-2', 'en-3', 'en-4', 'en-5', 'en-6'
function Now { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() % 86400000 }
function Lines($what) { @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match "^(ui: )?$what" }) }
# С отметки LogMark: что услышано (по-английски) и что показано (по-русски) — договорённые предложения подряд.
function Heard { (Lines 'hear text n=' | ForEach-Object { $_ -replace '^hear text n=\d+ ms=\d+: ' }) -join ' ' }
function Shown { (Lines 'hear shown n=' | ForEach-Object { $_ -replace '^ui: hear shown n=\d+ ms=\d+ at=\d+: ' }) -join ' ' }
# Сказать записи по одной и дождаться последнего перевода.
function Speak($files) { foreach ($f in $files) { [Snd]::Play("$speech\$f.wav") | Out-Null }; Start-Sleep -Milliseconds 2500 }
# Договорили, а занятая машина дописывает последнее предложение: ждать, пока три секунды не появляется ничего нового.
function Settle { $n = -1; $same = 0; for ($i = 0; $i -lt 40 -and $same -lt 6; $i++) { $now = (Lines 'hear (text|shown) n=').Count; if ($now -eq $n) { $same++ } else { $same = 0; $n = $now }; Start-Sleep -Milliseconds 500 } }
function Checked($what, $files, $least = 80) {
  Settle
  $right = Right (($files | ForEach-Object { $said[$_] }) -join ' ') (Heard)
  Say "$what right=$right% | $(Heard) | $(Shown)"
  Must "$what слова" ($right -ge $least); Must "$what по-русски" ((Shown) -match '[а-я]{3}' -and (Lines 'hear text n=\d+ ms=\d+: \S').Count -eq (Lines 'hear shown n=').Count)
}
function Off-Side { [M]::SetCursorPos(60, 560) | Out-Null }
StartSaar; $script:ver = 'hear'

# --- Страница «Субтитры»: два способа, скачать одной кнопкой распознавание и переводчик ---
Tap "open" 3; Tap "page:subs" 3; Shot "360-hear-page"
$sw = [Diagnostics.Stopwatch]::StartNew(); LogMark; Tap "hear-get" 1; Shot "361-hear-get"
$ears = WaitLog '^ears get ready' 240; $words = WaitLog '^words get ready' 60
Say "скачано: ears=$ears words=$words за $([int]$sw.Elapsed.TotalSeconds) с"; Must 'обе части одной кнопкой' ($ears -and $words); Start-Sleep 2; Shot "362-hear-ready"

# --- Говорят без передышки: слова, перевод, сколько это стоит ---
LogMark; Tap "hear-go" 0; $on = WaitLog '^hear on' 15 100; Off-Side; Start-Sleep -Milliseconds 900; Full "363-hear-hello"; Must 'включились' $on; Say "$(LastLog '^hear place') $(LastLog '^hear speakers')"
Start-Sleep 2; LogMark; $from = Now; [Snd]::Start("$speech\all.wav") | Out-Null; Start-Sleep 8; Full "364-hear-grow"; Cost "говорят" 12; Full "364b-hear-grow"
while ((Now) - $from -lt 35500) { Start-Sleep -Milliseconds 200 }
Checked 'без передышки' ('en-1', 'en-2', 'en-3', 'en-4', 'en-5', 'en-6') 85; Say "предложений $((Lines 'hear shown n=').Count)"; Must 'память' ($script:rows[-1].mb -le 700); Must 'лишнее после загрузки отдано' (LastLog '^words let go')
# Договорили — через сколько перевод на экране.
LogMark; [Snd]::Play("$speech\en-5.wav") | Out-Null; $end = Now; WaitLog '^ui: hear shown' 10 100 | Out-Null; Start-Sleep 1
$at = if ((LastLog '^ui: hear shown') -match 'at=(\d+)') { [long]$Matches[1] - $end } else { 99999 }; Say "договорили → перевод через $at мс"; Must 'быстро' ($at -lt 2500)

# --- Карточка: вверх экрана и обратно, пауза ---
Tap "open" 3; Tap "tab:live" 2; Shot "365-hear-card"; LogMark; Tap "hear-top:1" 1; Must 'вверх' (WaitLog '^hear place ear-top' 5); Tap "collapse" 1; Off-Side
LogMark; [Snd]::Start("$speech\en-2.wav") | Out-Null; Start-Sleep -Milliseconds 4300; Full "366-hear-top"; Start-Sleep 3; Checked 'вверху' @('en-2')
Tap "open" 3; Tap "tab:live" 2; LogMark; Tap "hear-top" 1; Must 'вниз' (WaitLog '^hear place ear ' 5)
Tap "live-pause" 1; LogMark; Speak 'en-1'; Must 'на паузе молчит' (-not (Lines 'hear (text|shown) n=').Count); Shot "367-hear-paused"; Tap "live-pause" 2; LogMark; Speak 'en-1'; Checked 'после паузы' @('en-1'); Tap "collapse" 1; Off-Side

# --- Клавиша: выключить и снова на слух ---
LogMark; Hotkey 0x54 -shift; Must 'клавиша выключает' (WaitLog '^hear off' 8); Start-Sleep 1; LogMark; Hotkey 0x54 -shift; Must 'клавиша включает на слух' (WaitLog '^hear on' 12); Start-Sleep 2

# --- Говорят не по-английски: молчать и сказать почему ---
LogMark; Speak ('ru-1', 'ru-2', 'ru-3'); Full "368-hear-foreign"; Say "чужая речь: $(Heard) | $(Shown)"; Must 'чужую речь не переводит' (-not (Lines 'hear shown n=').Count)

# --- Кино на весь экран: островок прячется, субтитры остаются ---
$film = "file:///" + ("$PWD\.github\hear-film.html" -replace '\\', '/') + '?dir=file:///' + ($speech -replace '\\', '/') + '&files=en-4,en-1,en-2'
Start-Process $edge -ArgumentList '--no-first-run', '--no-default-browser-check', "--user-data-dir=$env:TEMP\saar-edge-hear", '--autoplay-policy=no-user-gesture-required', '--window-position=0,0', '--window-size=1000,740', "`"$film`""
$title = { Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like 'Saar hear film*' } | Select-Object -First 1 -ExpandProperty MainWindowTitle }
for ($i = 0; $i -lt 40 -and -not (& $title); $i++) { Start-Sleep 1 }
Start-Sleep 3; [M]::SetCursorPos(500, 500) | Out-Null; Start-Sleep -Milliseconds 300; LogMark; Click; Off-Side
WaitLog '^ui: hear shown' 25 100 | Out-Null; Start-Sleep -Milliseconds 2600; Full "369-hear-film"
for ($i = 0; $i -lt 60 -and (& $title) -notlike '*over*'; $i++) { Start-Sleep -Milliseconds 500 }; Start-Sleep 2; Checked 'кино' ('en-4', 'en-1', 'en-2')
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 2

# --- Выключить: слух закрывается, память возвращается ---
Tap "open" 3; Tap "tab:live" 2; LogMark; Tap "live-stop" 1; Must 'выключились' (WaitLog '^hear off' 6); Say "$(LastLog '^hear off')"
WaitLog '^ears closed' 45 | Out-Null; Must 'переводчик отпущен' (WaitLog '^ui: words rest' 15); Start-Sleep 1; Must 'распознавание закрылось' (-not (Get-Process saar-voice -ErrorAction SilentlyContinue))
Cost "выключили" 8; Must 'память вернулась' ($script:rows[-1].mb -le 200)
Tap "open" 3; Tap "page:home" 1; Tap "mode:rest" 2; Shot "370-hear-tile"; Tap "collapse" 1
Say "alive=$(-not $p.HasExited)"
Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^(ui: )?(hear|live key|ears|words) ' } | Out-File -Encoding utf8 shots\hear.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
