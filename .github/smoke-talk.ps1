# Часть 29 (0.44): диктовка живой русской речью. Записи (ветка speech) играют в виртуальную звуковую карту (sound-card.ps1), а Saar
# слушает её как микрофон: скачать распознавание, держать клавишу и говорить, без рук, на странице, в игре, с выключенным микрофоном.
# Запускается из smoke.ps1; Shot, Tap, WaitLog, [M] — оттуда. Напечатанное сверяется и с журналом, и с тем, что было сказано.
"--- talk ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
function Say($text) { "talk: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Say "${what}: not in order" } }      # такие строки попадают в check.txt
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Snd {
  [DllImport("winmm.dll", CharSet = CharSet.Unicode)] static extern bool PlaySoundW(string file, IntPtr module, uint flags);
  public static bool Play(string file) { return PlaySoundW(file, IntPtr.Zero, 0x20000); }              // до конца записи
  public static bool Start(string file) { return PlaySoundW(file, IntPtr.Zero, 0x20001); }             // и сразу вернуться
  [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Devices { }
  [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IDevices { int Skip(); int GetDefault(int flow, int role, out IDevice device); }
  [Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IDevice { int Activate(ref Guid id, int context, IntPtr options, [MarshalAs(UnmanagedType.IUnknown)] out object it); }
  [Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IVolume { int a(); int b(); int c(); int d(); int e(); int f(); int g(); int h(); int i(); int j(); int k();
    int SetMute([MarshalAs(UnmanagedType.Bool)] bool on, IntPtr context); int GetMute([MarshalAs(UnmanagedType.Bool)] out bool on); }
  static IVolume Mic() {
    IDevice device; ((IDevices)new Devices()).GetDefault(1, 0, out device);
    Guid id = typeof(IVolume).GUID; object it; device.Activate(ref id, 23, IntPtr.Zero, out it); return (IVolume)it;
  }
  [StructLayout(LayoutKind.Sequential, Pack = 2)] struct Wave { public ushort Tag, Channels; public uint Rate, Bytes; public ushort Align, Bits, More; }
  [Guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IClient { [PreserveSig] int Initialize(int mode, uint flags, long buffer, long period, ref Wave format, IntPtr session); }
  // Даёт ли Windows слушать микрофон: 0 — да, 80070005 — закрыт для программ.
  public static string Open() {
    IDevice device; ((IDevices)new Devices()).GetDefault(1, 0, out device);
    Guid id = typeof(IClient).GUID; object it; device.Activate(ref id, 23, IntPtr.Zero, out it);
    var w = new Wave { Tag = 3, Channels = 1, Rate = 16000, Bytes = 64000, Align = 4, Bits = 32 };
    return ((IClient)it).Initialize(0, 0x88000000, 10000000, 0, ref w, IntPtr.Zero).ToString("X8");
  }
  public static void Mute(bool on) { Mic().SetMute(on, IntPtr.Zero); }
  public static bool Muted() { bool on; Mic().GetMute(out on); return on; }
}
"@
$speech = "$env:TEMP\saar-speech"; New-Item -ItemType Directory -Force $speech | Out-Null
$from = 'https://raw.githubusercontent.com/LGF5411/Saar/speech'
foreach ($f in 'ru/phrases.json', 'en/phrases.json', 'ru/1.wav', 'ru/2.wav', 'ru/3.wav', 'ru/4.wav', 'ru/5.wav', 'en/5.wav') { Invoke-WebRequest "$from/$f" -OutFile "$speech\$($f -replace '/', '-')" }
$said = @{}; foreach ($l in 'ru', 'en') { foreach ($x in Get-Content "$speech\$l-phrases.json" -Raw -Encoding utf8 | ConvertFrom-Json) { $said["$l-$($x.file -replace '.wav')"] = $x.said } }
# Ровный шум комнаты, три секунды: слов в нём нет.
$n = 16000 * 3; $rnd = New-Object Random 7; $bytes = New-Object byte[] (44 + $n * 2); $w = New-Object System.IO.BinaryWriter (New-Object System.IO.MemoryStream (, $bytes))
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $n * 2)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]16000); $w.Write([int]32000); $w.Write([int16]2); $w.Write([int16]16)
$w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]($n * 2)); for ($i = 0; $i -lt $n; $i++) { $w.Write([int16]$rnd.Next(-300, 300)) }
[IO.File]::WriteAllBytes("$speech\noise.wav", $bytes)

function Press($keys) { foreach ($k in $keys) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero) } }
function Release($keys) { $k = @($keys); for ($i = $k.Count - 1; $i -ge 0; $i--) { [M]::keybd_event($k[$i], 0, 2, [UIntPtr]::Zero) } }
$ctrlAltD = 0x11, 0x12, 0x44
function Short { Press $ctrlAltD; Start-Sleep -Milliseconds 120; Release $ctrlAltD }
$paper = "$env:TEMP\saar-field.txt"
# Поле пишет файл по букве и отстаёт от Saar: ждать, пока текст перестанет меняться.
function Field {
  $was = $null
  for ($i = 0; $i -lt 60; $i++) {
    $now = try { if (Test-Path $paper) { [IO.File]::ReadAllText($paper) } else { '' } } catch { $null }
    if ($null -ne $now -and $now -ceq $was) { $same++ } else { $same = 0 }
    if ($same -ge 4) { break }
    $was = $now; Start-Sleep -Milliseconds 150
  }
  return "$was"
}
# Что прибавилось в поле. Прежнего текста там уже нет — показать всё: значит, его стёрли.
function Added($before) { $now = Field; if ($now.StartsWith($before)) { $now.Substring($before.Length) } else { "(прежний текст пропал) $now" } }
function LogText($line) { ($line -replace '^talk done .*? text=', '').Trim() }
# Доля слов, услышанных верно: без знаков, больших букв и «ё».
function Words($t) { @(($t.ToLower() -replace 'ё', 'е' -replace "[^\p{L}\p{N}' ]", ' ') -split '\s+' | Where-Object { $_ }) }
function Right($said, $got) {
  $a = Words $said; $b = Words $got; if (-not $a.Count) { return 0 }
  $row = @(0..$b.Count)
  for ($i = 1; $i -le $a.Count; $i++) {
    $prev = $row[0]; $row[0] = $i
    for ($j = 1; $j -le $b.Count; $j++) { $was = $row[$j]; $row[$j] = [Math]::Min([Math]::Min($row[$j] + 1, $row[$j - 1] + 1), $prev + [int]($a[$i - 1] -ne $b[$j - 1])); $prev = $was }
  }
  return [int](100 * (1 - $row[$b.Count] / $a.Count))
}
# Держать клавиши, сказать, отпустить; ответ — что вышло по журналу Saar.
function Hold($what, $keys = $ctrlAltD, $shot = '') {
  LogMark; Press $keys; Start-Sleep -Milliseconds 700
  if ($shot) { [Snd]::Start("$speech\$what.wav") | Out-Null; Start-Sleep -Milliseconds 5200; Shot $shot; Start-Sleep -Milliseconds 3300 } else { [Snd]::Play("$speech\$what.wav") | Out-Null }
  Start-Sleep -Milliseconds 150; Release $keys
  WaitLog '^talk (done|off)' 45 200 | Out-Null
  return LastLog '^talk (done|off)'
}
function Checked($what, $line, $typed) {
  $text = LogText $line; $right = Right $said[$what] $text
  Say "$what right=$right% $($line -replace ' text=.*', '') | $text"
  Must "$what слышит" ($right -ge 80)
  if ($null -ne $typed) { Must "$what напечатано слово в слово" ($typed.Trim() -eq $text) }
}
Must 'микрофон есть' (-not [Snd]::Muted())
# Микрофон для программ — «Параметры → Конфиденциальность → Микрофон». На сборочной Windows он закрыт, и записи в реестре пользователя
# не помогают: открывает только правило для всего ПК (так же делают проверки cubeb в Firefox).
$consent = 'SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone'
$rules = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'
function MicState { "open=$([Snd]::Open()) $(("HKLM:\$consent", "HKCU:\$consent", "HKCU:\$consent\NonPackaged" | ForEach-Object { "$($_.Substring(0, 4))=$((Get-ItemProperty $_ -ErrorAction SilentlyContinue).Value)" }) -join ' ') policy=$((Get-ItemProperty $rules -ErrorAction SilentlyContinue).LetAppsAccessMicrophone)" }
# 1 — открыть, 2 — закрыть. Ответ — что понадобилось, чтобы Windows заметила правило.
function MicRule($value) {
  if (-not (Test-Path $rules)) { New-Item $rules -Force | Out-Null }
  Set-ItemProperty $rules -Name LetAppsAccessMicrophone -Type DWord -Value $value
  foreach ($how in 'сразу', 'camsvc', 'Audiosrv') {
    if ($how -ne 'сразу') { Restart-Service $how -Force -ErrorAction SilentlyContinue }
    for ($i = 0; $i -lt 10; $i++) { if (([Snd]::Open() -eq '00000000') -eq ($value -eq 1)) { return $how }; Start-Sleep -Milliseconds 500 }
  }
  return 'не вышло'
}
Say "микрофон для программ: $(MicState)"

