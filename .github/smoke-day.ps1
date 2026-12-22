# Части 16–17: утро, вечер и «День в цифрах», вопросы Claude про экран.
# Запускается из smoke.ps1: одна (smoke=day) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
# --- Часть 16: утро, вечер и «День в цифрах» — приветствие при запуске, итоги дня, страница «Сегодня», настройки ---
# SAAR_DAY_TEST: Saar здоровается сразу при запуске и показывает итоги через 30 секунд, в любое время суток.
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
