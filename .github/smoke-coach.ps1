# Советы для игр (0.37). «Проверка ПК»: что Saar увидел — рядом с тем, что говорит сама Windows; «Исправить» и «Вернуть» —
# по реестру. «Разбор игры»: настоящие кадры DirectX и закрытие игры. «Отчёт для Claude»: что попало в буфер и нет ли там
# имени человека. Запускается отдельно (smoke=coach); Shot, Tap, WaitLog, [M] — из smoke.ps1.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
function Say($text) { "coach: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
Add-Type @"
using System; using System.Runtime.InteropServices;
public class Mouse3 {
  [DllImport("user32.dll", SetLastError = true)] static extern bool SystemParametersInfo(uint a, uint p, int[] v, uint f);
  public static string Get() { var v = new int[3]; SystemParametersInfo(3, 0, v, 0); return v[0] + "/" + v[1] + "/" + v[2]; }
  public static bool Set(int a, int b, int c) { return SystemParametersInfo(4, 0, new[] { a, b, c }, 3); }
}
"@
$dvr = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR'; $gb = 'HKCU:\Software\Microsoft\GameBar'; $dx = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
function Reg($path, $name) { $v = (Get-ItemProperty -Path $path -Name $name -ErrorAction SilentlyContinue).$name; if ($null -eq $v) { '-' } else { "$v" } }
function Put($path, $name, $value) { if (-not (Test-Path $path)) { New-Item -Path $path -Force | Out-Null }; New-ItemProperty -Path $path -Name $name -Value $value -PropertyType DWord -Force | Out-Null }
function Now($what) {
  $plan = ((powercfg /getactivescheme) -join ' ') -replace '.*GUID: ([0-9a-f-]+).*', '$1'
  Say ("{0}: запись={1} игровой режим={2} в окне={3} мышь={4} схема={5}" -f $what, (Reg $dvr 'HistoricalCaptureEnabled'), (Reg $gb 'AutoGameModeEnabled'), (Reg $dx 'DirectXUserGlobalSettings'), [Mouse3]::Get(), $plan)
}
# Кнопка длинной страницы может быть за краем: прокрутить, пока не покажется.
function Reach($key, $wait = 2) {
  for ($i = 0; $i -lt 6 -and -not (Pos $key); $i++) { [M]::SetCursorPos($cx, 420) | Out-Null; Start-Sleep -Milliseconds 300; Wheel -240; Start-Sleep 1 }
  Tap $key $wait
}
$ps5 = "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"

# --- «Проверка ПК» на машине, где нарочно всё не так ---
"--- coach ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Now 'как было на машине'
Put $dvr 'HistoricalCaptureEnabled' 1; Put $dvr 'AppCaptureEnabled' 1; Put $gb 'AutoGameModeEnabled' 0
[Mouse3]::Set(6, 10, 1) | Out-Null
powercfg /setactive a1841308-3541-4fab-bc81-f71556f20b4a 2>&1 | Out-Null
Now 'испорчено'
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1; $disk = Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='$env:SystemDrive'"
Say "windows: $((Get-CimInstance Win32_OperatingSystem).Caption) build $([Environment]::OSVersion.Version) · процессор $($cpu.Name) · плата $((Get-CimInstance Win32_BaseBoard).Product) · диск $([Math]::Round($disk.FreeSpace / 1GB)) из $([Math]::Round($disk.Size / 1GB))"
Say "windows: память $((Get-CimInstance Win32_PhysicalMemory | ForEach-Object { "$([Math]::Round($_.Capacity / 1GB)) ГБ $($_.ConfiguredClockSpeed)/$($_.Speed) $($_.PartNumber)" }) -join ' + ') · видео $((Get-CimInstance Win32_VideoController | ForEach-Object { "$($_.Name) $($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)@$($_.CurrentRefreshRate)" }) -join ' + ')"
$env:SAAR_COACH_TEST = "real"; $env:SAAR_PLAY_TEST = "0"
[M]::SetCursorPos(200, 600) | Out-Null
if (-not (Test-Path shots\selftest.log)) { New-Item shots\selftest.log -ItemType File | Out-Null }
LogMark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 4; Click                            # советует, только когда человек за компьютером
WaitLog '^checkup \{' 45 | Out-Null
$script:shotH = 140
if (WaitLog 'checkup said' 30) { Start-Sleep 1; Hover "drop:look" }
Shot "310-coach-capsule"; $script:shotH = 720
if (Pos "drop:look") { Tap "drop:look" 3 } else { Tap "open" 3; Tap "page:checkup" 3 }
Shot "311-coach-checkup"
# «Игры в окне» Windows умеет ускорять только с 11-й (сборка 22000): на базе Windows 10 такого совета и кнопки нет.
$windowed = [Environment]::OSVersion.Version.Build -ge 22000 -and (Reg $dx 'DirectXUserGlobalSettings') -notmatch 'SwapEffectUpgradeEnable=1'
foreach ($id in 'plan', 'recording', 'gamemode', 'windowed', 'pointer') { if ($id -ne 'windowed' -or $windowed) { Reach "ck-fix:$id" 3; Now "исправлено $id" } }
Shot "312-coach-fixed"
foreach ($id in 'recording', 'pointer', 'plan') { Reach "ck-undo:$id" 3; Now "возвращено $id" }
Shot "313-coach-undone"
Tap "page:game" 3; Shot "314-coach-game-page"
Tap "collapse" 2

# --- «Разбор игры»: кадры DirectX 11 на весь экран, потом игра закрывается ---
$gp = GameOn "$PSScriptRoot\gameform.ps1"
WaitLog '^fps start' 10 | Out-Null; WaitLog '^fps now' 40 | Out-Null
Start-Sleep 40; Full "315-coach-in-game"
Say "игра: $((Get-Content "$env:TEMP\saar-game-d3d.txt" -ErrorAction SilentlyContinue | Select-Object -Last 1))"
Stop-Process -Id $gp.Id -Force -ErrorAction SilentlyContinue
[M]::SetCursorPos(200, 600) | Out-Null
WaitLog '^played worth=' 30 | Out-Null; WaitLog 'play got' 10 | Out-Null
$script:shotH = 140; Start-Sleep 2; Shot "316-coach-play-capsule"; $script:shotH = 720
Tap "open" 3; Shot "317-coach-play"
if (-not (Pos "play-ask")) { Tap "page:play" 3; Shot "317b-coach-play" }
Tap "page:home" 2

# --- «Отчёт для Claude» и сколько занимает сам Saar ---
Tap "page:settings" 4; Shot "318-coach-settings"
Reach "page:report" 5; Shot "319-coach-report"
Tap "report-copy" 1; Shot "320-coach-report-copied"
$text = (& $ps5 -NoProfile -STA -Command '[Console]::OutputEncoding = [Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Clipboard]::GetText()') -join "`n"
$text | Out-File -Encoding utf8 shots\report.txt
Say "отчёт: $($text.Length) знаков, без имени человека $($text -notmatch [regex]::Escape($env:USERNAME)), без имени ПК $($text -notmatch [regex]::Escape($env:COMPUTERNAME)), без папок $($text -notmatch '[A-Z]:\\')"
Tap "collapse" 2
AltSpace; Start-Sleep 2; Keys "fps"; Shot "321-coach-quick"; Keys "{ESC}" 1
Say "alive=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 3

# --- Пример ПК, у которого есть что исправить: монитор на 60 Гц, медленная память ---
$env:SAAR_COACH_TEST = "demo"
LogMark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 4; Click
$script:shotH = 140
if (WaitLog 'checkup said' 45) { Start-Sleep 1; Hover "drop:look" }
Shot "322-coach-demo-capsule"; $script:shotH = 720
if (Pos "drop:look") { Tap "drop:look" 3 } else { Tap "open" 3; Tap "page:checkup" 3 }
Shot "323-coach-demo"
TapFirst "ck-fix:rate:" 2; Shot "324-coach-demo-rate"
Tap "ck-rate:1" 2; Shot "325-coach-demo-kept"
Say "alive=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_COACH_TEST, Env:SAAR_PLAY_TEST