StartSaar
$talkMark = $script:mark
# --- Скачать распознавание: остановить посередине, продолжить с того же места ---
Tap "open" 3; Tap "page:talk" 3; Shot "340-talk-first"
$sw = [Diagnostics.Stopwatch]::StartNew(); LogMark; Tap "talk-get" 0
for ($i = 0; $i -lt 40; $i++) { $part = Get-ChildItem "$env:LOCALAPPDATA\*saar*\voice\*.part" -ErrorAction SilentlyContinue | Sort-Object Length | Select-Object -Last 1; if ($part -and $part.Length -gt 30MB) { break }; Start-Sleep -Milliseconds 200 }
WaitLog '^ui: map .*"talk-hold"' 6 100 | Out-Null; Tap "talk-hold" 1; Shot "341-talk-paused"
$part = Get-ChildItem "$env:LOCALAPPDATA\*saar*\voice\*.part" -ErrorAction SilentlyContinue | Sort-Object Length | Select-Object -Last 1
Say "paused: $(LastLog '^ears get') part=$([int]($part.Length / 1MB)) MB"
if (LastLog '^ears get ready') { Say 'скачалось раньше, чем успели остановить' } else { LogMark; Tap "talk-get" 1; WaitLog '^ears get ready' 240 | Out-Null }
$dir = (Resolve-Path "$env:LOCALAPPDATA\*saar*\voice" | Select-Object -First 1).Path
Say "download: $(LastLog '^ears get') in $([int]$sw.Elapsed.TotalSeconds) s, files: $((Get-ChildItem $dir | ForEach-Object { "$($_.Name)=$($_.Length)" }) -join ' ')"
WaitLog '^hotkey talk ctrl\+alt\+d ok' 5 | Out-Null; Start-Sleep 1; Shot "342-talk-ready"; Tap "collapse" 1

