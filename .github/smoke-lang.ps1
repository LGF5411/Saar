# Saar для друзей (0.40): самый первый запуск на чистой Windows, знакомство мышью и клавишами, английский язык и его смена на ходу.
# Запускается из smoke.ps1: одна (smoke=lang) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
$conf = "$env:APPDATA\ee.lgf.saar"
$script:shotH = 480
function Told($what) { "lang: $what" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Told "${what}: not in order" } }      # такие строки попадают в check.txt
function Look($name) { [M]::SetCursorPos(200, 700) | Out-Null; Start-Sleep -Milliseconds 700; Shot $name }

# --- Как у человека, который только что поставил Saar: без журнала и примеров. Язык — по Windows, автозапуск — включён. ---
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$log = $env:SAAR_SELFTEST; Remove-Item Env:SAAR_SELFTEST
Remove-Item "$conf\first-run-done", "$conf\lang" -ErrorAction SilentlyContinue
[M]::SetCursorPos(200, 700) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 15; Shot "90-first-run"
$said = Get-Content "$conf\lang" -ErrorAction SilentlyContinue; $auto = [bool]('HKCU', 'HKLM' | Where-Object { (Get-ItemProperty "${_}:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).Saar })      # от администратора, как на GitHub, запись попадает в HKLM
Told "first run: windows=$((Get-UICulture).Name) lang=$said marker=$(Test-Path "$conf\first-run-done") autostart=$auto alive=$(-not $p.HasExited)"
Must 'first run' ($said -eq 'en' -and $auto -and (Test-Path "$conf\first-run-done"))
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 3
$env:SAAR_SELFTEST = $log

# --- Бросил посреди — знакомство приходит ещё раз. Дальше всё по-настоящему: мышь, колесо, Alt+Пробел. ---
"--- lang ---" | Out-File -Append -Encoding utf8 shots\selftest.log
LogMark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
$open = WaitLog 'intro open step=0 shows=2' 60; $en = WaitLog '^lang en' 1
Told "again: opened=$open english=$en"; Must 'again' ($open -and $en)
Start-Sleep 2; Look "91-intro"
Tap "intro-step:1" 2; LogMark; Tap "intro-mode:work" 2; Must 'mode' (WaitLog 'mode work how=start' 6); Look "91b-intro-modes"
Tap "intro-step:2" 2; Look "92-intro-moves"
Tap "collapse" 2; Look "93-intro-capsule"
LogMark; Tap "open" 1; $open = WaitLog 'intro did open' 6
Tap "collapse" 2
[M]::SetCursorPos($cx, 24) | Out-Null; Start-Sleep -Milliseconds 700
LogMark; Wheel 120; $gone = WaitLog 'mode=hidden' 6; Start-Sleep 1; Shot "94-intro-hidden"
[M]::SetCursorPos($cx, 6) | Out-Null; Start-Sleep -Milliseconds 700
Wheel -120; $back = WaitLog 'intro did hide' 6; Start-Sleep 1; Shot "95-intro-back"
LogMark; AltSpace; Start-Sleep 3; Keys "15{%} of 2400" 2; Look "96-intro-ask"
Keys "{ESC}" 1; $line = WaitLog 'intro did line' 6; Start-Sleep 2; Look "97-intro-did"
Told "moves: open=$open hidden=$gone back=$back line=$line"; Must 'moves' ($open -and $gone -and $back -and $line)
Tap "intro-step:3" 2; Look "98-intro-set"
LogMark; Tap "intro-done" 2; Must 'done' (WaitLog 'intro done did=open,hide,line' 6); Look "99-en-home"

# --- Английский: страницы и перевод чужого текста — на английский. ---
Tap "page:weather" 3; Look "99b-en-weather"
Tap "page:game" 3; Look "99c-en-game"
Tap "page:settings" 3; Look "99d-en-settings"
Tap "collapse" 1
@'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.TopMost = $true; $f.ShowInTaskbar = $false
$f.Location = New-Object System.Drawing.Point(120, 110); $f.Size = New-Object System.Drawing.Size(760, 130)
$f.BackColor = [System.Drawing.Color]::White
$l = New-Object System.Windows.Forms.Label
$l.Text = "La nueva temporada trae tres mapas y un arma gratis para todos los jugadores."
$l.Font = New-Object System.Drawing.Font('Segoe UI', 20)
$l.ForeColor = [System.Drawing.Color]::Black; $l.AutoSize = $false; $l.Dock = 'Fill'; $l.Padding = New-Object System.Windows.Forms.Padding(14)
$f.Controls.Add($l)
[System.Windows.Forms.Application]::Run($f)
'@ | Out-File -Encoding utf8 "$src\esform.ps1"
$es = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$src\esform.ps1"
Start-Sleep 5; [M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
Hotkey 0x54; Start-Sleep 3; Shot "100-en-tr-hint"
LogMark; Drag 125 115 875 235; $read = WaitLog 'snip tr (shown|no text|failed)' 16; Start-Sleep 1; Shot "101-en-tr"
Set-Clipboard 'saar before tr'; Start-Sleep 1; Keys "{ENTER}" 2
$got = Get-Clipboard; Told "spanish to english: shown=$read -> $got"; Must 'translation' ($got -match 'season|maps|weapon|players')
Keys "{ESC}" 1; Stop-Process -Id $es.Id -Force -ErrorAction SilentlyContinue

# --- Сменить язык из «Настроек»: Saar закрывается сам, открывается на другом и возвращается на ту же страницу. ---
foreach ($to in 'ru', 'en') {
  Tap "open" 2; Tap "page:settings" 2
  $was = (Get-Process saar -ErrorAction SilentlyContinue | Select-Object -First 1).Id
  $sw = [Diagnostics.Stopwatch]::StartNew(); LogMark
  Tap "lang:$to" 0
  $set = WaitLog "^lang $to" 25; $map = WaitLog 'ui: map' 40; $secs = [int]$sw.Elapsed.TotalSeconds
  Start-Sleep 3; Look "102-lang-$to"
  $now = @(Get-Process saar -ErrorAction SilentlyContinue)
  $new = $now.Count -eq 1 -and $now[0].Id -ne $was; $page = WaitLog 'mode=open' 3
  Told "switch to ${to}: said=$set opened=$map in $secs s, new process=$new copies=$($now.Count) page=$page"; Must "switch to $to" ($set -and $map -and $new -and $page)
  Tap "collapse" 1
}
# Свои клавиши после перезапуска: прежний Saar мог ещё не закрыться, тогда новый берёт их со второй попытки, через секунду-другую.
function Lost { @('hide', 'claude', 'quick' | Where-Object { (LastLog "^hotkey $_ ") -notmatch ' ok$' }) }
for ($i = 0; $i -lt 32 -and (Lost).Count; $i++) { Start-Sleep -Milliseconds 500 }
$busy = @(Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^hotkey .* busy' })
Told "hotkeys: busy at first $($busy.Count), lost [$((Lost) -join ', ')]"; Must 'hotkeys' (-not (Lost).Count)
Told "alive=$([bool](Get-Process saar -ErrorAction SilentlyContinue))"
Get-Process saar -ErrorAction SilentlyContinue | Stop-Process -Force
# Остальные части проверяют русский Saar.
Remove-Item "$conf\lang" -ErrorAction SilentlyContinue
