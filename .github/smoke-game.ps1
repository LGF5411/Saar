# Части 15–18: игровая строка и FPS, утро и вечер, вопросы Claude, индикаторы и загрузки.
# Запускается из smoke.ps1 (smoke=game или полная проверка); Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
StartSaar
# --- Часть 15: игровая строка — «игра» на весь экран, строка справа сверху, Ctrl+Shift+стрелки, FPS, пинг ---
"--- game bar ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$pm = "src-tauri\target\release\bin\PresentMon.exe"
if (Test-Path $pm) {
  $sig = Get-AuthenticodeSignature $pm
  "presentmon: $((Get-Item $pm).Length) bytes sha256=$((Get-FileHash $pm -Algorithm SHA256).Hash) sig=$($sig.Status) $($sig.SignerCertificate.Subject)" | Out-File -Append shots\info.txt
} else { "presentmon: missing $pm" | Out-File -Append shots\info.txt }
$gp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$PSScriptRoot\gameform.ps1"
Start-Sleep 4
[M]::SetCursorPos(500, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 4
for ($i = 0; $i -lt 12; $i++) { [M]::SetCursorPos(400 + $i * 15, 620) | Out-Null; Start-Sleep -Milliseconds 120; if ($i % 4 -eq 3) { Click } }
Start-Sleep 5
ShotTop "80-game-right"
"game d3d: $((Get-Content "$env:TEMP\saar-game-d3d.txt" -ErrorAction SilentlyContinue | Select-Object -First 1)) $((Get-Content "$env:TEMP\saar-game-d3d.txt" -ErrorAction SilentlyContinue | Select-Object -Last 1))" | Out-File -Append shots\info.txt
if (Test-Path $pm) {
  # Что видит PresentMon на этой машине: полное слежение по «игре», «только кадры» по ней же и по всем процессам.
  $lite = @('--no_track_display', '--no_track_gpu', '--no_track_input')
  foreach ($probe in @(@('full', @('--process_id', "$($gp.Id)")), @('lite', (@('--process_id', "$($gp.Id)") + $lite)), @('lite-all', $lite))) {
    $pa = $probe[1]
    $out = & $pm $pa --output_stdout --no_console_stats --stop_existing_session --session_name SaarProbe --timed 3 --terminate_after_timed 2>&1 | Select-Object -First 3
    "presentmon probe $($probe[0]): $($out -join ' || ')" | Out-File -Append shots\info.txt
  }
}
CtrlShift 0x25; CtrlShift 0x25; ShotTop "81-game-left"
CtrlShift 0x26; ShotTop "82-game-info-left"
CtrlShift 0x28; CtrlShift 0x28; ShotTop "83-game-modest-left"
CtrlShift 0x27; CtrlShift 0x27; CtrlShift 0x26; Start-Sleep 3; ShotTop "84-game-standard-right"
CtrlShift 0x20 0; Start-Sleep 1; ShotTop "85-game-island-shown" 140
CtrlShift 0x20 0; Start-Sleep 1; ShotTop "86-game-bar-again"
Stop-Process -Id $gp.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 5; ShotTop "87-after-game"
# Кнопка «Разрешить» запускает копию Saar с правами администратора; здесь проверка и так от администратора — сразу копия.
$sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$gr = Start-Process "src-tauri\target\release\saar.exe" -ArgumentList "--saar-perf-access", $sid -PassThru -Wait
$member = & $ps5 -NoProfile -Command "[bool](Get-LocalGroupMember -SID 'S-1-5-32-559' -ErrorAction SilentlyContinue | Where-Object { `$_.SID.Value -eq '$sid' })"
"perf grant direct: exit=$($gr.ExitCode) member=$member" | Out-File -Append shots\info.txt
$log = Get-Content shots\selftest.log -Encoding utf8
"game bar: $(($log | Where-Object { $_ -match 'game=|game monitor|bar |fps |ping |perf |fullscreen exe' }) -join ' | ')" | Out-File -Append shots\info.txt
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 6
"alive2=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
# --- Часть 16: утро, вечер и «День в цифрах» — приветствие при запуске, итоги дня, страница «Сегодня», настройки ---
# SAAR_DAY_TEST: Saar здоровается сразу при запуске и показывает итоги через 30 секунд, в любое время суток.
# День Saar начал считать ещё в прошлой части: days.json в папке данных уже должен быть.
"--- day ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 720
$env:SAAR_DAY_TEST = "1"
[M]::SetCursorPos(200, 600) | Out-Null
LogMark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
# Привет и итоги тихие: 12 с впереди, потом уступают живому. Снимать сразу.
WaitLog 'hello shown' 30 | Out-Null
Start-Sleep 2
Shot "90-hello-capsule"
Tap "open" 3; Shot "91-hello-card"
# «Спланировать день с Claude»: привет закрывается, открывается мой чат с готовым текстом (на машине сборки — страница входа).
TapFirst "claude-plan:" 8; Shot "91b-claude-plan"
ShellBtn 0 3
[M]::SetCursorPos(200, 600) | Out-Null
WaitLog 'evening shown' 45 | Out-Null
Start-Sleep 2
Shot "92-evening-capsule"
Tap "open" 3; Shot "93-evening-card"
TapFirst "claude-day:" 8; Shot "93b-claude-day"
ShellBtn 0 3
Tap "open" 3
Tap "page:home" 3; Shot "94-home-dayrow"
Tap "page:day" 3; Shot "95-day-page"
Tap "page:settings" 3; Shot "96-settings"
# --- Часть 17: спросить Claude про экран — строка на «Экране», кнопка «Экран» в окне Claude, Esc, тот же разговор; строка «claude …» ---
"--- ask claude ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Tap "page:screen" 3; Shot "97-screen-ask-row"
Tap "claude-shot" 3; Shot "98-ask-overlay"
LogMark
Drag 150 250 560 430
WaitLog 'ask claude ok=' 20 | Out-Null
Start-Sleep 8; Shot "99-ask-claude-hint"
"ask: clipboard has image = $(& $ps5 -NoProfile -STA -Command 'Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Clipboard]::ContainsImage()')" | Out-File -Append shots\info.txt
# Кнопка «Экран» в шапке окна Claude (левее «назад»): выделение, Esc — окно возвращается как было.
[M]::SetCursorPos($cx + 21, 101) | Out-Null; Start-Sleep -Milliseconds 700; Click; Start-Sleep 3; Shot "100-ask-from-shell"
Keys "{ESC}" 3; Shot "101-ask-cancelled"
[M]::SetCursorPos($cx + 21, 101) | Out-Null; Start-Sleep -Milliseconds 700; Click; Start-Sleep 3
LogMark
Drag 150 250 560 430
WaitLog 'ask claude ok=true same=true' 20 | Out-Null
Start-Sleep 3; Shot "102-ask-same-chat"
ShellBtn 0 3
# Быстрая строка: «claude …» — вопрос в чат Claude (отправляет человек).
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3
Keys "claude hello from saar test"; Shot "103-quick-claude"
LogMark
Keys "{ENTER}" 2
WaitLog 'claude quick' 10 | Out-Null
Start-Sleep 6; Shot "104-quick-claude-open"
ShellBtn 0 3
$log = Get-Content shots\selftest.log -Encoding utf8
"claude: $(($log | Where-Object { $_ -match 'claude (plan|day|quick)|mini_open claude|ask claude|snip (start|done) mode=ask|snip cancel|ui ask' } | Select-Object -Last 20) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
$days = Get-ChildItem "$env:APPDATA\*\days.json" -ErrorAction SilentlyContinue | Select-Object -First 1
"day file: $($days.FullName) $($days.Length) bytes" | Out-File -Append shots\info.txt
if ($days) { $raw = Get-Content $days.FullName -Raw -Encoding utf8; "day json: $($raw.Substring(0, [Math]::Min(900, $raw.Length)))" | Out-File -Append -Encoding utf8 shots\info.txt }
$log = Get-Content shots\selftest.log -Encoding utf8
"day: $(($log | Where-Object { $_ -match 'day load|day now|day hello|day track|hello |evening |notice yield|mood=(hello|proud|yawn|love)' } | Select-Object -Last 16) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive3=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_DAY_TEST
$script:shotH = 420
# --- Часть 18: индикаторы, загрузки, сообщения, яркость, перерыв (0.28) ---
# SAAR_BREAK_TEST: жучок зовёт размяться уже через 2,5 минуты за компьютером.
"--- indicators ---" | Out-File -Append -Encoding utf8 shots\selftest.log
"os: $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version)" | Out-File -Append shots\info.txt
# Вторая раскладка — украинская: язык ввода должен меняться по Alt+Shift (или Win+Пробел).
$langs = Get-WinUserLanguageList; $langs.Add("uk-UA"); Set-WinUserLanguageList $langs -Force
"languages: $((Get-WinUserLanguageList | ForEach-Object { $_.LanguageTag }) -join ', ')" | Out-File -Append shots\info.txt
AllowToasts
$env:SAAR_BREAK_TEST = "1"
$script:shotH = 720
[M]::SetCursorPos(200, 600) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 12
Shot "110-indicators-start"
# Блокнот впереди: в нём и раскладка, и Caps Lock.
[M]::SetCursorPos(400, 600) | Out-Null; Click; Start-Sleep 1
LogMark
Key 0x14
WaitLog 'kbd .*caps=true show=caps' 5 | Out-Null
Start-Sleep -Milliseconds 300; Shot "111-caps-on"
LogMark
Key 0x14
WaitLog 'kbd .*caps=false show=caps' 5 | Out-Null
Start-Sleep 3
LogMark
Chord 0x12 0x10
if (-not (WaitLog 'kbd .*show=lang' 5)) { Chord 0x5B 0x20; Start-Sleep 1; Key 0x1B; WaitLog 'kbd .*show=lang' 5 | Out-Null }
Start-Sleep -Milliseconds 300; Shot "112-lang"
Start-Sleep 3
# Назад на английскую раскладку: дальше строка Alt+Пробел печатает латиницей («volume 30», а не «мщдгьу 30»).
LogMark
Chord 0x12 0x10
if (-not (WaitLog 'kbd lang=0409' 5)) { Chord 0x5B 0x20; Start-Sleep 1; Key 0x1B; WaitLog 'kbd lang=0409' 5 | Out-Null }
Start-Sleep 3
# Загрузка: временный файл, как у Chrome, растёт 9 секунд и становится готовым файлом.
"downloads dir: $dl" | Out-File -Append shots\info.txt
LogMark
$tmp = Join-Path $dl "saar-test.zip.crdownload"
$fs = [System.IO.File]::Open($tmp, 'Create')
$chunk = New-Object byte[] (512KB)
for ($i = 0; $i -lt 18; $i++) {
  $fs.Write($chunk, 0, $chunk.Length); $fs.Flush(); Start-Sleep -Milliseconds 500
  if ($i -eq 4) { Shot "113-download-going" }
  if ($i -eq 6) { Tap "open" 2; Shot "113b-download-card"; Tap "collapse" 1 }
}
WaitLog 'dl going name=saar-test.zip size=[1-9]\d{5,} speed=[1-9]' 2 | Out-Null      # размер и скорость идущей загрузки — настоящие, а не «0 Б»
$fs.Close()
Rename-Item $tmp "saar-test.zip"
WaitLog 'dl done name=saar-test.zip' 8 | Out-Null
Start-Sleep 1; Shot "114-download-done"
Tap "open" 3; Shot "114b-download-done-card"
TapFirst "dl-shelf:" 3; Shot "114c-download-shelf"
# Настоящая загрузка в Edge: архив исходников Saar с GitHub.
LogMark
Start-Process $edge "--no-first-run --new-window https://codeload.github.com/LGF5411/Saar/zip/refs/heads/main"
WaitLog 'dl done name=Saar' 40 | Out-Null
Start-Sleep 2; Shot "115-edge-download"
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep 2
# Уведомление другой программы (Windows PowerShell): видит ли его Saar.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 2>&1 | Out-File -Append shots\info.txt
WaitLog 'toast new' 12 | Out-Null
Start-Sleep 1; Shot "116-toast"
$bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
$g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
$bmp.Save("$PWD\shots\116a-toast-screen.png", [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
Tap "open" 3; Shot "116b-toast-card"
# Яркость в «Управлении» (на машине сборки монитор без DDC/CI), новые строки «Настроек».
Tap "page:control" 4; Shot "117-control"
Tap "page:settings" 3
[M]::SetCursorPos($cx, 420) | Out-Null; Start-Sleep 1; Wheel -600; Start-Sleep 2; Shot "118-settings"
Tap "collapse" 2
# Строка: «volume 30» и «break» — перерыв из строки.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3
Keys "volume 30"; Shot "119-quick-volume"
LogMark
Keys "{ENTER}" 2
WaitLog 'quick vol 30' 5 | Out-Null
Start-Sleep -Milliseconds 400; Shot "119b-volume-toast"
# Перерыв: жучок зовёт размяться (в проверке — через 2,5 минуты за компьютером).
[M]::SetCursorPos(200, 600) | Out-Null
for ($i = 0; $i -lt 30 -and -not (WaitLog 'rest shown' 4); $i++) { [M]::SetCursorPos(200 + ($i % 2) * 40, 600) | Out-Null }
Start-Sleep 1; Shot "120-rest"
Tap "open" 3; Shot "120b-rest-card"
TapFirst "rest-go:" 3; Shot "120c-rest-timer"
$log = Get-Content shots\selftest.log -Encoding utf8
"indicators: $(($log | Where-Object { $_ -match '^kbd |^dl |^toast|^screens|probe screens|ui: (msg|dl|rest|quick (vol|bri|rest))|shelf add' } | Select-Object -Last 50) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive18=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_BREAK_TEST
$script:shotH = 420