# --- Держать и говорить: текст в обычном окне ---
$form = Start-Process $ps5 -PassThru -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', '.github\talkform.ps1', '-Out', $paper
for ($i = 0; $i -lt 60 -and -not [M]::Shown('Saar talk test'); $i++) { Start-Sleep -Milliseconds 500 }
function InField { [M]::SetCursorPos(500, 640) | Out-Null; Start-Sleep -Milliseconds 400; Click; Start-Sleep -Milliseconds 200; Keys '^{END}' 0; Start-Sleep -Milliseconds 200 }      # щелчок мог попасть в сам текст
InField
# Микрофон закрыт — сказать об этом сразу и дать кнопку в «Параметры»; открыли — слушать без перезапуска Saar.
if ([Snd]::Open() -eq '00000000') { Say "закрыть: $(MicRule 2)" }
Say "закрыт: $(MicState)"; LogMark; Press $ctrlAltD; WaitLog '^talk off denied' 6 100 | Out-Null; WaitLog '^ui: map .*"drop:fix"' 4 100 | Out-Null; Start-Sleep -Milliseconds 500; Shot "343-talk-denied"; Release $ctrlAltD; Must 'сказано, что микрофон закрыт' ((LastLog '^talk (done|off)') -eq 'talk off denied')
Say "открыть: $(MicRule 1)"; Say "открыт: $(MicState)"
# Без микрофона дальше проверять нечего: пять минут одних и тех же отказов.
if ([Snd]::Open() -ne '00000000') { Must 'микрофон открылся' $false; Stop-Process -Id $p.Id, $form.Id -Force -ErrorAction SilentlyContinue; return }
[M]::SetCursorPos(200, 700) | Out-Null; Start-Sleep 5; InField
$line = Hold 'ru-1' -shot "343-talk-listen"; Start-Sleep -Milliseconds 400; Shot "344-talk-typed"; Checked 'ru-1' $line (Field)
$v = Get-Process saar-voice -ErrorAction SilentlyContinue | Select-Object -First 1
Say "$(LastLog '^ears ready') memory=$([int]($v.PrivateMemorySize64 / 1MB)) MB working=$([int]($v.WorkingSet64 / 1MB)) MB"
# Палец соскользнул с клавиши и тут же вернулся: диктовка одна, пропасть ничего не должно. Продолжение начинается с пробела.
function Ends($count) {
  for ($i = 0; $i -lt 90; $i++) { $all = @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match '^talk (done|off)' }); if ($all.Count -ge $count) { break }; Start-Sleep -Milliseconds 500 }
  Start-Sleep -Milliseconds 400; return $all
}
$before = Field; LogMark; Press $ctrlAltD; Start-Sleep -Milliseconds 600; [Snd]::Play("$speech\ru-1.wav") | Out-Null; Release $ctrlAltD; Start-Sleep -Milliseconds 90
Press $ctrlAltD; Start-Sleep -Milliseconds 300; [Snd]::Play("$speech\ru-3.wav") | Out-Null; Start-Sleep -Milliseconds 100; Release $ctrlAltD
$one = @(Ends 1); $new = (Added $before); $right = Right "$($said['ru-1']) $($said['ru-3'])" $new
Say "соскользнул: $($one[0] -replace ' text=.*', '') right=$right% |$new"; Must 'продолжение с пробела' ($new -match '^ \S'); Must 'соскользнул — сказано всё' ($right -ge 80)
# Следующую можно говорить, пока прошлая ещё пишется: лягут по порядку.
$before = Field; LogMark; Press $ctrlAltD; Start-Sleep -Milliseconds 600; [Snd]::Play("$speech\ru-2.wav") | Out-Null; Release $ctrlAltD; Start-Sleep -Milliseconds 450
Press $ctrlAltD; Start-Sleep -Milliseconds 600; [Snd]::Play("$speech\ru-3.wav") | Out-Null; Start-Sleep -Milliseconds 100; Release $ctrlAltD
$two = @(Ends 2); $two | ForEach-Object { Say "подряд: $($_ -replace ' text=.*', '')" }
$new = (Added $before); Must 'по порядку' ($two.Count -eq 2 -and $new.Trim() -eq "$(LogText $two[0]) $(LogText $two[1])"); Say "подряд: right=$(Right "$($said['ru-2']) $($said['ru-3'])" $new)% |$new"

