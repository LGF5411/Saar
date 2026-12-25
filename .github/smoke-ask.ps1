# Часть 34 (0.47): спросить Claude голосом. Мышь держит жучка, живая русская речь играет в виртуальный микрофон, а окно Claude открывает
# страницу с такой же разметкой и полем (claude-page.html): настоящий чат без входа не показать. Что легло в поле и нажат ли Enter,
# записывает сервер страницы (chat.py). Запускается из smoke.ps1; Shot, Tap, WaitLog, [M] — оттуда.
"--- ask ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$env:SAAR_CALLS_TEST = "http://127.0.0.1:8127/claude-page.html"
$script:shotH = 740
function Say($text) { "ask: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Say "${what}: not in order" } }      # такие строки попадают в check.txt
. "$PSScriptRoot\speech.ps1"
Speech ru-1 ru-2 ru-3
$chat = "$env:TEMP\saar-chat.txt"; [IO.File]::WriteAllText($chat, '')
$web = Start-Process python -PassThru -WindowStyle Hidden -ArgumentList "`"$PSScriptRoot\chat.py`"", '8127', "`"$PSScriptRoot`"", "`"$chat`""
# Что сейчас в поле чата: страница рассказывает об этом, когда буквы перестают появляться.
function InChat {
  $was = $null; $same = 0
  for ($i = 0; $i -lt 60; $i++) {
    $now = Get-Content $chat -Encoding utf8 | Where-Object { $_ -like '/said/*' } | Select-Object -Last 1
    if ($now -ceq $was) { $same++ } else { $same = 0 }
    if ($same -ge 6) { break }
    $was = $now; Start-Sleep -Milliseconds 200
  }
  if ($was) { ($was.Substring(6) -replace '\s+', ' ').Trim() } else { '' }
}
function LogText($line) { ($line -replace '^talk done .*? text=', '').Trim() }
function Grab($at) { [M]::SetCursorPos($at[0], $at[1]) | Out-Null; Start-Sleep -Milliseconds 600; LogMark; [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero) }
function LetGo { [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Ended { WaitLog '^talk (done|off)' 45 200 | Out-Null; Start-Sleep -Milliseconds 300; LastLog '^talk (done|off)' }
# Зажать, сказать, отпустить; ответ — что вышло по журналу Saar.
function AskBug($what, $at, $shot = '') {
  Grab $at; Start-Sleep -Milliseconds 1200
  if ($shot) {
    # Занятая машина начинает играть с задержкой: отпустить жучка точно после конца записи.
    $secs = ((Get-Item "$speech\$what.wav").Length - 44) / 32000; $clock = [Diagnostics.Stopwatch]::StartNew(); [Snd]::Start("$speech\$what.wav") | Out-Null
    Start-Sleep -Milliseconds ([int]($secs * 700)); Shot $shot; while ($clock.Elapsed.TotalSeconds -lt $secs + 0.8) { Start-Sleep -Milliseconds 50 }
  } else { [Snd]::Play("$speech\$what.wav") | Out-Null }
  Start-Sleep -Milliseconds 200; LetGo; Ended
}
function Heard($what, $line) {
  $text = LogText $line; $right = Right $said[$what] $text
  Say "$what right=$right% $($line -replace ' text=.*', '') | $text"; Must "$what слышит" ($right -ge 80); Must "$what — вопрос" ($line -match 'put=claude')
}
$ctrlAltSpace = 0x11, 0x12, 0x20
function Press($keys) { foreach ($k in $keys) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero) } }
function Release($keys) { $k = @($keys); for ($i = $k.Count - 1; $i -ge 0; $i--) { [M]::keybd_event($k[$i], 0, 2, [UIntPtr]::Zero) } }
if ([Snd]::Open() -ne '00000000') { Say "микрофон: $(MicRule 1) $(MicState)" }
Must 'микрофон открыт' ([Snd]::Open() -eq '00000000')

# --- Обновился с 0.41.1: «Что нового» — тихо и сразу за все версии, по нажатию новинка открывается ---
$env:SAAR_NEWS_TEST = "0.41.1"; StartSaar; Remove-Item Env:SAAR_NEWS_TEST
Must 'сказал, что нового' (WaitLog 'news shown ask,cs,hear,talk,modes,calls' 45 200); Start-Sleep 1; Shot "399-news-capsule"; Tap "open" 3; Shot "399b-news-card"
LogMark; Tap "news-go:hear" 2; Must 'новинка открывается' (WaitLog '^ui: news go hear' 4 200); Shot "399c-news-go"; Tap "collapse" 2

# --- Слушать ещё нечем: держат жучка — островок показывает, что скачать, а Claude не открывается ---
Grab (Pos 'claude'); Start-Sleep -Milliseconds 1500; LetGo; $page = WaitLog '^ui: map .*"talk-get"' 6 200; Start-Sleep 1; Shot "400-ask-first"
Must 'показал, что скачать' $page; Must 'Claude не открылся' (-not (WaitLog 'mini open=Some' 1 200 -quiet))
LogMark; Tap "talk-get" 1; Must 'скачалось' (WaitLog '^ears get ready' 240); Start-Sleep 2; Shot "401-ask-ready"; Tap "collapse" 2

# --- Чата нет: вопрос открывает новый, уже подставленный ---
$line = AskBug 'ru-3' (Pos 'claude') "402-ask-listen"; Heard 'ru-3' $line
WaitLog '^mini_open claude q=true' 5 200 | Out-Null; $url = LastLog '^mini_open claude'; Say $url
Must 'вопрос в адресе нового чата' ($url -match 'len=(\d+)' -and [int]$Matches[1] -gt 24 + (LogText $line).Length)
WaitLog 'mini open=Some\("claude"\)' 10 | Out-Null; Start-Sleep 1; Shot "403-ask-new"; Start-Sleep 6

# --- Чат открыт, курсор в поле: вопрос печатается туда, а Enter остаётся за человеком ---
$line = AskBug 'ru-1' (Pos 'claude') "404-ask-open"; Heard 'ru-1' $line; $was = InChat; Shot "405-ask-typed"
Say "$(LastLog '^ask put') | $was"; Must 'лёг в поле' ((LastLog '^ask put') -match 'put=typed place=field'); Must 'слово в слово' ($was -eq (LogText $line))
# Жучок на самом окне — то же самое: он сидит на верхней кромке, слева.
$line = AskBug 'ru-2' @(($cx - 163), 64) "406-ask-window"; Heard 'ru-2' $line; $now = InChat
Say "$(LastLog '^ask put') | $now"; Must 'с жучка на окне — туда же, через пробел' ($now -eq "$was $(LogText $line)"); $was = $now
# С клавиатуры, когда впереди другая программа.
Start-Sleep 4; [M]::SetCursorPos(90, 600) | Out-Null; Start-Sleep -Milliseconds 300; Click; Start-Sleep 1
LogMark; Press $ctrlAltSpace; Start-Sleep -Milliseconds 1300; [Snd]::Play("$speech\ru-3.wav") | Out-Null; Start-Sleep -Milliseconds 200; Release $ctrlAltSpace; $line = Ended; Heard 'ru-3' $line; $now = InChat; Shot "407-ask-keys"
Say "$(LastLog '^ask put') | $now"; Must 'Ctrl+Alt+Пробел — в то же поле' ($now -eq "$was $(LogText $line)")
# Мышь отпустили мимо островка: Saar заметил это сам.
Start-Sleep 4; $was = $now; Grab (Pos 'claude'); Start-Sleep -Milliseconds 1200; [M]::SetCursorPos(60, 560) | Out-Null; [Snd]::Play("$speech\ru-2.wav") | Out-Null; LetGo; $sw = [Diagnostics.Stopwatch]::StartNew(); $line = Ended; Heard 'ru-2' $line
$now = InChat; Say "отпустили мимо: через $([int]$sw.Elapsed.TotalSeconds) с | $now"; Must 'отпустили мимо — вопрос не потерялся' ($now -eq "$was $(LogText $line)")
Must 'Enter не нажат' (-not (Select-String -Path $chat -Pattern '^/sent' -Quiet))

# --- Курсора в поле нет: вопрос в буфере, а жучок на окне подсказывает Ctrl+V ---
# Новый текст в буфере — рядом с капсулой кнопки, и жучок подвинулся: взять его там, где он теперь.
[M]::SetCursorPos($cx, 260) | Out-Null; Start-Sleep -Milliseconds 400; Click; Start-Sleep 1; LogMark; Set-Clipboard 'old'; WaitLog '^ui: map .*"drop:claude"' 6 200 | Out-Null; Start-Sleep 1
$line = AskBug 'ru-3' (Pos 'claude'); Heard 'ru-3' $line; WaitLog '^ask put' 5 200 | Out-Null; Start-Sleep 1; Shot "408-ask-clip"
Say "$(LastLog '^ask put')"; Must 'курсора нет — в буфер' ((LastLog '^ask put') -match 'put=clip place=chat' -and (Get-Clipboard -Raw) -eq (LogText $line)); Must 'поле не тронуто' ((InChat) -eq $now)

# --- Обычные нажатия остались нажатиями: короткое Ctrl+Alt+Пробел и неспешное на жучка ---
LogMark; Hotkey 0x20; Must 'Ctrl+Alt+Пробел закрывает' (WaitLog 'mini open=None' 6 200); Start-Sleep 1
LogMark; Hotkey 0x20; Must 'и открывает' (WaitLog 'mini open=Some\("claude"\)' 6 200); Start-Sleep 1
LogMark; Tap "claude" 1; Must 'нажатие на жучка закрывает' (WaitLog 'mini open=None' 6 200); Start-Sleep 1
Grab (Pos 'claude'); Start-Sleep -Milliseconds 700; LetGo; Must 'неспешное молчаливое нажатие открывает' (WaitLog 'mini open=Some\("claude"\)' 10 200); Say "неспешно: $(LastLog '^talk (done|off)')"; Start-Sleep 2; Shot "409-ask-slow"
Tap "claude" 1

# --- «Диктовка»: вопросы — в списке последних фраз ---
Tap "open" 3; Tap "page:talk" 3; Shot "410-ask-page"; Tap "collapse" 1
Say "alive=$(if ($p.HasExited) { 'упал' } else { 'да' })"; Must 'Saar работает' (-not $p.HasExited)
Stop-Process -Id $p.Id, $web.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_CALLS_TEST -ErrorAction SilentlyContinue
