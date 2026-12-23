# Часть 18: индикаторы, загрузки, сообщения, яркость, перерыв.
# Запускается из smoke.ps1: одна (smoke=signs) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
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
# Метка — до запуска: на машине, которая работает уже давно, «Пора размяться» приходит в первые же секунды.
LogMark; $sgMark = $script:mark
StartSaar
LogMark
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
# На украинскую — просьбой к самому окну, как панель языков: клавиши из проверки Windows Server 2022 не слушает. Обратно — клавишами.
Add-Type @"
using System; using System.Runtime.InteropServices;
public class Lang {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadKeyboardLayoutW(string id, uint flags);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
  public static bool Ask(string id) { return PostMessageW(GetForegroundWindow(), 0x50, IntPtr.Zero, LoadKeyboardLayoutW(id, 0x80)); }
}
"@
LogMark
$asked = [Lang]::Ask('00000422')
"language to Ukrainian: asked=$asked seen=$(WaitLog 'kbd lang=0422 .*show=lang' 6)" | Out-File -Append -Encoding utf8 shots\info.txt
Start-Sleep -Milliseconds 300; Shot "112-lang"
Start-Sleep 3
# Назад на английскую раскладку: дальше строка Alt+Пробел печатает латиницей («volume 30», а не «мщдгьу 30»).
LogMark
Chord 0x12 0x10
$keys = WaitLog 'kbd lang=0409' 4
if (-not $keys) { [Lang]::Ask('00000409') | Out-Null }
"language back to English: keys=$keys seen=$(WaitLog 'kbd lang=0409' 5)" | Out-File -Append -Encoding utf8 shots\info.txt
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
TapFirst "msg-read:" 2      # прочитано: дальше впереди должно быть приглашение размяться, когда бы оно ни пришло
Tap "open" 3      # с последним прочитанным сообщением карточка сворачивается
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
# Перерыв: жучок зовёт размяться (в проверке — через 2,5 минуты за компьютером). Могло случиться и раньше: искать с начала части.
[M]::SetCursorPos(200, 600) | Out-Null
$script:mark = $sgMark
for ($i = 0; $i -lt 30 -and -not (WaitLog 'rest shown' 4 -quiet); $i++) { [M]::SetCursorPos(200 + ($i % 2) * 40, 600) | Out-Null }
if ($i -ge 30) { "wait 'rest shown': not in 2 min" | Out-File -Append shots\info.txt }
Start-Sleep 1; Shot "120-rest"
Tap "open" 3
# Впереди может стоять скачанный файл: он пришёл раньше. Тогда — на вкладку перерыва.
function Seen { ((LastLog '^ui: map').Substring(8) | ConvertFrom-Json).PSObject.Properties.Name }
foreach ($tab in @(Seen | Where-Object { $_ -like 'tab:n*' })) { if (Seen | Where-Object { $_ -like 'rest-go:*' }) { break }; Tap $tab 2 }
Shot "120b-rest-card"; TapFirst "rest-go:" 3; Shot "120c-rest-timer"
Tap "open" 3; TapFirst "remove:t" 2      # таймер помнится и после закрытия: у следующей части он стоял бы впереди вместо «Главной»
$log = Get-Content shots\selftest.log -Encoding utf8
"indicators: $(($log | Where-Object { $_ -match '^kbd |^dl |^toast|^screens|probe screens|ui: (msg|dl|rest|quick (vol|bri|rest))|shelf add' } | Select-Object -Last 50) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive18=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_BREAK_TEST
$script:shotH = 420