# --- Тишина и шум: ничего не печатается ---
$before = Field; LogMark; Press $ctrlAltD; Start-Sleep 2; Release $ctrlAltD; WaitLog '^talk off silence' 20 200 | Out-Null; Start-Sleep -Milliseconds 400; Shot "345-talk-silence"; Say "тишина: $(LastLog '^talk (done|off)')"
$line = Hold 'noise'; Say "шум: $line"; Must 'в шуме слов нет' ($line -match '^talk off silence'); Must 'поле не тронуто' ((Field) -eq $before)

# --- Без рук: фраза ложится сразу, на паузе; второе нажатие — конец; замолчал — закончит сам ---
$before = Field; LogMark; Short; Start-Sleep -Milliseconds 500; [Snd]::Play("$speech\ru-3.wav") | Out-Null; Start-Sleep 3; $first = (Added $before); Shot "346-talk-free"
Say "без рук, первая фраза до конца диктовки: $first"; Must 'фраза легла на паузе' ((Right $said['ru-3'] $first) -ge 80)
[Snd]::Play("$speech\ru-5.wav") | Out-Null; Start-Sleep 3; Short; WaitLog '^talk (done|off)' 30 200 | Out-Null; Start-Sleep -Milliseconds 500; $all = (Added $before)
Say "без рук: $(LastLog '^talk (done|off)') right=$(Right "$($said['ru-3']) $($said['ru-5'])" $all)% |$all"; Must 'обе фразы' ((Right "$($said['ru-3']) $($said['ru-5'])" $all) -ge 80); Must 'напечатано один раз' (([regex]::Matches($all, 'граффити')).Count -eq 1)
$before = Field; LogMark; Short; Start-Sleep -Milliseconds 500; [Snd]::Play("$speech\en-5.wav") | Out-Null; $sw.Restart(); WaitLog '^talk off said' 30 200 | Out-Null
$all = (Added $before); Say "замолчал: закончил сам через $([int]$sw.Elapsed.TotalSeconds) с, по-английски right=$(Right $said['en-5'] $all)% |$all"; Must 'английский без переключения' ((Right $said['en-5'] $all) -ge 80)

