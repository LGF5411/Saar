# В Windows есть только русское распознавание текста: английские субтитры читает оно, а буквы на место возвращает словарь. Карточка
# предлагает добавить английское, Windows скачивает его сама, и идущий перевод сразу читает английским. Ставить части Windows
# на новой базе долго (больше 20 минут), поэтому запускать на windows-2022: smoke=read.
$ps5 = "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
function Has { "read: распознавание в Windows: $((Get-WindowsCapability -Online -Name 'Language.OCR*' | Where-Object { $_.State -eq 'Installed' } | ForEach-Object { $_.Name -replace '^Language\.OCR~~~|~0\.0\.1\.0$' }) -join ', ')" | Out-File -Append -Encoding utf8 shots\info.txt }
foreach ($name in 'Language.Basic~~~ru-RU~0.0.1.0', 'Language.OCR~~~ru-RU~0.0.1.0') {
  try { Add-WindowsCapability -Online -Name $name -ErrorAction Stop | Out-Null } catch { "read: $name $_" | Out-File -Append -Encoding utf8 shots\info.txt }
}
try { Remove-WindowsCapability -Online -Name 'Language.OCR~~~en-US~0.0.1.0' -ErrorAction Stop | Out-Null } catch { "read: en-US $_" | Out-File -Append -Encoding utf8 shots\info.txt }
& $ps5 -NoProfile -Command { Set-WinUserLanguageList (New-WinUserLanguageList ru-RU) -Force }
Has
. "$PSScriptRoot\smoke-video.ps1"
"read: языки в чтениях: $((Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^live text' } | ForEach-Object { if ($_ -match 'lang=(\S+)') { $Matches[1] } } | Group-Object | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ', ')" | Out-File -Append -Encoding utf8 shots\info.txt

# --- Добавить английское из карточки, не выключая перевод ---
$edgeArgs = $edgeArgs -replace 'saar-video', 'saar-video-read'
Start-Process $edge -ArgumentList $edgeArgs; VideoReady 30 | Out-Null; Start-Sleep 3
LogMark; $mkRead = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
WaitLog 'ui: map' 40 | Out-Null; Start-Sleep 6
[M]::SetCursorPos(880, 640) | Out-Null; Click; Start-Sleep 1
LogMark; Hotkey 0x54 -shift; Say "the key follows: $(WaitLog 'live on ' 8)"; WaitLog 'ui: live shown' 20 | Out-Null; Start-Sleep 6
Tap "open" 3; Tap "tab:live" 2; Full "252-read-offer"
LogMark; $from = Get-Date; Tap "read-add" 3; Full "253-read-busy"
Say "Windows adds it: $(WaitLog 'read add' 900) $(LastLog 'read add') secs=$([int]((Get-Date) - $from).TotalSeconds)"; Start-Sleep 2; Full "254-read-ready"
LogMark; [M]::SetCursorPos(880, 640) | Out-Null; Click; Start-Sleep 20
Say "reads now: [$(Heard)] $(LastLog '^live text' | ForEach-Object { if ($_ -match 'lang=\S+') { $Matches[0] } })"; Full "255-read-english"
Hotkey 0x54 -shift
Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $mkRead | Where-Object { $_ -match '^live |ui: live|^read ' } | Out-File -Append -Encoding utf8 shots\live.txt
Say "alive=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Has
