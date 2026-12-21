# Часть 12 проверки: обновление в одно нажатие, целиком. Запускается из smoke.ps1 (в конце полной проверки или одна — при выпуске);
# Shot, Tap, [M] и папка shots — оттуда.
# --- Часть 12: обновление в одно нажатие, целиком ---
# Выпуск этой сборки уже лежит в Releases. Saar притворяется версией 0.0.0 (SAAR_UPDATE_TEST): находит выпуск,
# скачивает установщик, сверяет размер и SHA-256, запускает установщик и выходит; установщик ставит Saar
# в AppData и запускает его снова — уже без проверочного режима, поэтому его ищем среди процессов.
"--- update ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 420
$env:SAAR_UPDATE_TEST = "1"
$installed = "$env:LOCALAPPDATA\Saar\saar.exe"
"update: installed before = $(Test-Path $installed)" | Out-File -Append shots\info.txt
[M]::SetCursorPos(200, 600) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 18
Shot "55-update-capsule"
Tap "open" 3; Shot "56-update-card"
Tap "page:settings" 3; Shot "57-update-settings"
Tap "update-install" 1
Start-Sleep 1; Shot "58-update-downloading"
$gone = $p.WaitForExit(60000)
"update: old process exited = $gone" | Out-File -Append shots\info.txt
$new = $null
for ($i = 0; $i -lt 90 -and -not $new; $i++) {
  Start-Sleep 1
  $new = Get-Process saar -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $p.Id -and $_.Path -like "$env:LOCALAPPDATA\Saar\*" } | Select-Object -First 1
}
"update: installed after = $(Test-Path $installed); relaunched = $([bool]$new) $($new.Path)" | Out-File -Append shots\info.txt
if (Test-Path $installed) { "update: installed version = $((Get-Item $installed).VersionInfo.ProductVersion)" | Out-File -Append shots\info.txt }
Get-ChildItem "$env:TEMP\Saar-update" -ErrorAction SilentlyContinue | ForEach-Object { "update: temp file $($_.Name) $($_.Length) bytes" | Out-File -Append shots\info.txt }
Start-Sleep 10; Shot "59-update-relaunched"
if ($new) { Stop-Process -Id $new.Id -Force -ErrorAction SilentlyContinue }
Remove-Item Env:SAAR_UPDATE_TEST
Get-Content shots\info.txt -ErrorAction SilentlyContinue
Get-Content shots\selftest.log -ErrorAction SilentlyContinue
