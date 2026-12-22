# Windows, где первым языком стоит русский, вторым — английский: распознавание есть для обоих, и живой перевод должен сам понять,
# каким читать. Дальше — та же проверка на видео в браузере, а в конце — что на тех же снимках видит каждый язык. smoke=ru.
$ps5 = "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
$from = Get-Date
foreach ($name in 'Language.Basic~~~ru-RU~0.0.1.0', 'Language.OCR~~~ru-RU~0.0.1.0') {
  try { Add-WindowsCapability -Online -Name $name -ErrorAction Stop | Out-Null } catch { "ru: $name $_" | Out-File -Append -Encoding utf8 shots\info.txt }
}
& $ps5 -NoProfile -Command { $l = New-WinUserLanguageList ru-RU; $l.Add('en-US'); Set-WinUserLanguageList $l -Force; "ru: языки $((Get-WinUserLanguageList).LanguageTag -join ', ')" } | Out-File -Append -Encoding utf8 shots\info.txt
"ru: распознавание $((Get-WindowsCapability -Online -Name 'Language.OCR*ru-RU*').State), секунд $([int]((Get-Date) - $from).TotalSeconds)" | Out-File -Append -Encoding utf8 shots\info.txt
. "$PSScriptRoot\smoke-video.ps1"
"ru: языки в чтениях: $((Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^live text' } | ForEach-Object { if ($_ -match 'lang=(\S+)') { $Matches[1] } } | Group-Object | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ', ')" | Out-File -Append -Encoding utf8 shots\info.txt
# Подписи под видео на снимках: чем их читает каждый язык.
foreach ($shot in '242-video-window', '243-video-full', '244-video-full-next', '248-video-full-again') {
  $pic = New-Object System.Drawing.Bitmap "$PWD\shots\$shot.png"
  $r = if ($shot -match 'window') { New-Object System.Drawing.Rectangle 20, 430, 740, 110 } else { New-Object System.Drawing.Rectangle 0, 627, 1024, 141 }
  $cut = $pic.Clone($r, $pic.PixelFormat); $cut.Save("$PWD\cut.png"); $cut.Dispose(); $pic.Dispose()
  foreach ($lang in 'ru', 'en-US') { "ru: $shot [$lang] $((& $ps5 -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\ocr.ps1" "$PWD\cut.png" $lang) -join ' ')" | Out-File -Append -Encoding utf8 shots\info.txt }
}
