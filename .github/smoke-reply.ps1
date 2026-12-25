# Часть 35 (0.48): ответ по-английски. Живая русская речь (ветка speech) играет в виртуальный микрофон, а в поле встаёт английский: скачать
# переводчик и распознавание одной кнопкой, держать клавишу диктовки с Shift, говорить без рук, строка Alt+Пробел, игра, раскладка,
# сломанный переводчик, память. Запускается из smoke.ps1; Shot, Tap, WaitLog, [M] — оттуда. Напечатанное сверяется с журналом Saar, а
# перевод — со словами, без которых он неверен.
"--- reply ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
function Say($text) { "reply: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Say "${what}: not in order" } }      # такие строки попадают в check.txt
. "$PSScriptRoot\speech.ps1"
. "$PSScriptRoot\weigh.ps1"
Speech ru-1 ru-3 ru-4 ru-5
function Press($keys) { foreach ($k in $keys) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero) } }
function Release($keys) { $k = @($keys); for ($i = $k.Count - 1; $i -ge 0; $i--) { [M]::keybd_event($k[$i], 0, 2, [UIntPtr]::Zero) } }
$ctrlAltD = 0x11, 0x12, 0x44; $replyKeys = 0x11, 0x12, 0x10, 0x44
$paper = "$env:TEMP\saar-reply.txt"
function Field {      # поле пишет файл по букве и отстаёт от Saar: ждать, пока текст перестанет меняться
  $was = $null
  for ($i = 0; $i -lt 60; $i++) {
    $now = try { if (Test-Path $paper) { [IO.File]::ReadAllText($paper) } else { '' } } catch { $null }
    if ($null -ne $now -and $now -ceq $was) { $same++ } else { $same = 0 }
    if ($same -ge 4) { break }
    $was = $now; Start-Sleep -Milliseconds 150
  }
  return "$was"
}
function Added($before) { $now = Field; if ($now.StartsWith($before)) { $now.Substring($before.Length) } else { "(прежний текст пропал) $now" } }
# Строка журнала: talk done secs=… took=… put=typed text=<по-английски> from=<что сказано>.
function English($line) { if ($line -match ' text=(.*?) from=') { $Matches[1].Trim() } else { '' } }
function Spoken($line) { if ($line -match ' from=(.*)$') { $Matches[1].Trim() } else { '' } }
function Ended { WaitLog '^talk (done|off)' 45 200 | Out-Null; Start-Sleep -Milliseconds 300; LastLog '^talk (done|off)' }
# Держать клавиши, сказать, отпустить; ответ — что вышло по журналу.
function Hold($what, $keys = $replyKeys, $shot = '') {
  LogMark; Press $keys; Start-Sleep -Milliseconds 700
  if ($shot) {
    $secs = ((Get-Item "$speech\$what.wav").Length - 44) / 32000; $clock = [Diagnostics.Stopwatch]::StartNew(); [Snd]::Start("$speech\$what.wav") | Out-Null
    Start-Sleep -Milliseconds ([int]($secs * 700)); Shot $shot; while ($clock.Elapsed.TotalSeconds -lt $secs + 0.5) { Start-Sleep -Milliseconds 50 }
  } else { [Snd]::Play("$speech\$what.wav") | Out-Null }
  Start-Sleep -Milliseconds 150; Release $keys; Ended
}
# Перевод верный: по-английски нет русских букв, а у каждого расслышанного слова из этих есть его английское. Распознавание порой ослышится
# («комуров», «лжет для человека») — спрашивать за это с переводчика нечестно, поэтому смотрим на то, что он получил.
$need = @{ 'психологи' = 'psycholog'; 'Аристотел' = 'Aristotle'; 'граффити' = 'graffiti'; 'это место' = 'this place'; 'свинь' = 'pig'; 'комар' = 'mosquito'; 'болезнь' = 'disease'; 'лж[её]т ли' = 'lying|lies'; 'микровыражени' = 'expression' }
function Checked($what, $line, $typed = $null) {
  $en = English $line; $ru = Spoken $line; $right = Right $said[$what] $ru; $words = @($need.Keys | Where-Object { $ru -match $_ })
  Say "$what right=$right% $($line -replace ' text=.*', '') | $en"
  Must "$what слышит" ($right -ge 80); Must "$what по-английски" ($en -and $en -notmatch '[а-яё]' -and $words.Count -and -not ($words | Where-Object { $en -notmatch $need[$_] }))
  if ($null -ne $typed) { Must "$what напечатано слово в слово" ($typed.Trim() -ceq $en) }
}
if ([Snd]::Open() -ne '00000000') { Say "микрофон: $(MicRule 1) $(MicState)" }
Must 'микрофон открыт' ([Snd]::Open() -eq '00000000')
# Две раскладки, как у людей: Alt+Shift и Ctrl+Shift в Windows их переключают, а клавиша ответа — нет.
& $ps5 -NoProfile -Command { $l = New-WinUserLanguageList en-US; $l.Add('ru-RU'); Set-WinUserLanguageList $l -Force }

