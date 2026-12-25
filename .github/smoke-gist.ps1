# Часть 36 (0.49): конспект видео. Страница, как у видеосайта (lecture.html), говорит живой речью (ветка speech) в виртуальную звуковую карту, а Saar
# слушает и пишет: скачать распознавание, длинный текст — в чат через буфер, кнопка в плеере, видео на весь экран, реклама до видео и посреди него,
# следующее видео, диктовка посреди лекции, «спросить главное», время в тексте, файл, память, удаление. Запускается из smoke.ps1; Shot, Full, Tap,
# WaitLog, [M] — оттуда.
# Написанное сверяется с тем, что сказано. Окно Claude открывает claude-page.html: настоящий чат без входа не показать.
"--- gist ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$env:SAAR_CALLS_TEST = "http://127.0.0.1:8127/claude-page.html"
$script:shotH = 740
function Say($text) { "gist: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Say "${what}: not in order" } }      # такие строки попадают в check.txt
. "$PSScriptRoot\speech.ps1"
. "$PSScriptRoot\weigh.ps1"
$ru = 1..6 | ForEach-Object { "ru-$_" }; $en = 1..6 | ForEach-Object { "en-$_" }; Speech @ru @en
# Лекция: сначала тишина, потом говорят, потом снова тишина. Короче пяти минут — это ролик, а не лекция.
function Lecture($name, $before, $files, $after) {
  $all = New-Object IO.MemoryStream; $all.SetLength(32000 * $before); $all.Position = $all.Length
  foreach ($f in $files) { $b = [IO.File]::ReadAllBytes("$speech\$f.wav"); $all.Write($b, 44, $b.Length - 44) }
  $all.SetLength($all.Length + 32000 * $after); Write-Wav $name $all.ToArray()
}
Lecture 'lecture-1' 300 $ru 0; $two = $en + $en + $en[0..2]; Lecture 'lecture-2' 0 $two 235; Lecture 'lecture-3' 300 ('ru-3', 'ru-5', 'ru-1') 0
# Реклама: посреди первой — под своим названием, между третьей и четвёртой фразой; перед третьей — под названием самого видео.
Lecture 'advert' 0 ('en-3', 'en-4', 'en-5', 'en-6') 0; $break = 300 + ($ru[0..2] | ForEach-Object { ((Get-Item "$speech\$_.wav").Length - 44) / 32000 } | Measure-Object -Sum).Sum
$first = @{ file = 'lecture-1'; title = 'Как устроена память'; who = 'Лекторий'; from = 300; ad = @{ file = 'en-5'; title = 'Big Sale Today'; at = $break } }; $second = @{ file = 'lecture-2'; title = 'How Memory Works'; who = 'Open Lectures'; from = 0 }
$third = @{ file = 'lecture-3'; title = 'Как быстро всё забыть?'; who = 'Лекторий'; from = 300; rate = 1.25; ad = @{ file = 'advert'; at = 0 } }
function Show($list, $more = '') {
  $url = "file:///" + ("$PSScriptRoot\lecture.html" -replace '\\', '/') + "?dir=file:///$($speech -replace '\\', '/')&list=$([Uri]::EscapeDataString((ConvertTo-Json @($list) -Compress -Depth 5)))$more"
  Start-Process $edge -ArgumentList '--no-first-run', '--no-default-browser-check', "--user-data-dir=$env:TEMP\saar-edge-gist", '--autoplay-policy=no-user-gesture-required', '--window-position=0,0', '--window-size=1000,740', "`"$url`""
  for ($i = 0; $i -lt 60 -and (Title) -notmatch ' a[td] \d'; $i++) { Start-Sleep -Milliseconds 500 }
  Must 'страница с лекцией' ((Title) -match ' a[td] \d'); Start-Sleep 2
}
# Окна ещё нет — пустая строка, а не «ничего»: «ничего» -notmatch отвечает не «да», а пустотой, и ожидание кончалось сразу.
function Title { "$(Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like 'Saar lecture*' } | Select-Object -First 1 -ExpandProperty MainWindowTitle)" }
# То же сочетание клавиш чат и открывает, поэтому нажимать его, только когда он открыт.
function Chat-Off { if ((LastLog '^mini open=') -like 'mini open=Some*') { LogMark; Hotkey 0x20; WaitLog 'mini open=None' 6 200 | Out-Null }; Start-Sleep 1 }
function Shut { Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 2 }
function Off-Side { [M]::SetCursorPos(60, 600) | Out-Null }
function Skip-Intro { [M]::SetCursorPos(500, 560) | Out-Null; Start-Sleep -Milliseconds 300; Click; Off-Side }
# Конспект с таким названием: файл лежит на ПК, первая его строка — о чём он, дальше «[5:02] абзац».
function Gist($title) {
  foreach ($f in Get-ChildItem $folder -Filter *.txt -ErrorAction SilentlyContinue | Sort-Object Name -Descending) {
    $all = [IO.File]::ReadAllText($f.FullName); $card = $all.Split("`n")[0] | ConvertFrom-Json
    if ($card.title -eq $title) { return @{ card = $card; text = $all.Substring($all.IndexOf("`n")).Trim(); file = $f.FullName } }
  }
  return @{ card = $null; text = ''; file = '' }
}
function Secs($stamp) { $n = 0; foreach ($x in $stamp -split ':') { $n = $n * 60 + [int]$x }; $n }
function Written($title, $files, $from, $least = 80) {
  $all = ($files | ForEach-Object { $said[$_] }) -join ' '; $g = Gist $title; $right = Right $all ($g.text -replace '\[[\d:]+\] ', '')
  $first = if ($g.text -match '^\[([\d:]+)\]') { Secs $Matches[1] } else { -1 }
  Say "$title right=$right% первые слова на $first с, $($g.card.words) слов, $($g.card.secs) с, $($g.card.who) | $($g.text -replace '\s+', ' ')"
  Must "$title слова" ($right -ge $least); Must "$title чужие слова" ($g.card.words -le 1.1 * (Words $all).Count); Must "$title время" ([Math]::Abs($first - $from) -le 4); Must "$title канал" $g.card.who
}
function Notes { Tap "open" 3; Tap "page:gist" 3 }
$chat = "$env:TEMP\saar-chat.txt"; [IO.File]::WriteAllText($chat, '')
$web = Start-Process python -PassThru -WindowStyle Hidden -ArgumentList "`"$PSScriptRoot\chat.py`"", '8127', "`"$PSScriptRoot`"", "`"$chat`""

