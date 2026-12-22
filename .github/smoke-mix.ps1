# Часть 24 проверки (0.35): громкость программ и «на созвоне тише только музыка». Нужна звуковая карта — на машинах GitHub её нет,
# поэтому только отдельным запуском smoke=mix: собрать, а потом проверить на второй машине с виртуальной картой (sound-card.ps1).
# Запускается из smoke.ps1; Shot, Tap, Full, WaitLog — оттуда. Громкость сверяется с тем, что отвечает сама Windows.
"--- mix ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
function Say($text) { "mix: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function LastLog($pattern) { Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match $pattern } | Select-Object -Last 1 }
$ps5 = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"

# «Игра» — тон из Windows PowerShell, «музыка» — страница в Edge с названием и обложкой.
$wav = "$env:TEMP\tone.wav"; $rate = 22050; $n = $rate * 4
$ms = New-Object System.IO.MemoryStream; $w = New-Object System.IO.BinaryWriter $ms; $ascii = [Text.Encoding]::ASCII
$w.Write($ascii.GetBytes('RIFF')); $w.Write([int](36 + $n * 2)); $w.Write($ascii.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]$rate); $w.Write([int]($rate * 2)); $w.Write([int16]2); $w.Write([int16]16)
$w.Write($ascii.GetBytes('data')); $w.Write([int]($n * 2)); for ($i = 0; $i -lt $n; $i++) { $w.Write([int16](6000 * [Math]::Sin($i * 2 * [Math]::PI * 330 / $rate))) }
[IO.File]::WriteAllBytes($wav, $ms.ToArray())
$tone = Start-Process $ps5 -PassThru -WindowStyle Minimized -ArgumentList '-NoProfile', '-Command', "`$p = New-Object System.Media.SoundPlayer '$wav'; `$p.PlayLooping(); Start-Sleep 900"
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$ready = $false
for ($try = 0; $try -lt 2 -and -not $ready; $try++) {      # Edge на машине сборки иногда застревает на «Loading…» — тогда ещё раз
  Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1
  Start-Process $edge -ArgumentList '--no-first-run', '--no-default-browser-check', '--autoplay-policy=no-user-gesture-required', "--user-data-dir=$env:TEMP\saar-edge-mix", '--window-size=700,400', ("file:///" + ("$PWD\.github\media-test.html" -replace '\\', '/'))
  for ($i = 0; $i -lt 25 -and -not $ready; $i++) { Start-Sleep 1; $ready = [bool](Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like 'Saar media test*' }) }
}
Say "music page ready=$ready"
Start-Sleep 3

[M]::SetCursorPos(200, 700) | Out-Null
if (-not (Test-Path shots\selftest.log)) { New-Item shots\selftest.log -ItemType File | Out-Null }
LogMark; $mxMark = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
WaitLog '^ui: map ' 60 | Out-Null; Start-Sleep 3      # самый первый запуск на чистой машине: WebView2 готовится до полуминуты
$script:shotH = 740

# --- «Управление»: ползунок и «без звука» ---
Tap "open" 3; Tap "page:control" 4; WaitLog 'ui: mix .*powershell' 6 | Out-Null; Start-Sleep 1; Shot "220-mix-page"
Say "seen: $(LastLog '^ui: mix ')"
LogMark; Tap "vol:powershell.exe" 1; WaitLog 'app sound powershell.exe percent=Some' 4 | Out-Null; Start-Sleep 3; Shot "221-mix-half"
Say "half: $(LastLog '^app sound') => $(LastLog '^ui: mix ')"
LogMark; TapFirst "mix-mute:*powershell" 1; WaitLog 'muted=Some\(true\)' 4 | Out-Null; Start-Sleep 3; Shot "222-mix-mute"
Say "mute: $(LastLog '^app sound') => $(LastLog '^ui: mix ')"
TapFirst "mix-mute:*powershell" 2; Tap "collapse" 2

# --- Строка: «volume edge 60» ---
[M]::SetCursorPos(200, 700) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3; Keys "volume edge 60" 2; Shot "223-mix-quick"; LogMark; Keys "{ENTER}" 1; WaitLog 'app sound msedge.exe percent=Some\(60\)' 4 | Out-Null
$script:shotH = 140; Shot "224-mix-quick-done"; $script:shotH = 740; Say "quick: $(LastLog '^app sound')"