StartSaar; $script:ver = 'reply'
# --- Из строки: чего не хватает — видно до скачивания, и это одна кнопка ---
[M]::SetCursorPos(200, 700) | Out-Null; Click; Start-Sleep 1; AltSpace; Start-Sleep 2; Keys "reply in english" 2; Shot "420-reply-quick"; Keys "{ENTER}" 2; Shot "421-reply-first"
$sw = [Diagnostics.Stopwatch]::StartNew(); LogMark; Tap "reply-get" 1; Shot "422-reply-get"
$words = WaitLog '^words-en get ready' 120; $ears = WaitLog '^ears get ready' 240
Say "скачано: ears=$ears words=$words за $([int]$sw.Elapsed.TotalSeconds) с"; Must 'всё одной кнопкой' ($words -and ($ears -or (LastLog '^ears get ready')))
Must 'клавиша с Shift занята' (WaitLog '^hotkey talk shift\+ctrl\+alt\+d ok' 6); Start-Sleep 2; Shot "423-reply-ready"; Tap "collapse" 1

# --- Держать и говорить: в поле — английский ---
$form = Start-Process $ps5 -PassThru -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', '.github\talkform.ps1', '-Out', $paper
for ($i = 0; $i -lt 60 -and -not [M]::Shown('Saar talk test'); $i++) { Start-Sleep -Milliseconds 500 }
function InField { [M]::SetCursorPos(500, 640) | Out-Null; Start-Sleep -Milliseconds 400; Click; Start-Sleep -Milliseconds 200; Keys '^{END}' 0; Start-Sleep -Milliseconds 200 }
InField; Start-Sleep 1; $lang = (LastLog '^kbd lang=') -replace ' .*?lang', ' lang'
$kbd = $script:mark = @(Get-Content shots\selftest.log -Encoding utf8).Count
$line = Hold 'ru-3' $replyKeys "424-reply-listen"; Start-Sleep -Milliseconds 400; Shot "425-reply-typed"; Checked 'ru-3' $line (Field)
Must 'переводчик проснулся, пока говорят' (LastLog '^ui: words-en loaded ruen'); Say "$(LastLog '^ui: words-en loaded')"
$before = Field; $line = Hold 'ru-4'; $new = Added $before; Checked 'ru-4' $line $new; Must 'продолжение с пробела' ($new -match '^ \S')
# Та же клавиша без Shift — по-прежнему по-русски.
$before = Field; $line = Hold 'ru-3' $ctrlAltD; $new = Added $before; Say "без Shift: $($line -replace ' text=.*', '') |$new"; Must 'без Shift — по-русски' ((Right $said['ru-3'] $new) -ge 80)
$moved = @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $kbd | Where-Object { $_ -match '^kbd .*show=lang' })
Say "раскладка: $(LastLog '^kbd lang=') переключений=$($moved.Count)"; Must 'раскладка не переключилась' (-not $moved.Count)
# А само Alt+Shift её переключает — значит, проверка выше что-то значит (Windows Server 2022 клавиш из проверки тут не слушает).
LogMark; Press 0x12, 0x10; Start-Sleep -Milliseconds 80; Release 0x12, 0x10; $by = WaitLog '^kbd lang=0419' 4 200 -quiet; Say "Alt+Shift переключает: $by"; if ($by) { Press 0x12, 0x10; Start-Sleep -Milliseconds 80; Release 0x12, 0x10; Start-Sleep 1 }