if ([Snd]::Open() -ne '00000000') { Say "микрофон: $(MicRule 1) $(MicState)" }      # диктовка посреди лекции
StartSaar; $script:ver = 'gist'
# --- Слушать ещё нечем: что даст страница, и одна кнопка ---
Notes; Shot "440-gist-first"; $sw = [Diagnostics.Stopwatch]::StartNew(); LogMark; Tap "gist-get" 1; Shot "441-gist-get"; $ears = WaitLog '^ears get ready' 240
Say "скачано: ears=$ears за $([int]$sw.Elapsed.TotalSeconds) с"; Must 'распознавание скачалось' $ears; Tap "collapse" 1
$folder = Join-Path (Split-Path (Resolve-Path "$env:LOCALAPPDATA\*saar*\voice" | Select-Object -First 1).Path) 'gists'

# --- Конспект на полтора часа в адрес чата не поместится: он в буфере, а окно Claude подсказывает Ctrl+V ---
New-Item -ItemType Directory -Force $folder | Out-Null
$long = (0..29 | ForEach-Object { "[$($_ * 3):07] Когда мы что-то узнаём, между нейронами появляются новые связи, и если к ним не возвращаться, уже через сутки остаётся треть." }) -join "`n`n"
[IO.File]::WriteAllText("$folder\1766600000000.txt", "{`"id`":1766600000000,`"title`":`"Лекция на полтора часа`",`"who`":`"Лекторий`",`"secs`":5400,`"words`":600}`n`n$long`n")
Notes; Shot "442-gist-list"; LogMark; TapFirst "gist-main:" 0; Must 'чат открыт' (WaitLog '^mini_open claude q=true' 6 200); $url = LastLog '^mini_open claude'; WaitLog 'mini open=Some\("claude"\)' 10 | Out-Null; Start-Sleep 3; Shot "443-gist-paste"
Must 'в буфере вся расшифровка' (((Get-Clipboard -Raw) -replace "`r") -ceq $long); Keys '^v' 1; for ($i = 0; $i -lt 20 -and -not (Select-String -Path $chat -Pattern '^/said/' -Quiet); $i++) { Start-Sleep -Milliseconds 300 }
$in = "$(Get-Content $chat -Encoding utf8 | Where-Object { $_ -like '/said/*' } | Select-Object -Last 1)"; Say "$url, вставлено знаков $($in.Length - 6)"
Must 'вставилась вся, и Enter не нажат' ((($in -replace '^/said/' -replace '\s+', ' ').Trim() -ceq ($long -replace '\s+', ' ')) -and -not (Select-String -Path $chat -Pattern '^/sent' -Quiet)); Shot "444-gist-pasted"
Chat-Off

# --- Лекция в браузере: кнопка в плеере, перемотали вступление, смотрят на весь экран ---
Show @($first, $second) '&full=1'; Tap "open" 3; Tap "tab:media" 2; Shot "445-gist-player"; LogMark; Tap "gist-go" 1; Must 'слушает' (WaitLog '^gist on' 15 200); Shot "446-gist-on"
Skip-Intro; Must 'видео на весь экран' (WaitLog '^fullscreen exe=msedge' 10 200); Start-Sleep 14; Cost "пишет, видео на весь экран" 12; Full "447-gist-film"; Must 'память' ($script:rows[-1].mb -le 700)
Must 'слова идут' (LastLog "^gist on  words=[1-9]"); Must 'название видео' ((LastLog '^gist on') -like '*title=Как устроена память*')
# Началось следующее видео — через сорок пять секунд ясно, что это не реклама: прежний конспект готов, пишется новый.
Must 'следующее видео — новый конспект' (WaitLog '^gist done next' 110); Written 'Как устроена память' $ru 300; Must 'пишется новый' (WaitLog '^gist on .*title=How Memory Works' 5 200)
LogMark; Keys '{ESC}' 0; Must 'свернули видео — кнопки' (WaitLog '^ui: drop gist acts=main,open' 8 200); Start-Sleep 1; Shot "448-gist-offer"
# «Открыть текст» — прежнего видео, хотя пишется уже новое; назад — к новому.
Tap "drop:open" 2; Shot "458-gist-first-text"; Tap "gist-back" 1; Shot "459-gist-second"; Tap "collapse" 1
# Диктуют посреди лекции: слух сейчас нужнее им, а конспект потом догонит. Пятая фраза лекции начинается на 55-й секунде.
for ($i = 0; $i -lt 60 -and (Title) -match ' at (\d+)' -and [int]$Matches[1] -lt 55; $i++) { Start-Sleep -Milliseconds 100 }
$ctrlAltD = 0x11, 0x12, 0x44; $from = Title; LogMark; foreach ($k in $ctrlAltD) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }; Start-Sleep 5; foreach ($k in 0x44, 0x12, 0x11) { [M]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
WaitLog '^talk (done|off)' 30 200 | Out-Null; $line = LastLog '^talk (done|off)'; $right = Right $said['en-5'] ($line -replace '^talk (done|off).*?( text=|$)', '')
Say "диктовка посреди лекции: right=$right% $line | $($from -replace ' - .*', '') | $(LastLog '^talk heard')"; Must 'диктовка работает и посреди лекции' ($right -ge 50); Start-Sleep 5
Notes; Shot "449-gist-now"; LogMark; Tap "gist-end" 0; Must 'дописал последние слова' (WaitLog '^gist done stop' 25 200); Must 'вопрос в чате' (WaitLog '^mini_open claude q=true' 6 200); $url = LastLog '^mini_open claude'; Start-Sleep 4; Shot "450-gist-asked"
$g = Gist 'How Memory Works'; Written 'How Memory Works' $two 0; Say "$url"; Must 'короткий текст — прямо в вопросе' ($url -match 'len=(\d+)' -and [int]$Matches[1] -gt $g.text.Length)
Chat-Off

# --- Время в тексте: то же видео ещё открыто — нажал, и оно встало на это место ---
$was = Title; Notes; Tap "gist-open:$($g.card.id)" 2; Shot "451-gist-text"; TapFirst "gist-seek:" 2; $now = Title; Say "видео: $was → $now"
Must 'время включает видео с этого места' ($now -match ' at (\d+)' -and [int]$Matches[1] -le 12)
# Обычный файл в «Документах»: с названием, для любой программы.
$pads = @(Get-Process notepad -ErrorAction SilentlyContinue | ForEach-Object Id); LogMark; Tap "gist-file" 0; Must 'сохранил файлом' (WaitLog '^gist saved' 6 200); Start-Sleep 4; Full "452-gist-file"; $path = (LastLog '^gist saved') -replace '^gist saved '
$bytes = [IO.File]::ReadAllBytes($path); $all = [IO.File]::ReadAllText($path); Say "$path, байт $($bytes.Length), начало: $($all.Substring(0, [Math]::Min(120, $all.Length)) -replace '\r?\n', ' / ')"
Must 'файл как у людей' ($bytes[0] -eq 0xEF -and $all.StartsWith("How Memory Works`r`nOpen Lectures · ", 'Ordinal') -and ($all -replace "`r").TrimEnd().EndsWith($g.text, 'Ordinal')); Get-Process notepad -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $pads } | Stop-Process -Force; Remove-Item $path; Shut