# --- Из строки: карточка сворачивается, фокус возвращается в поле ---
InField; $before = Field; AltSpace; Start-Sleep 2; Keys "dictation" 2; Shot "347-talk-quick"; LogMark; Keys "{ENTER}" 1; Start-Sleep 1; Shot "348-talk-from-quick"; [Snd]::Play("$speech\ru-4.wav") | Out-Null; Start-Sleep 2; Short
WaitLog '^talk (done|off)' 30 200 | Out-Null; Start-Sleep -Milliseconds 500; $all = (Added $before); Say "из строки: $((LastLog '^talk (done|off)') -replace ' text=.*', '') right=$(Right $said['ru-4'] $all)% |$all"; Must 'из строки — в то же поле' ((Right $said['ru-4'] $all) -ge 80)
# То же с плитки в «Работе».
$before = Field; Tap "open" 3; Tap "mode:work" 2; Shot "349-talk-tile"; LogMark; Tap "talk-go" 1; [Snd]::Play("$speech\ru-3.wav") | Out-Null; Start-Sleep 2; Short
WaitLog '^talk (done|off)' 30 200 | Out-Null; Start-Sleep -Milliseconds 500; $all = (Added $before); Say "с плитки: right=$(Right $said['ru-3'] $all)% |$all"; Must 'с плитки — в то же поле' ((Right $said['ru-3'] $all) -ge 80)

# --- Поле на сайте ---
Start-Process $edge -ArgumentList '--no-first-run', '--no-default-browser-check', "--user-data-dir=$env:TEMP\saar-edge-talk", '--window-position=40,150', '--window-size=940,600', ("file:///" + ("$PWD\.github\talk-page.html" -replace '\\', '/'))
$page = { Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like 'Saar talk page*' } | Select-Object -First 1 }
$title = { (& $page).MainWindowTitle }
for ($i = 0; $i -lt 40 -and -not (& $page); $i++) { Start-Sleep 1 }
# Браузер бывает и позади окна с полем: щелчок достался бы не ему.
Start-Sleep 2; if (& $page) { [M]::Front((& $page).MainWindowHandle) }; Start-Sleep 1; [M]::SetCursorPos(500, 600) | Out-Null; Start-Sleep -Milliseconds 300; Click; Start-Sleep 1
$line = Hold 'ru-4'; Start-Sleep 1; Shot "350-talk-site"; $text = LogText $line; $t = & $title; Checked 'ru-4' $line $null
Say "сайт: $t"; Must 'на сайте весь текст' ($text.Length -gt 20 -and $t -like "*words=$(@($text -split '\s+').Count) end=$($text.Substring($text.Length - 16))*")
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1