# --- Без рук: каждая фраза ложится переведённой на паузе ---
InField; $before = Field; LogMark; Press $replyKeys; Start-Sleep -Milliseconds 120; Release $replyKeys; Start-Sleep -Milliseconds 500; [Snd]::Play("$speech\ru-3.wav") | Out-Null; Start-Sleep 4; $first = Added $before; Shot "426-reply-free"
Say "без рук, первая фраза: $first"; Must 'фраза легла на паузе' ($first -match 'graffiti' -and $first -notmatch '[а-яё]')
[Snd]::Play("$speech\ru-1.wav") | Out-Null; Start-Sleep 4; Press $replyKeys; Start-Sleep -Milliseconds 120; Release $replyKeys; Ended | Out-Null; $all = Added $before
Say "без рук: $(LastLog '^talk (done|off)') |$all"; Must 'обе фразы по-английски, каждая один раз' (([regex]::Matches($all, 'graffiti')).Count -eq 1 -and $all -match 'Aristotle' -and $all -notmatch '[а-яё]')
Cost "только что говорили" 6
# Полминуты тишины — переводчик отпущен вместе с распознаванием.
LogMark; Must 'переводчик отпущен' (WaitLog '^ui: words-en rest' 50); Must 'распознавание закрылось' (WaitLog '^ears closed' 30); Start-Sleep 1; Cost "отпустили" 8; Must 'память вернулась' ($script:rows[-1].mb -le 200)

# --- Страница: в списке — английский и то, что сказано ---
Tap "open" 3; Tap "page:talk" 3; Shot "427-reply-list"; LogMark; Tap "reply-try" 1; [Snd]::Start("$speech\ru-3.wav") | Out-Null; Start-Sleep 4; Shot "428-reply-page"; Start-Sleep 3; Tap "talk-page" 0
$line = Ended; Start-Sleep 1; Shot "429-reply-page-done"; Must 'остаётся на странице' ($line -match 'put=page'); Checked 'ru-3' $line; Tap "collapse" 1

# --- В игре: говорит строка с FPS, а английский — в буфере ---
Set-Clipboard 'old'; $game = GameOn .github\gameform.ps1; Start-Sleep 3; LogMark; Press $replyKeys; Start-Sleep -Milliseconds 600; [Snd]::Start("$speech\ru-3.wav") | Out-Null; Start-Sleep 3; ShotTop "430-reply-game"; Start-Sleep 4; Release $replyKeys
$line = Ended; Start-Sleep -Milliseconds 400; ShotTop "431-reply-game-said"; Checked 'ru-3' $line; Must 'в игре не печатает' ($line -match 'put=game'); Must 'в игре — в буфере' ((Get-Clipboard -Raw) -ceq (English $line))
Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 4

# --- Файл переводчика пропал (антивирус, чистка диска): сказанное не теряется, а Saar говорит, что случилось ---
$dir = (Resolve-Path "$env:LOCALAPPDATA\*saar*\words" | Select-Object -First 1).Path
LogMark; WaitLog '^ui: words-en rest' 50 | Out-Null; Remove-Item "$dir\model.ruen*" -Force; InField; $before = Field; Set-Clipboard 'old'; $line = Hold 'ru-5'; Start-Sleep -Milliseconds 700; Shot "432-reply-broken"
Say "без файла: $line"; Must 'не вышло — сказано почему' ($line -match 'put=words'); Must 'сказанное в буфере' ((Right $said['ru-5'] (Get-Clipboard -Raw)) -ge 80); Must 'поле не тронуто' ((Field) -ceq $before)
Tap "open" 3; Tap "page:talk" 3; Shot "433-reply-lost"; LogMark; Tap "reply-get" 1; Must 'скачан снова' (WaitLog '^words-en get ready' 90); Tap "collapse" 1
InField; $before = Field; $line = Hold 'ru-5'; Checked 'ru-5' $line (Added $before)
# --- Удалить: сначала переспрашивает, потом файлов нет и клавиша свободна ---
Tap "open" 3; Tap "page:talk" 3; Tap "reply-remove" 1; Shot "434-reply-ask"; LogMark; Tap "reply-remove" 2; Shot "435-reply-removed"
Must 'файлы удалены' (-not (Get-ChildItem $dir -Filter '*.*en.*' -ErrorAction SilentlyContinue | Where-Object { $_.Name -match 'ruen|uken' })); Must 'клавиша свободна' (WaitLog '^hotkey talk shift\+ctrl\+alt\+d off' 5)
Tap "collapse" 1
Say "alive=$(if ($p.HasExited) { 'упал' } else { 'да' })"; Must 'Saar работает' (-not $p.HasExited)
Stop-Process -Id $p.Id, $form.Id -Force -ErrorAction SilentlyContinue
& $ps5 -NoProfile -Command { Set-WinUserLanguageList (New-WinUserLanguageList en-US) -Force }      # следующая часть печатает латиницей