# --- Из строки, посреди рекламы: её слова не нужны. А видео просто кончилось: сказал сам, одна кнопка до вопроса ---
Show @($third); AltSpace; Start-Sleep 2; Keys "video notes" 2; Shot "453-gist-quick"; LogMark; Keys "{ENTER}" 0; Must 'начал из строки' (WaitLog '^gist on' 10 200); Must 'реклама перед видео — не конспект' (WaitLog '^gist forget' 40 200); Start-Sleep 2; Say "скорость: $(LastLog '^gist video')"; Skip-Intro
Must 'видео кончилось — сказал сам' (WaitLog '^gist rest end' 60 200); Start-Sleep 1; Shot "454-gist-over"; Written 'Как быстро всё забыть?' ('ru-3', 'ru-5', 'ru-1') 300
LogMark; Tap "drop:main" 0; Must '«Главное» — вопрос в чате' (WaitLog '^mini_open claude q=true' 6 200); Must 'и конспект закончен' (WaitLog '^gist done stop' 10 200); Start-Sleep 3; Shot "455-gist-main"; Chat-Off; Shut
# Закончили — распознавание закрылось, память вернулась.
WaitLog '^ears closed' 45 | Out-Null; Start-Sleep 1; Must 'распознавание закрылось' (-not (Get-Process saar-voice -ErrorAction SilentlyContinue)); Cost "закончил" 8; Must 'память вернулась' ($script:rows[-1].mb -le 400)

# --- Saar перезапустили: конспекты на месте. Удаление — со второго нажатия, и файла нет ---
Stop-Process -Id $p.Id -Force; Start-Sleep 2; StartSaar; Notes; Shot "456-gist-list"; $n = @(Get-ChildItem $folder -Filter *.txt).Count; $last = Gist 'Как быстро всё забыть?'; $id = "gist-del:$($last.card.id)"
Tap $id 1; Must 'с первого раза не удаляет' (@(Get-ChildItem $folder -Filter *.txt).Count -eq $n); Shot "457-gist-del"; Tap $id 2; Must 'удалён вместе с файлом' ($n -eq 4 -and -not (Test-Path $last.file)); Tap "collapse" 1
Say "alive=$(if ($p.HasExited) { 'упал' } else { 'да' })"; Must 'Saar работает' (-not $p.HasExited)
Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^(ui: )?(gist|ears|talk|mini_open|drop gist) ' } | Out-File -Encoding utf8 shots\gist.txt
Stop-Process -Id $p.Id, $web.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_CALLS_TEST -ErrorAction SilentlyContinue