# --- Печатать некуда: рабочий стол. Текст в буфере, рядом с капсулой — что с ним сделать ---
$shell = New-Object -ComObject Shell.Application; NoDialog; $shell.MinimizeAll(); Start-Sleep 2; [M]::SetCursorPos(700, 500) | Out-Null; Click; Start-Sleep 1
Set-Clipboard 'old'; $line = Hold 'ru-3'; Start-Sleep -Milliseconds 700; Shot "351-talk-desktop"; Say "рабочий стол: $line"; Must 'некуда печатать' ($line -match 'put=desktop'); Must 'текст в буфере' ((Get-Clipboard -Raw) -eq (LogText $line))
LogMark; Hover "drop:note"; Tap "drop:note" 1; WaitLog 'drop note kind=text' 4 | Out-Null; $shell.UndoMinimizeAll(); Start-Sleep 2

# --- Микрофон выключен: «Включить» рядом с капсулой ---
InField; [Snd]::Mute($true); LogMark; Press $ctrlAltD; Start-Sleep -Milliseconds 700; Release $ctrlAltD; WaitLog '^talk off muted' 10 200 | Out-Null; Start-Sleep -Milliseconds 700; Shot "352-talk-muted"
Hover "drop:fix"; Tap "drop:fix" 1; Must 'микрофон включился' (-not [Snd]::Muted()); [Snd]::Mute($false)

# --- Страница: большая кнопка записывает сюда; другая клавиша ---
Tap "open" 3; Tap "page:talk" 3; LogMark; Tap "talk-page" 1; [Snd]::Start("$speech\ru-1.wav") | Out-Null; Start-Sleep 6; Shot "353-talk-page"; Start-Sleep 4; Tap "talk-page" 0
WaitLog '^talk (done|off)' 30 200 | Out-Null; Start-Sleep 1; Shot "354-talk-list"; $line = LastLog '^talk (done|off)'; Must 'остаётся на странице' ($line -match 'put=page'); Checked 'ru-1' $line $null
LogMark; Tap "talk-key:f8" 1; WaitLog '^hotkey talk f8 ok' 5 | Out-Null; Tap "collapse" 1; InField; $before = Field; $line = Hold 'ru-3' @(0x77); Say "F8: $($line -replace ' text=.*', '')"; Must 'F8 печатает' ((Added $before).Trim() -eq (LogText $line) -and $line -match 'put=typed')

# --- В игре: говорит строка с FPS, текст — в буфере ---
$game = GameOn .github\gameform.ps1; Start-Sleep 3; LogMark; Press @(0x77); Start-Sleep -Milliseconds 600; [Snd]::Start("$speech\ru-3.wav") | Out-Null; Start-Sleep 3; ShotTop "355-talk-game"; Start-Sleep 4; Release @(0x77)
WaitLog '^talk (done|off)' 40 200 | Out-Null; Start-Sleep -Milliseconds 600; ShotTop "356-talk-game-said"; $line = LastLog '^talk (done|off)'; Say "в игре: $line"; Must 'в игре не печатает' ($line -match 'put=game'); Must 'в игре — в буфере' ((Get-Clipboard -Raw) -eq (LogText $line))
Stop-Process -Id $game.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 4

# --- Замолчали: через полминуты программа закрыта и ничего не занимает; удалить — и файлов нет ---
LogMark; WaitLog '^ears closed' 45 | Out-Null; Start-Sleep 1; Must 'распознавание закрылось' (-not (Get-Process saar-voice -ErrorAction SilentlyContinue))
Tap "open" 3; Tap "page:talk" 3; Tap "talk-remove" 1; Tap "talk-remove" 3; Shot "357-talk-removed"; Must 'файлы удалены' (-not (Get-ChildItem $dir -ErrorAction SilentlyContinue)); Tap "collapse" 1
Must 'диктовка — не созвон' (-not (Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $talkMark | Where-Object { $_ -match 'scene call start' }))
Say "alive=$(-not $p.HasExited)"
Stop-Process -Id $p.Id, $form.Id -Force -ErrorAction SilentlyContinue
