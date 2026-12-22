# Часть 11: запись экрана.
# Запускается из smoke.ps1: одна (smoke=rec) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
StartSaar
# --- Часть 11: запись экрана — 4 секунды; островок на записи не виден ---
"--- rec ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Tap "open" 3
Tap "page:screen" 3
Tap "rec-start" 7; Shot "52-rec-capsule"
Start-Sleep 4
Tap "open" 3; Shot "53-rec-card"
Cover "before"
Tap "page:screen" 3; Tap "snip:full" 7; Cover "after screenshot"
Start-Process $edge -ArgumentList "--kiosk", "--no-first-run", "--user-data-dir=$env:TEMP\saar-edge-kiosk", $page
Start-Sleep 8
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep 5; Cover "after film"; Shot "53-rec-after-film"
Tap "open" 3
Tap "rec-stop" 12; Shot "54-rec-saved"
$v = Get-ChildItem "$env:USERPROFILE\Videos\Saar" -Filter *.mp4 -ErrorAction SilentlyContinue | Select-Object -First 1
"recording: $($v.Name) $($v.Length) bytes" | Out-File -Append shots\info.txt
if ($v) {
  # Первые байты MP4: 'ftyp' на 4-м месте — файл дописан и закрыт правильно.
  $head = [System.IO.File]::ReadAllBytes($v.FullName)[4..7]
  "recording ftyp: $([System.Text.Encoding]::ASCII.GetString($head))" | Out-File -Append shots\info.txt
}
"pictures: $((Get-ChildItem "$env:USERPROFILE\Pictures\Saar" -ErrorAction SilentlyContinue | Measure-Object).Count) files" | Out-File -Append shots\info.txt
"alive11=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
