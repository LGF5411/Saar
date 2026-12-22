# Windows, где первым языком стоит русский, вторым — английский: распознавание есть для обоих, и живой перевод должен сам понять,
# каким читать. Раскладка тоже русская: «live» в строке набирается как «дшму». Дальше — та же проверка на видео в браузере, потом будто
# английского распознавания в Windows нет совсем, а в конце — что на тех же снимках видит каждый язык. smoke=ru.
$ps5 = "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
$from = Get-Date
foreach ($name in 'Language.Basic~~~ru-RU~0.0.1.0', 'Language.OCR~~~ru-RU~0.0.1.0') {
  try { Add-WindowsCapability -Online -Name $name -ErrorAction Stop | Out-Null } catch { "ru: $name $_" | Out-File -Append -Encoding utf8 shots\info.txt }
}
& $ps5 -NoProfile -Command { $l = New-WinUserLanguageList ru-RU; $l.Add('en-US'); Set-WinUserLanguageList $l -Force; "ru: языки $((Get-WinUserLanguageList).LanguageTag -join ', ')" } | Out-File -Append -Encoding utf8 shots\info.txt
"ru: распознавание $((Get-WindowsCapability -Online -Name 'Language.OCR*ru-RU*').State), секунд $([int]((Get-Date) - $from).TotalSeconds)" | Out-File -Append -Encoding utf8 shots\info.txt
. "$PSScriptRoot\smoke-video.ps1"
"ru: языки в чтениях: $((Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^live text' } | ForEach-Object { if ($_ -match 'lang=(\S+)') { $Matches[1] } } | Group-Object | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ', ')" | Out-File -Append -Encoding utf8 shots\info.txt

# --- Только русское распознавание: место уже знакомо, клавиша сразу включает ---
$env:SAAR_OCR_TEST = "ru"
$edgeArgs = $edgeArgs -replace 'saar-video', 'saar-video-ru'
Start-Process $edge -ArgumentList $edgeArgs; VideoReady 30 | Out-Null; Start-Sleep 3
LogMark; $mkRu = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
WaitLog 'ui: map' 40 | Out-Null; Start-Sleep 6
[M]::SetCursorPos(880, 640) | Out-Null; Click; Start-Sleep 1
LogMark; Hotkey 0x54 -shift; Say "only ru: $(WaitLog 'live on ' 8) $(LastLog 'live on ')"
Say "only ru translates: $(WaitLog 'ui: live shown' 20)"; Start-Sleep 24; Say "only ru reads: [$(Heard)]"; Full "250-video-only-ru"
LogMark; [M]::SetCursorPos(380, 250) | Out-Null; Start-Sleep -Milliseconds 300; Click
Say "only ru full screen: $(WaitLog 'live resized' 14) $(LastLog 'live resized')"
Start-Sleep 9; Say "only ru reads there: [$(Heard)]"; Full "251-video-only-ru-full"
Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $mkRu | Where-Object { $_ -match '^live |ui: live' } | Out-File -Append -Encoding utf8 shots\live.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_OCR_TEST

# Подписи под видео на снимках: чем их читает каждый язык.
foreach ($shot in '242-video-window', '247-video-window-again', '250-video-only-ru', '243-video-full', '244-video-full-next', '248-video-full-again', '251-video-only-ru-full') {
  $pic = New-Object System.Drawing.Bitmap "$PWD\shots\$shot.png"
  $r = if ($shot -match 'window|only-ru$') { New-Object System.Drawing.Rectangle 20, 430, 740, 110 } else { New-Object System.Drawing.Rectangle 0, 627, 1024, 141 }
  $cut = $pic.Clone($r, $pic.PixelFormat); $cut.Save("$PWD\cut.png"); $cut.Dispose(); $pic.Dispose()
  foreach ($lang in 'ru', 'en-US') { "ru: $shot [$lang] $((& $ps5 -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\ocr.ps1" "$PWD\cut.png" $lang) -join ' ')" | Out-File -Append -Encoding utf8 shots\info.txt }
}