# --- Карточка музыки: рядом с общей громкостью — громкость самого плеера ---
[M]::SetCursorPos(200, 700) | Out-Null; Start-Sleep 2
Tap "open" 3; Tap "tab:media" 3; Shot "225-mix-music"
LogMark; Tap "vol:msedge.exe" 1; WaitLog 'app sound msedge.exe percent=Some' 4 | Out-Null; Start-Sleep 1; Shot "225b-mix-music-set"
Say "music card: $(LastLog '^app sound')"
# Ползунок одним движением до нуля и обратно: на нуле строка гаснет, а из-под пальца он не выскакивает
$at = Pos "vol:msedge.exe"
if ($at) {
  $x = $at[0]; $y = $at[1]; [M]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
  foreach ($dx in -40, -90, -140, -190, -190, -120, -60, 0, 20) { [M]::SetCursorPos($x + $dx, $y) | Out-Null; Start-Sleep -Milliseconds 220 }
  [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 2
  Say "drag to zero and back: $((Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^app sound msedge' } | Select-Object -Last 8 | ForEach-Object { $_ -replace '.*percent=Some\((\d+)\).*', '$1' }) -join ' ')"
}
Shot "225c-mix-music-dragged"; Tap "collapse" 2

# --- Созвон. «Собеседник» открывает настоящий поток связи (call.cs), Windows глушит при нём всё подряд. После первого созвона Saar
# предлагает «только музыку»; «Да» — и на следующем созвоне музыка тише, а «игра» звучит как прежде. Громкость — с выхода карты. ---
$apps = Join-Path $env:TEMP 'saar-mix'; New-Item -ItemType Directory -Force $apps | Out-Null
foreach ($kind in @(@('WindowsApplication', 'Lobby.exe'), @('ConsoleApplication', 'Level.exe'))) {
  & $ps5 -NoProfile -Command "Add-Type -Path '$PWD\.github\call.cs' -OutputType $($kind[0]) -OutputAssembly '$apps\$($kind[1])'" 2>&1 | Out-File -Append -Encoding utf8 shots\info.txt
}
function Level { & "$apps\Level.exe" now 2>&1 | Select-Object -Last 1 }
$mk = "HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged\$("$apps\Lobby.exe" -replace '\\', '#')"
function Talk($on) {      # такую же запись в реестре делает Windows, когда программа берёт и отпускает микрофон
  if ($on) {
    $script:lobby = Start-Process "$apps\Lobby.exe" -PassThru
    New-Item $mk -Force | Out-Null
    New-ItemProperty $mk -Name LastUsedTimeStart -Value ([DateTime]::Now.ToFileTime()) -PropertyType QWord -Force | Out-Null
    New-ItemProperty $mk -Name LastUsedTimeStop -Value ([long]0) -PropertyType QWord -Force | Out-Null
  } else {
    Set-ItemProperty $mk -Name LastUsedTimeStop -Value ([DateTime]::Now.ToFileTime()) -Type QWord
    Stop-Process -Id $script:lobby.Id -Force -ErrorAction SilentlyContinue
  }
}
function Setting { (Get-ItemProperty 'HKCU:\Software\Microsoft\Multimedia\Audio' -ErrorAction SilentlyContinue).UserDuckingPreference }
$music = [bool](Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $mxMark | Where-Object { $_ -match '^ui: mix .*player=msedge' })
$lv = @("before=$(Level)")

[M]::SetCursorPos(200, 700) | Out-Null; Start-Sleep 1
LogMark; Talk $true; WaitLog 'scene call start app=Lobby' 15 | Out-Null; Start-Sleep 4
$lv += "call 1=$(Level)"; $script:shotH = 140; Shot "226-mix-call-1"; $script:shotH = 740
Say "first call: alive=$(-not $lobby.HasExited) asked=$([bool](Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match 'drop duck' })) setting=$(Setting)"
LogMark; Talk $false
if ($music) {
  if (WaitLog 'drop duck acts=duck-only' 20) {
    Start-Sleep 1; $script:shotH = 140; Shot "227-mix-offer"; Hover "drop:duck-only"; Shot "228-mix-offer-hover"
    LogMark; Tap "drop:duck-only" 1; Shot "229-mix-said"; $script:shotH = 740; WaitLog 'windows ducking set=3' 10 | Out-Null
  }
} else {
  Start-Sleep 8; Tap "open" 3; Tap "page:scenes" 3; Shot "227-mix-scenes"
  LogMark; Tap "duck-only" 1; WaitLog 'windows ducking set=3' 10 | Out-Null; Shot "228-mix-scenes-yes"; Tap "collapse" 1
}
Say "agreed: $(LastLog '^windows ducking') setting=$(Setting)"
[M]::SetCursorPos(200, 700) | Out-Null; Start-Sleep 3; $lv += "between=$(Level)"

LogMark; Talk $true; WaitLog 'scene call start app=Lobby' 15 | Out-Null
if ($music) { WaitLog 'music duck \S+ \d+ -> ' 12 | Out-Null }
Start-Sleep 3; $lv += "call 2=$(Level)"
Say "second call: $(LastLog '^music duck player') | $(LastLog '^music duck \S+ \d+ -> ')"
Tap "open" 3; Tap "page:scenes" 3; Shot "230-mix-scenes-call"; Tap "page:control" 4; Shot "231-mix-call-2"; Say "during: $(LastLog '^ui: mix ')"; Tap "collapse" 2
LogMark; Talk $false; if ($music) { WaitLog 'music back' 12 | Out-Null }
Start-Sleep 3; $lv += "after=$(Level)"
Say "after: $(LastLog '^music back')"
Say "LEVEL $($lv -join '  ')"

# --- «Музыку не трогать»: настройка Windows — снова как была ---
Tap "open" 3; Tap "page:control" 4; Say "at the end: $(LastLog '^ui: mix ')"
Tap "page:scenes" 3; LogMark; Tap "duck-to" 1; Tap "duck-to" 1; Tap "duck-to" 1; WaitLog 'windows ducking set=1' 10 | Out-Null; Shot "232-mix-scenes-back"; Tap "collapse" 1
Say "returned: $(LastLog '^windows ducking') setting=$(Setting)"
Remove-Item $mk -Force -ErrorAction SilentlyContinue
Say "alive24=$(-not $p.HasExited)"
Stop-Process -Id $p.Id, $tone.Id -Force -ErrorAction SilentlyContinue
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
