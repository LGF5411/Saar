# Часть 26 (0.38): файлы в строке. Настоящие файлы в «Документах», «Загрузках» и «Изображениях»: набрать часть имени и открыть
# стрелкой с Enter, показать в папке, посмотреть самые свежие, утащить мышью; строка закрылась — имена забыты.
# Запускается из smoke.ps1: внутри полной проверки или одна (smoke=find); Shot, Tap, Keys, WaitLog, [M] — оттуда.
"--- find ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$env:SAAR_FILES_TEST = "10"
$script:shotH = 640
function Say($text) { "find: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function LastLog($pattern) { Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match $pattern } | Select-Object -Last 1 }
function Mem { $p.Refresh(); [int]($p.PrivateMemorySize64 / 1MB) }
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class Top {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  public static string Title() { var s = new StringBuilder(200); GetWindowTextW(GetForegroundWindow(), s, 200); return s.ToString(); }
}
"@
# Открыть строку, набрать и дождаться ответа на всё набранное (в журнале — только числа: сколько букв и сколько нашлось).
function Ask($text, $letters, $shot) {
  LogMark; AltSpace; WaitLog 'quick open' 5 | Out-Null; Start-Sleep 1; Keys $text 0
  $ok = WaitLog "^files found \d+ of .* letters=$letters " 10; Start-Sleep 1; Shot $shot
  Say "$text → $ok $(LastLog '^files found')"
}
$docs = [Environment]::GetFolderPath('MyDocuments'); $pics = [Environment]::GetFolderPath('MyPictures'); $down = Join-Path $env:USERPROFILE 'Downloads'
New-Item -ItemType Directory -Force "$docs\Trips and plans", $down, $pics | Out-Null
"Pack the tent" | Out-File "$docs\Trips and plans\Winter trip plan.txt"
"Old ones" | Out-File "$docs\winter tyres.txt"; (Get-Item "$docs\winter tyres.txt").LastWriteTime = (Get-Date).AddDays(-400)
"Paid" | Out-File "$down\saar invoice 2026.txt"
$lake = New-Object System.Drawing.Bitmap 640, 400; $g = [System.Drawing.Graphics]::FromImage($lake)
$g.Clear([System.Drawing.Color]::FromArgb(120, 170, 220)); $g.FillEllipse([System.Drawing.Brushes]::SteelBlue, 60, 210, 520, 150); $g.FillEllipse([System.Drawing.Brushes]::Gold, 470, 40, 90, 90)
$lake.Save("$pics\Winter lake.png"); $g.Dispose(); $lake.Dispose()

StartSaar; $before = Mem
[M]::SetCursorPos(200, 600) | Out-Null; Click; Start-Sleep 1
# --- Часть имени: список, стрелка вниз и Enter открывают ---
Ask "winter" 6 "280-find-list"
Say "names: $(WaitLog '^files read ' 20) $(LastLog '^files read ') | memory MB: $before → $(Mem)"
Keys " trip" 2; Keys "{DOWN}" 1; Shot "281-find-picked"
LogMark; Keys "{ENTER}" 1; $said = WaitLog 'ui: file open' 5; Start-Sleep 4; Full "282-find-opened"
Say "Enter: $said, in front: $([Top]::Title())"
Keys "%{F4}" 1
# --- «file …»: первый уже выбран, Shift+Enter показывает его в папке ---
Ask "file invoice" 7 "283-find-word"
LogMark; Keys "+{ENTER}" 1; $said = WaitLog 'ui: file reveal' 5; Start-Sleep 5
$shell = New-Object -ComObject Shell.Application
Say "Shift+Enter: $said, folder: $(($shell.Windows() | ForEach-Object { "$($_.LocationURL) [$(@($_.Document.SelectedItems() | ForEach-Object { $_.Name }) -join ', ')]" }) -join ' | ')"
$shell.Windows() | ForEach-Object { $_.Quit() }; Start-Sleep 1
# --- «files» — самые свежие; оттуда файл можно утащить мышью ---
Ask "files" 0 "284-find-fresh"; Keys "{ESC}" 1
Remove-Item "$env:TEMP\saar-drop.txt" -ErrorAction SilentlyContinue
$fp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$PSScriptRoot\dropform.ps1"
for ($i = 0; $i -lt 30 -and -not (Test-Path "$env:TEMP\saar-drop.txt"); $i++) { Start-Sleep -Milliseconds 500 }
[M]::SetCursorPos(400, 600) | Out-Null; Click; Start-Sleep 1
Ask "winter lake" 11 "285-find-photo"
$t = Pos "file-open:0"; LogMark
if ($t) { DragPath @(@($t[0], $t[1]), @(60, 520, 700)); Say "drag: $(WaitLog '^shelf drag 1 result=Ok\(1\)' 5)"; Start-Sleep 1; Shot "286-find-dragged" } else { Say "file-open:0 not in map" }
Say "drop log: $((Get-Content "$env:TEMP\saar-drop.txt" -ErrorAction SilentlyContinue) -join ' / ')"
Stop-Process -Id $fp.Id -Force -ErrorAction SilentlyContinue
# --- Строка закрылась — имена забыты, память вернулась ---
$open = Mem; LogMark; Keys "{ESC}" 1; [M]::SetCursorPos(400, 600) | Out-Null; Click
Say "forgotten: $(WaitLog '^files forgotten' 40) | memory MB: $open → $(Mem)"
Say "alive=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_FILES_TEST
