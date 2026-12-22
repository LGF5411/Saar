# Проверочный запуск на сборочной машине: открыть Saar, понажимать мышью, снять экран.
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text;
public class M {
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  delegate bool Each(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  // Заголовки всех окон программы: у браузера их несколько на один процесс.
  public static string Titles(string process) {
    var pids = new HashSet<uint>(); foreach (var p in Process.GetProcessesByName(process)) pids.Add((uint)p.Id);
    var list = new List<string>();
    EnumWindows((h, l) => {
      uint pid; GetWindowThreadProcessId(h, out pid);
      var text = new StringBuilder(300);
      if (pids.Contains(pid) && IsWindowVisible(h) && GetWindowTextW(h, text, 300) > 0) list.Add(text.ToString());
      return true;
    }, IntPtr.Zero);
    list.Sort();
    return list.Count + " [" + string.Join(" | ", list) + "]";
  }
}
"@
[M]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force shots | Out-Null
$env:SAAR_SELFTEST = "$PWD\shots\selftest.log"
$env:SAAR_DEMO = "1"
# Игровая строка: «игра» в проверке — окно WinForms, оно не рисует через DirectX; FPS считаем у DWM (он рисует экран).
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$cx = [int]($b.Width / 2)
"screen $($b.Width)x$($b.Height)" | Out-File shots\info.txt

$script:shotH = 420
function Shot($name) {
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
  $w = [Math]::Min(880, $b.Width); $h = [Math]::Min($script:shotH, $b.Height)
  $crop = $bmp.Clone((New-Object System.Drawing.Rectangle ([int](($b.Width - $w) / 2)), 0, $w, $h), $bmp.PixelFormat)
  $crop.Save("$PWD\shots\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose(); $crop.Dispose()
}
function Click { [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80; [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
# Настоящее движение мыши (SetCursorPos окно, которое тянут, не замечает).
function MoveTo($x, $y) { [M]::mouse_event(0x8001, [uint32][Math]::Round($x * 65535 / ($b.Width - 1)), [uint32][Math]::Round($y * 65535 / ($b.Height - 1)), 0, [UIntPtr]::Zero) }
function Pull($x0, $y0, $x1, $y1) {
  MoveTo $x0 $y0; Start-Sleep -Milliseconds 350; [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200
  for ($i = 1; $i -le 6; $i++) { MoveTo ($x0 + ($x1 - $x0) * $i / 6) ($y0 + ($y1 - $y0) * $i / 6); Start-Sleep -Milliseconds 60 }
  Start-Sleep -Milliseconds 250; [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 400
}
# Нажать на кнопку островка по её имени: программа сама пишет в журнал, где какие кнопки (строка «ui: map»).
# 0.30: пять вкладок по делам, остальные страницы — подвкладки внутри: нет страницы в карте — сначала её вкладка.
$script:pageRoot = @{ weather = 'home'; city = 'home'; day = 'home'; ai = 'home'; add = 'home'; text = 'screen'; shelf = 'clip'; phone = 'clip'; control = 'pc'; game = 'pc'; scenes = 'pc'; ny = 'home'; free = 'game' }
function Tap($key, $wait = 2) {
  $line = Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -like 'ui: map *' } | Select-Object -Last 1
  if (-not $line) { "tap $key : no map" | Out-File -Append shots\info.txt; return }
  $map = $line.Substring(8) | ConvertFrom-Json
  $pt = $map.$key
  if ($pt) { $pt = @(([int](($b.Width - 760) / 2) + $pt[0]), $pt[1]) }
  elseif ($key -like 'page:*' -and $script:pageRoot.ContainsKey($key.Substring(5))) {
    Tap "page:$($script:pageRoot[$key.Substring(5)])" 2
    $pt = Pos $key
  }
  if (-not $pt) { "tap $key : not found in $($line.Substring(8))" | Out-File -Append shots\info.txt; return }
  [M]::SetCursorPos($pt[0], $pt[1]) | Out-Null
  Start-Sleep -Milliseconds 700; Click; Start-Sleep $wait
  "tap $key ok" | Out-File -Append shots\info.txt
}
function Pos($key) {
  for ($i = 0; $i -lt 10; $i++) {      # кнопка могла только что появиться: карта пишется через 0,7 с после показа
    $line = Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -like 'ui: map *' } | Select-Object -Last 1
    $pt = if ($line) { ($line.Substring(8) | ConvertFrom-Json).$key } else { $null }
    if ($pt) { return @(([int](($b.Width - 760) / 2) + $pt[0]), $pt[1]) }
    Start-Sleep -Milliseconds 300
  }
  return $null
}
# Навести курсор на кнопку: капля под курсором не уходит — так нажатие не опаздывает к её 5 с (машина проверки медленная).
function Hover($key) { $t = Pos $key; if ($t) { [M]::SetCursorPos($t[0], $t[1]) | Out-Null; Start-Sleep -Milliseconds 900 } else { "hover $key : not found" | Out-File -Append shots\info.txt } }
function Hotkey($vk) {   # Ctrl+Alt+клавиша
  [M]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); [M]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [M]::keybd_event($vk, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 80
  [M]::keybd_event($vk, 0, 2, [UIntPtr]::Zero); [M]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); [M]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
}
function Wheel($d) { [M]::mouse_event(0x0800, 0, 0, $d, [UIntPtr]::Zero) }
# Ждать новую строку в журнале Saar (после отметки LogMark), не дольше $secs секунд.
function LogMark { $script:mark = @(Get-Content shots\selftest.log -Encoding utf8).Count }
function WaitLog($pattern, $secs) {
  for ($i = 0; $i -lt $secs * 2; $i++) {
    if (@(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match $pattern }).Count) { return $true }
    Start-Sleep -Milliseconds 500
  }
  "wait '$pattern': not in $secs s" | Out-File -Append shots\info.txt
  return $false
}

# Нажать первую кнопку, имя которой начинается так.
function TapFirst($prefix, $wait = 2) {
  $line = Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -like 'ui: map *' } | Select-Object -Last 1
  if (-not $line) { "tapfirst $prefix : no map" | Out-File -Append shots\info.txt; return }
  $key = ($line.Substring(8) | ConvertFrom-Json).PSObject.Properties.Name | Where-Object { $_ -like "$prefix*" } | Select-Object -First 1
  if (-not $key) { "tapfirst $prefix : not found" | Out-File -Append shots\info.txt; return }
  Tap $key $wait
}
# Быстрая строка.
function AltSpace {
  [M]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [M]::keybd_event(0x20, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 80
  [M]::keybd_event(0x20, 0, 2, [UIntPtr]::Zero); [M]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
}
function Keys($k, $wait = 2) { [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep $wait }
function Full($name) {      # весь экран: видно ли, что Windows сам ничего не показывает в углу
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
  $bmp.Save("$PWD\shots\$name.png", [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}

Start-Process notepad -WindowStyle Maximized
Start-Sleep 4
# Выпуск (main): этот же код уже прошёл полную проверку на dev — при выпуске только сборка, установка и обновление (часть 12).
if ($env:SAAR_SMOKE -eq 'release') { . "$PSScriptRoot\smoke-update.ps1"; return }
# Одна часть отдельно (ручной запуск, например smoke=ny) — быстрый взгляд на новое, пока оно делается.
if ($env:SAAR_SMOKE -match '^[a-z]+$' -and $env:SAAR_SMOKE -ne 'full' -and (Test-Path "$PSScriptRoot\smoke-$($env:SAAR_SMOKE).ps1")) { . "$PSScriptRoot\smoke-$($env:SAAR_SMOKE).ps1"; Get-Content shots\info.txt; return }
[M]::SetCursorPos(200, 500) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 12
Shot "1-compact"
[M]::SetCursorPos($cx - 20, 26) | Out-Null; Start-Sleep 1; Shot "2-hover"
Click; Start-Sleep 2; Shot "3-open"
Wheel 120; Start-Sleep 2; Shot "4-wheel-up-compact"
Wheel 120; Start-Sleep 2; Shot "5-wheel-up-hidden"
[M]::SetCursorPos(200, 500) | Out-Null; Start-Sleep 1
[M]::SetCursorPos($cx, 7) | Out-Null; Start-Sleep 1; Click; Start-Sleep 2; Shot "6-shown-again"
[M]::SetCursorPos(200, 500) | Out-Null; Start-Sleep 1
"alive=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue

# --- Часть 2: настоящая музыка из браузера, без примера ---
Remove-Item Env:SAAR_DEMO
"--- real media ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$page = "file:///" + ("$PWD\.github\media-test.html" -replace '\\', '/')
$edgeArgs = "--no-first-run", "--no-default-browser-check", "--autoplay-policy=no-user-gesture-required", "--user-data-dir=$env:TEMP\saar-edge", "--window-size=900,600", $page
# Страница загрузилась — у окна её заголовок. Edge на машине сборки иногда застревает на «Loading…» — тогда второй запуск.
function EdgeReady($secs) {
  for ($i = 0; $i -lt $secs; $i++) {
    if (Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like 'Saar media test*' }) { return $true }
    Start-Sleep 1
  }
  return $false
}
Start-Process $edge -ArgumentList $edgeArgs
$ready = EdgeReady 25
if (-not $ready) {
  Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 3
  Start-Process $edge -ArgumentList $edgeArgs
  $ready = EdgeReady 30
}
"media page: ready=$ready" | Out-File -Append shots\info.txt
Start-Sleep 3
[M]::SetCursorPos(200, 600) | Out-Null
LogMark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
# Первый запуск за день: Saar здоровается, привет 12 с впереди, потом отдаёт капсулу музыке (в журнале «notice yield»).
# С 23:00 до 5:00 (время машины сборки) привета нет — музыка в капсуле сразу.
if (WaitLog 'hello shown' 25) { WaitLog 'notice yield' 30 | Out-Null }
Start-Sleep 2
Shot "7-real-media"
[M]::SetCursorPos($cx, 26) | Out-Null; Start-Sleep 1; Click; Start-Sleep 2; Shot "8-real-media-open"
[M]::SetCursorPos($cx, 146) | Out-Null; Start-Sleep 1; Click; Start-Sleep 4; Shot "9-real-media-paused"
"media: $((Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match 'probe media=|hello shown|notice yield|kind=media' } | Select-Object -First 8) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 2
# --- Часть 3: полноэкранный режим — островок должен спрятаться и вернуться ---
"--- fullscreen ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$k = Start-Process $edge -PassThru -ArgumentList "--kiosk", "--no-first-run", "--user-data-dir=$env:TEMP\saar-edge-kiosk", $page
Start-Sleep 8
Shot "10-fullscreen"
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep 5
Shot "11-after-fullscreen"
# --- Часть 4: мини-окно Claude — горячая клавиша, развернуть, вернуть, закрыть ---
"--- claude ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 740
# Кнопки шапки оболочки: рамка 440 px по центру, верх рамки на 78 px, шапка 46 px.
function ShellBtn($n, $wait = 3) { [M]::SetCursorPos($cx + 196 - 36 * $n, 101) | Out-Null; Start-Sleep -Milliseconds 700; Click; Start-Sleep $wait }
Hotkey 0x20; Start-Sleep 14; Shot "13-claude-mini"
ShellBtn 1 5; Shot "14-claude-full"
[M]::SetCursorPos($b.Width - 10 - 8 - 16 - 36, 101) | Out-Null; Start-Sleep -Milliseconds 700; Click; Start-Sleep 4; Shot "15-claude-mini-again"
ShellBtn 0 3; Shot "16-claude-closed"

# --- Часть 5: главная, погода, город (ввод с клавиатуры), компьютер, док ---
"--- home ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 740
Tap "open" 3; Shot "17-home"
Tap "page:pc" 5; Shot "18-pc"
Tap "page:home" 2
Tap "page:add" 5; Shot "19-add"
Tap "pin-app:0" 2
Tap "pin-web:0" 2
Tap "page:home" 2; Shot "20-home-with-dock"
Tap "dock:1" 12; $script:shotH = 740; Shot "21-web-mini"; $script:shotH = 740
ShellBtn 0 3
Tap "open" 3
Tap "page:weather" 3; Shot "22-weather"
Tap "page:city" 2
Tap "#city" 2
[System.Windows.Forms.SendKeys]::SendWait("^a"); Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait("Riga"); Start-Sleep 1; Shot "23-city-typing"
[System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 6; Shot "24-weather-riga"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 6

# --- Часть 6: буфер обмена, заметка, таймер с названием ---
"--- tools ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Set-Clipboard "saar first"; Start-Sleep 2
# Пароль из менеджера паролей и копия из инкогнито: Windows помечает «не запоминать» — в историю не попадают.
$ps5 = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms; `$d = New-Object System.Windows.Forms.DataObject; `$d.SetText('saar secret one'); `$d.SetData('ExcludeClipboardContentFromMonitorProcessing', (New-Object System.IO.MemoryStream(,[byte[]](0)))); [System.Windows.Forms.Clipboard]::SetDataObject(`$d, `$true)"
Start-Sleep 2
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms; `$d = New-Object System.Windows.Forms.DataObject; `$d.SetText('saar secret two'); `$d.SetData('CanIncludeInClipboardHistory', (New-Object System.IO.MemoryStream(,[byte[]](0,0,0,0)))); [System.Windows.Forms.Clipboard]::SetDataObject(`$d, `$true)"
Start-Sleep 2
$log = Get-Content shots\selftest.log -Encoding utf8
"private clipboard: skipped=$(($log | Where-Object { $_ -like '*clip private: skipped*' }).Count) leaked=$(($log | Where-Object { $_ -like '*clip len=15*' }).Count)" | Out-File -Append shots\info.txt
Set-Clipboard "saar second"; Start-Sleep 2
Tap "open" 3
Tap "page:home" 2; Shot "25-home-tools"
Tap "page:clip" 3; Shot "26-clipboard"
Tap "clip:1" 3
"clipboard now=$(Get-Clipboard)" | Out-File -Append shots\info.txt
Tap "page:home" 2
Tap "page:note" 2
Tap "#note" 2
[System.Windows.Forms.SendKeys]::SendWait("Buy milk"); Start-Sleep 1; Shot "27-note"
Tap "page:new" 2
Tap "#tname" 2
[System.Windows.Forms.SendKeys]::SendWait("Tea{ENTER}"); Start-Sleep 3; Shot "28-named-timer"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 6; Shot "29-compact-named-timer"
Tap "open" 3
Tap "page:home" 2
Tap "page:settings" 3; Shot "30-settings"
# 0.27.1: движение — как в Windows или своё («Движение» в «Настройках»); туда и обратно, в журнале motion on=…
# Строка внизу длинной страницы: сначала прокрутить (карта кнопок перепишется после прокрутки).
[M]::SetCursorPos([int]($b.Width / 2), 420) | Out-Null; Start-Sleep 1; Wheel -600; Start-Sleep 2
LogMark; Tap "motion" 2; WaitLog 'motion on=' 6 | Out-Null; Shot "30b-motion"
Tap "motion" 2
Tap "page:home" 2
Tap "page:text" 2
Tap "#text" 2
[System.Windows.Forms.SendKeys]::SendWait("hello world"); Start-Sleep 1
Tap "text-op:1" 2; Shot "32-text-upper"
Tap "page:home" 2
Tap "page:control" 6; Shot "33-control"
# 0.30: под подвкладками «Управление» длиннее карточки — «Питание» внизу: сначала прокрутить (карта перепишется сама)
[M]::SetCursorPos([int]($b.Width / 2), 420) | Out-Null; Start-Sleep 1; Wheel -600; Start-Sleep 2; Shot "33b-control-scrolled"
Tap "power:lock" 2
Tap "open" 3
Tap "page:home" 2
Tap "page:add" 4; Shot "31-add-names"
# --- Часть 7: экран — снимок всего экрана, выделение области, текст с экрана ---
"--- screen ---" | Out-File -Append -Encoding utf8 shots\selftest.log
function Drag($x0, $y0, $x1, $y1) {
  [M]::SetCursorPos($x0, $y0) | Out-Null; Start-Sleep -Milliseconds 500
  [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200
  [M]::SetCursorPos([int](($x0 + $x1) / 2), [int](($y0 + $y1) / 2)) | Out-Null; Start-Sleep -Milliseconds 200
  [M]::SetCursorPos($x1, $y1) | Out-Null; Start-Sleep -Milliseconds 300
  [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
Tap "page:screen" 3; Shot "34-screen"
Tap "snip:full" 7
Tap "open" 3; Shot "35-screen-full-result"
# 0.34: свежий снимок карточка показывает первым («Карман → Буфер») — к остальным кнопкам через «Экран»
Tap "page:screen" 2
Tap "snip:area" 5; Shot "36-snip-overlay"
Drag 150 250 560 430; Start-Sleep 7
Tap "open" 3; Shot "37-screen-area-result"
Tap "page:screen" 2; Shot "37b-screen-area-row"
Tap "snip:text" 5
Drag 0 20 500 140; Start-Sleep 7; Shot "38-screen-text-result"
Tap "open" 2
Tap "page:weather" 3; Shot "39-weather-new"
Tap "page:game" 5; Shot "40-game"
# 0.27.1: длинная «Игра» прокручивается внутри карточки (в журнале card tall), низ со «Свернуть» на месте
[M]::SetCursorPos([int]($b.Width / 2), 420) | Out-Null; Start-Sleep 1; Wheel -360; Start-Sleep 2; Shot "40b-game-scrolled"
Tap "page:note" 3
Tap "#remind" 2
[System.Windows.Forms.SendKeys]::SendWait("in test"); Start-Sleep 1
Tap "page:home" 2
Tap "page:ai" 3; Shot "42-ai"
Tap "page:home" 2
Tap "#ask" 2
[System.Windows.Forms.SendKeys]::SendWait("saar island test"); Start-Sleep 1
Tap "ask-google" 12; Shot "41-google"
ShellBtn 0 3
Tap "open" 3
# --- Часть 8: полка — файлы из буфера, копирование, «показать в папке», перетаскивание наружу и внутрь ---
"--- shelf ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$src = "$env:TEMP\saar-src"; New-Item -ItemType Directory -Force $src | Out-Null
Copy-Item shots\17-home.png "$src\photo.png"
"Saar shelf test" | Out-File -Encoding utf8 "$src\notes.txt"
"inbound" | Out-File -Encoding utf8 "$src\inbound.txt"
$ps5 = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
& $ps5 -NoProfile -STA -Command "Set-Clipboard -Path '$src\photo.png','$src\notes.txt'"
Tap "page:shelf" 3
Tap "shelf-paste" 6; Shot "43-shelf"
& $ps5 -NoProfile -STA -Command "Set-Clipboard -Value 'saar reset'"
Tap "shelf-copy:all" 3
$cb = & $ps5 -NoProfile -STA -Command "(Get-Clipboard -Format FileDropList | ForEach-Object { `$_.FullName }) -join ' | '"
"clipboard files: $cb" | Out-File -Append shots\info.txt
Tap "shelf-reveal:1" 6
$shell = New-Object -ComObject Shell.Application
"explorer: $(($shell.Windows() | ForEach-Object { $_.LocationURL }) -join ' | ')" | Out-File -Append shots\info.txt
$shell.Windows() | ForEach-Object { $_.Quit() }
Start-Sleep 2

# Окно-мишень: принимает файлы (проверка «наружу») и само отдаёт файл (проверка «внутрь»).
$form = @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$log = "$env:TEMP\saar-drop.txt"
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.TopMost = $true; $f.ShowInTaskbar = $false
$f.Location = New-Object System.Drawing.Point(0, 300); $f.Size = New-Object System.Drawing.Size(120, 330)
$f.BackColor = [System.Drawing.Color]::FromArgb(40, 90, 160); $f.AllowDrop = $true
$p = New-Object System.Windows.Forms.Panel
$p.Location = New-Object System.Drawing.Point(0, 0); $p.Size = New-Object System.Drawing.Size(120, 110)
$p.BackColor = [System.Drawing.Color]::FromArgb(220, 130, 40)
$f.Controls.Add($p)
$f.Add_DragEnter({ param($s, $e) if ($e.Data.GetDataPresent([System.Windows.Forms.DataFormats]::FileDrop)) { $e.Effect = [System.Windows.Forms.DragDropEffects]::Copy } })
$f.Add_DragDrop({ param($s, $e) "dropped: " + ($e.Data.GetData([System.Windows.Forms.DataFormats]::FileDrop) -join ' | ') | Out-File -Append -Encoding utf8 $log })
$p.Add_MouseDown({
  $c = New-Object System.Collections.Specialized.StringCollection
  [void]$c.Add("$env:TEMP\saar-src\inbound.txt")
  $d = New-Object System.Windows.Forms.DataObject; $d.SetFileDropList($c)
  $r = $p.DoDragDrop($d, [System.Windows.Forms.DragDropEffects]::Copy)
  "source result: $r" | Out-File -Append -Encoding utf8 $log
})
$f.Add_Shown({ "form ready" | Out-File -Append -Encoding utf8 $log })
[System.Windows.Forms.Application]::Run($f)
'@
$form | Out-File -Encoding utf8 "$src\dropform.ps1"
Remove-Item "$env:TEMP\saar-drop.txt" -ErrorAction SilentlyContinue
$fp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$src\dropform.ps1"
Start-Sleep 6

# Что под курсором: цепочка окон до верхнего, чей процесс, есть ли у окна приёмник перетаскивания OLE.
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public class W {
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X; public int Y; }
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr GetProp(IntPtr h, string name);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int k);
  public static string Chain(int x, int y) {
    var sb = new StringBuilder();
    var h = WindowFromPoint(new P { X = x, Y = y });
    for (int i = 0; h != IntPtr.Zero && i < 8; i++) {
      var c = new StringBuilder(64); GetClassName(h, c, 64); uint pid; GetWindowThreadProcessId(h, out pid);
      sb.Append(c.ToString() + "#" + pid + (GetProp(h, "OleDropTargetInterface") != IntPtr.Zero ? "[drop]" : "") + " ex=" + GetWindowLong(h, -20).ToString("x") + " > ");
      h = GetParent(h);
    }
    return sb.ToString() + " lbutton=" + GetAsyncKeyState(1).ToString("x");
  }
}
"@
"saar pid: $($p.Id)" | Out-File -Append shots\info.txt

# Настоящее движение мыши (не прыжки курсора) — перетаскивание Windows следит именно за ним.
function MoveAbs($x, $y) { [M]::mouse_event(0x8001, [uint32][Math]::Round($x * 65535 / ($b.Width - 1)), [uint32][Math]::Round($y * 65535 / ($b.Height - 1)), 0, [UIntPtr]::Zero) }
function DragPath($pts, $hold = 400) {
  [M]::SetCursorPos($pts[0][0], $pts[0][1]) | Out-Null; Start-Sleep -Milliseconds 600
  MoveAbs $pts[0][0] $pts[0][1]; Start-Sleep -Milliseconds 200
  [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300
  for ($k = 1; $k -lt $pts.Count; $k++) {
    $ax = $pts[$k - 1][0]; $ay = $pts[$k - 1][1]; $bx = $pts[$k][0]; $by = $pts[$k][1]
    for ($i = 1; $i -le 20; $i++) { MoveAbs ($ax + ($bx - $ax) * $i / 20) ($ay + ($by - $ay) * $i / 20); Start-Sleep -Milliseconds 50 }
    if ($pts[$k].Count -gt 2) { for ($j = 0; $j -lt $pts[$k][2] / 100; $j++) { MoveAbs ($bx + ($j % 2)) $by; Start-Sleep -Milliseconds 100 } }
    if ($pts[$k].Count -gt 3) { "probe $($pts[$k][3]): $([W]::Chain($bx, $by))" | Out-File -Append shots\info.txt }
  }
  Start-Sleep -Milliseconds $hold
  [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
Tap "page:shelf" 3
$t = Pos "shelf-item:0"
if ($t) { "probe tile: $([W]::Chain($t[0], $t[1]))" | Out-File -Append shots\info.txt; DragPath @(@($t[0], $t[1]), @(60, 520, 700, "out-target")); Start-Sleep 3; Shot "44-shelf-drag-out" }
else { "shelf-item:0 not in map" | Out-File -Append shots\info.txt }
Tap "collapse" 3
DragPath @(@(60, 350), @($cx, 24, 1800, "capsule"), @($cx, 330, 1200, "card")) 600
Start-Sleep 4; Shot "45-shelf-drop-in"
"drop log: $((Get-Content "$env:TEMP\saar-drop.txt" -ErrorAction SilentlyContinue) -join ' / ')" | Out-File -Append shots\info.txt
Stop-Process -Id $fp.Id -Force -ErrorAction SilentlyContinue
# --- Часть 9: картинка в буфере — в истории, снова в буфер, сохранить файлом, на полку ---
"--- clip image ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Tap "open" 3
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; [System.Windows.Forms.Clipboard]::SetImage([System.Drawing.Image]::FromFile('$src\photo.png'))"
Start-Sleep 2
Tap "page:clip" 3; Shot "46-clip-image"
& $ps5 -NoProfile -STA -Command "Set-Clipboard -Value 'saar text'"
Start-Sleep 2
TapFirst "cimg-copy:" 3
"clipboard has image after copy back: $(& $ps5 -NoProfile -STA -Command 'Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Clipboard]::ContainsImage()')" | Out-File -Append shots\info.txt
TapFirst "cimg-save:" 3
TapFirst "cimg-shelf:" 4
Tap "page:shelf" 3; Shot "47-shelf-with-image"
Tap "page:control" 5; Shot "48-control-links"

# --- Часть 10: список дел во вкладке заметок; диски и очистка (в проверке очистка только считает) ---
"--- notes and disks ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Tap "page:note" 3
Tap "note-new:list" 3
[System.Windows.Forms.SendKeys]::SendWait("milk{ENTER}"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("bread{ENTER}"); Start-Sleep 1
TapFirst "todo-tick:" 2; Shot "49-note-list"
Tap "page:pc" 8; Shot "50-pc-disks"
Tap "clean:temp" 2; Tap "clean:temp" 6; Shot "51-pc-clean"
# --- Часть 11: запись экрана — 4 секунды; островок на записи не виден ---
"--- rec ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Tap "open" 3
Tap "page:screen" 3
Tap "rec-start" 7; Shot "52-rec-capsule"
Start-Sleep 4
Tap "open" 3; Shot "53-rec-card"
# 0.31.1: пока идёт запись — снимок экрана и фильм на весь экран. В Windows 10 островок после этого оставался на записи
# чёрным прямоугольником 760×740; снимок экрана видит то же, что запись.
function Cover($name) {
  $bmp = New-Object System.Drawing.Bitmap 760, 700
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen([int](($b.Width - 760) / 2), 0, 0, 0, $bmp.Size)
  $n = 0; $black = 0
  for ($x = 10; $x -lt 760; $x += 30) { for ($y = 60; $y -lt 700; $y += 30) { $c = $bmp.GetPixel($x, $y); $n++; if ($c.R + $c.G + $c.B -lt 9) { $black++ } } }
  $g.Dispose(); $bmp.Dispose()
  "rec cover $name black=$([int](100 * $black / $n))%" | Out-File -Append shots\info.txt
}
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
# --- Часть 13: быстрая строка (Alt+Пробел) и подсказки при копировании ---
"--- quick ---" | Out-File -Append -Encoding utf8 shots\selftest.log
# Курсор далеко от островка: строку открывает клавиша, а не мышь. Сначала щелчок по Блокноту — после Enter фокус должен вернуться к нему.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 2
AltSpace; Start-Sleep 3; Shot "60-quick-open"
Keys "timer 1 tea"; Shot "61-quick-timer"
Keys "{ENTER}" 3; Shot "62-quick-timer-started"
"--- quick: after enter ---" | Out-File -Append -Encoding utf8 shots\selftest.log
AltSpace; Start-Sleep 3
Keys "15{%} of 2400"; Shot "63-quick-calc"
Keys "{ESC}"
AltSpace; Start-Sleep 3
Keys "notepad" 3; Shot "64-quick-app"
$before = @(Get-Process notepad -ErrorAction SilentlyContinue).Count
Keys "{ENTER}" 5
"quick app: notepad processes before=$before after=$(@(Get-Process notepad -ErrorAction SilentlyContinue).Count)" | Out-File -Append shots\info.txt
Shot "65-quick-app-launched"
# Капля с действиями (0.29): сумма (курсы могут прийти не сразу — тогда капля появится после них), цвет, текст на английском.
Tap "collapse" 2
LogMark
Set-Clipboard '$49.99'; WaitLog 'drop clip acts=copy' 10 | Out-Null; Start-Sleep 1; Hover "drop:copy"; Shot "66-drop-money"
Tap "drop:copy" 2
"clipboard after drop money: $(Get-Clipboard)" | Out-File -Append shots\info.txt
LogMark
Set-Clipboard '#ff8800'; WaitLog 'drop clip acts=hex' 6 | Out-Null; Start-Sleep 1; Hover "drop:hsl"; Shot "68-drop-color"
Tap "drop:hsl" 2
"clipboard after drop color: $(Get-Clipboard)" | Out-File -Append shots\info.txt
LogMark
Set-Clipboard 'The quick brown fox jumps over the lazy dog'; WaitLog 'drop clip acts=tr' 6 | Out-Null; Start-Sleep 1; Hover "drop:tr"; Shot "69-drop-translate"
Tap "drop:tr" 8; Shot "70-tip-translated"
Tap "tip-copy:out" 2
"clipboard after tip copy: $(Get-Clipboard)" | Out-File -Append shots\info.txt
Tap "page:settings" 3; Shot "71-settings"
Tap "collapse" 2
# --- Часть 14: перевод с экрана — Ctrl+Alt+T, слово «translate» в строке, подсказка у скриншота в буфере ---
"--- translate ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 560
$trForm = @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.TopMost = $true; $f.ShowInTaskbar = $false
$f.Location = New-Object System.Drawing.Point(120, 110); $f.Size = New-Object System.Drawing.Size(760, 130)
$f.BackColor = [System.Drawing.Color]::White
$l = New-Object System.Windows.Forms.Label
$l.Text = "The new season brings three maps and a free weapon skin for every player."
$l.Font = New-Object System.Drawing.Font('Segoe UI', 20)
$l.ForeColor = [System.Drawing.Color]::Black; $l.AutoSize = $false; $l.Dock = 'Fill'; $l.Padding = New-Object System.Windows.Forms.Padding(14)
$f.Controls.Add($l)
[System.Windows.Forms.Application]::Run($f)
'@
$trForm | Out-File -Encoding utf8 "$src\trform.ps1"
$tp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$src\trform.ps1"
Start-Sleep 5
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
Hotkey 0x54; Start-Sleep 3; Shot "72-tr-hint"
Drag 125 115 875 235; Start-Sleep 10; Shot "73-tr-result"
Set-Clipboard 'saar before tr'; Start-Sleep 2
Keys "{ENTER}" 3
"clipboard after tr enter: $(Get-Clipboard)" | Out-File -Append shots\info.txt
Shot "74-tr-closed"
# 0.31.1: тот же текст ещё раз (окно выделения прятали и показали снова), потом ещё раз, не закрывая перевод, и из строки.
# До 0.31.1 со второго раза снимок выходил чёрным — «Текст не найден» (его находка).
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
Hotkey 0x54; Start-Sleep 3
LogMark; Drag 125 115 875 235; WaitLog 'snip tr (shown|no text|failed)' 14 | Out-Null; Start-Sleep 1; Shot "74-tr-second"
LogMark; Drag 125 115 875 235; WaitLog 'snip tr (shown|no text|failed)' 14 | Out-Null; Start-Sleep 1; Shot "74-tr-third"
Keys "{ESC}" 2
AltSpace; Start-Sleep 3
Keys "translate" 2; Shot "75-quick-translate"
Keys "{ENTER}" 4; Shot "76-tr-from-quick"
LogMark; Drag 125 115 875 235; WaitLog 'snip tr (shown|no text|failed)' 14 | Out-Null; Start-Sleep 1; Shot "76-tr-fourth"
Keys "{ESC}" 2
Stop-Process -Id $tp.Id -Force -ErrorAction SilentlyContinue
# Скриншот с английским текстом в буфере → капля «Снимок в буфере», нашёлся текст — первой встаёт «Перевести» → перевод.
Tap "collapse" 2
LogMark
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object System.Drawing.Bitmap 900, 160; `$g = [System.Drawing.Graphics]::FromImage(`$b); `$g.Clear([System.Drawing.Color]::White); `$g.DrawString('Your order has shipped. It will arrive on Tuesday between nine and noon.', (New-Object System.Drawing.Font('Segoe UI', 20)), [System.Drawing.Brushes]::Black, 16, 50); [System.Windows.Forms.Clipboard]::SetImage(`$b)"
WaitLog 'drop img\S+ more=tr' 12 | Out-Null; Start-Sleep 1; Hover "drop:tr"; Shot "77-drop-shot"
Tap "drop:tr" 9; Shot "78-tip-shot-translated"
Tap "collapse" 2
$script:shotH = 420
$log = Get-Content shots\selftest.log -Encoding utf8
"quick and tips: $(($log | Where-Object { $_ -match 'hotkey quick|quick open|quick |tip |drop |start apps|rates ' }) -join ' | ')" | Out-File -Append shots\info.txt
"translate repeats: $(@($log | Where-Object { $_ -match 'snip done mode=tr ok=true' }).Count) of 4 read, $(@($log | Where-Object { $_ -match 'snip tr shown' }).Count) of 4 shown, $(@($log | Where-Object { $_ -match 'snip tr no text|snip flat' }).Count) empty" | Out-File -Append shots\info.txt
"translate: $(($log | Where-Object { $_ -match 'hotkey tr|snip start mode=tr|snip done mode=tr|snip tr|snip copy|snip cancel|clip image text|tip tr-shot|drop img|tip translated|translate probe|own=true' }) -join ' | ')" | Out-File -Append shots\info.txt
# --- Часть 15: игровая строка — «игра» на весь экран, строка справа сверху, Ctrl+Shift+стрелки, FPS, пинг ---
"--- game bar ---" | Out-File -Append -Encoding utf8 shots\selftest.log
function ShotTop($name, $h = 110) {   # верх экрана во всю ширину: строка стоит в углу
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
  $bmp.Save("$PWD\shots\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
}
function CtrlShift($vk, $ext = 1) {   # Ctrl+Shift+клавиша; стрелки — «расширенные» клавиши
  [M]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); [M]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero)
  [M]::keybd_event($vk, 0, $ext, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80
  [M]::keybd_event($vk, 0, $ext + 2, [UIntPtr]::Zero); [M]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero); [M]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
  Start-Sleep 2
}
$pm = "src-tauri\target\release\bin\PresentMon.exe"
if (Test-Path $pm) {
  $sig = Get-AuthenticodeSignature $pm
  "presentmon: $((Get-Item $pm).Length) bytes sha256=$((Get-FileHash $pm -Algorithm SHA256).Hash) sig=$($sig.Status) $($sig.SignerCertificate.Subject)" | Out-File -Append shots\info.txt
} else { "presentmon: missing $pm" | Out-File -Append shots\info.txt }
$gameForm = @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# DirectX 11 frames on the WARP software adapter (no GPU here): PresentMon sees them as a real game.
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class Dx {
    [StructLayout(LayoutKind.Sequential)]
    public struct ModeDesc { public uint Width, Height, RefreshNum, RefreshDen, Format, ScanlineOrdering, Scaling; }
    [StructLayout(LayoutKind.Sequential)]
    public struct SwapDesc { public ModeDesc BufferDesc; public uint SampleCount, SampleQuality, BufferUsage, BufferCount; public IntPtr OutputWindow; public int Windowed; public uint SwapEffect, Flags; }
    [DllImport("d3d11.dll")]
    static extern int D3D11CreateDeviceAndSwapChain(IntPtr adapter, int driverType, IntPtr software, uint flags, IntPtr levels, uint numLevels, uint sdk, ref SwapDesc desc, out IntPtr chain, out IntPtr device, out int level, out IntPtr context);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)]
    delegate int PresentFn(IntPtr self, uint sync, uint flags);
    static IntPtr chain;
    static PresentFn present;
    public static int Init(IntPtr hwnd, int w, int h) {
        SwapDesc d = new SwapDesc();
        d.BufferDesc.Width = (uint)w; d.BufferDesc.Height = (uint)h; d.BufferDesc.Format = 28;
        d.SampleCount = 1; d.BufferUsage = 0x20; d.BufferCount = 1; d.OutputWindow = hwnd; d.Windowed = 1;
        IntPtr device, context; int level;
        int hr = D3D11CreateDeviceAndSwapChain(IntPtr.Zero, 5, IntPtr.Zero, 0, IntPtr.Zero, 0, 7, ref d, out chain, out device, out level, out context);
        if (hr >= 0) {
            IntPtr vtbl = Marshal.ReadIntPtr(chain);
            present = (PresentFn)Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(vtbl, 8 * IntPtr.Size), typeof(PresentFn));
        }
        return hr;
    }
    public static int Present() { return present == null ? -1 : present(chain, 0, 0); }
}
"@
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.WindowState = 'Maximized'; $f.Text = 'Saar game test'
$f.BackColor = [System.Drawing.Color]::FromArgb(44, 70, 104)
$hud = New-Object System.Windows.Forms.Label
$hud.Text = 'HP 100   AMMO 30/90'; $hud.Font = New-Object System.Drawing.Font('Segoe UI', 18); $hud.ForeColor = [System.Drawing.Color]::White
$hud.AutoSize = $true; $hud.Location = New-Object System.Drawing.Point(16, 12); $f.Controls.Add($hud)
$view = New-Object System.Windows.Forms.Panel
$view.Size = New-Object System.Drawing.Size(480, 270); $view.Location = New-Object System.Drawing.Point(272, 220); $f.Controls.Add($view)
$box = New-Object System.Windows.Forms.Panel
$box.BackColor = [System.Drawing.Color]::FromArgb(120, 200, 120); $box.Size = New-Object System.Drawing.Size(90, 90); $box.Location = New-Object System.Drawing.Point(100, 560)
$f.Controls.Add($box)
$f.Add_Shown({ $script:hr = [Dx]::Init($view.Handle, 480, 270); ('d3d init hr=0x{0:X8}' -f $script:hr) | Out-File -Encoding utf8 "$env:TEMP\saar-game-d3d.txt" })
$t = New-Object System.Windows.Forms.Timer; $t.Interval = 15; $script:x = 0; $script:n = 0
$t.Add_Tick({ $script:x = ($script:x + 7) % 760; $box.Left = 100 + $script:x; if ([Dx]::Present() -ge 0) { $script:n++ }; if ($script:n % 300 -eq 1) { "frames=$($script:n)" | Out-File -Append -Encoding utf8 "$env:TEMP\saar-game-d3d.txt" } })
$t.Start()
[System.Windows.Forms.Application]::Run($f)
'@
$gameForm | Out-File -Encoding utf8 "$src\gameform.ps1"
$gp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$src\gameform.ps1"
Start-Sleep 4
[M]::SetCursorPos(500, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 4
for ($i = 0; $i -lt 12; $i++) { [M]::SetCursorPos(400 + $i * 15, 620) | Out-Null; Start-Sleep -Milliseconds 120; if ($i % 4 -eq 3) { Click } }
Start-Sleep 5
ShotTop "80-game-right"
"game d3d: $((Get-Content "$env:TEMP\saar-game-d3d.txt" -ErrorAction SilentlyContinue | Select-Object -First 1)) $((Get-Content "$env:TEMP\saar-game-d3d.txt" -ErrorAction SilentlyContinue | Select-Object -Last 1))" | Out-File -Append shots\info.txt
if (Test-Path $pm) {
  # Что видит PresentMon на этой машине: полное слежение по «игре», «только кадры» по ней же и по всем процессам.
  $lite = @('--no_track_display', '--no_track_gpu', '--no_track_input')
  foreach ($probe in @(@('full', @('--process_id', "$($gp.Id)")), @('lite', (@('--process_id', "$($gp.Id)") + $lite)), @('lite-all', $lite))) {
    $pa = $probe[1]
    $out = & $pm $pa --output_stdout --no_console_stats --stop_existing_session --session_name SaarProbe --timed 3 --terminate_after_timed 2>&1 | Select-Object -First 3
    "presentmon probe $($probe[0]): $($out -join ' || ')" | Out-File -Append shots\info.txt
  }
}
CtrlShift 0x25; CtrlShift 0x25; ShotTop "81-game-left"
CtrlShift 0x26; ShotTop "82-game-info-left"
CtrlShift 0x28; CtrlShift 0x28; ShotTop "83-game-modest-left"
CtrlShift 0x27; CtrlShift 0x27; CtrlShift 0x26; Start-Sleep 3; ShotTop "84-game-standard-right"
CtrlShift 0x20 0; Start-Sleep 1; ShotTop "85-game-island-shown" 140
CtrlShift 0x20 0; Start-Sleep 1; ShotTop "86-game-bar-again"
Stop-Process -Id $gp.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 5; ShotTop "87-after-game"
# Кнопка «Разрешить» запускает копию Saar с правами администратора; здесь проверка и так от администратора — сразу копия.
$sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$gr = Start-Process "src-tauri\target\release\saar.exe" -ArgumentList "--saar-perf-access", $sid -PassThru -Wait
$member = & $ps5 -NoProfile -Command "[bool](Get-LocalGroupMember -SID 'S-1-5-32-559' -ErrorAction SilentlyContinue | Where-Object { `$_.SID.Value -eq '$sid' })"
"perf grant direct: exit=$($gr.ExitCode) member=$member" | Out-File -Append shots\info.txt
$log = Get-Content shots\selftest.log -Encoding utf8
"game bar: $(($log | Where-Object { $_ -match 'game=|game monitor|bar |fps |ping |perf |fullscreen exe' }) -join ' | ')" | Out-File -Append shots\info.txt
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 6
"alive2=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
# --- Часть 16: утро, вечер и «День в цифрах» — приветствие при запуске, итоги дня, страница «Сегодня», настройки ---
# SAAR_DAY_TEST: Saar здоровается сразу при запуске и показывает итоги через 30 секунд, в любое время суток.
# Дни Saar считает и в прошлых частях: days.json в папке данных уже должен быть.
"--- day ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 720
$env:SAAR_DAY_TEST = "1"
[M]::SetCursorPos(200, 600) | Out-Null
LogMark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
# Привет и итоги тихие: 12 с впереди, потом уступают живому (здесь — сработавший таймер из прошлых частей). Снимать сразу.
WaitLog 'hello shown' 30 | Out-Null
Start-Sleep 2
Shot "90-hello-capsule"
Tap "open" 3; Shot "91-hello-card"
# «Спланировать день с Claude»: привет закрывается, открывается мой чат с готовым текстом (на машине сборки — страница входа).
TapFirst "claude-plan:" 8; Shot "91b-claude-plan"
ShellBtn 0 3
[M]::SetCursorPos(200, 600) | Out-Null
WaitLog 'evening shown' 45 | Out-Null
Start-Sleep 2
Shot "92-evening-capsule"
Tap "open" 3; Shot "93-evening-card"
TapFirst "claude-day:" 8; Shot "93b-claude-day"
ShellBtn 0 3
Tap "open" 3
Tap "page:home" 3; Shot "94-home-dayrow"
Tap "page:day" 3; Shot "95-day-page"
Tap "page:settings" 3; Shot "96-settings"
# --- Часть 17: спросить Claude про экран — строка на «Экране», кнопка «Экран» в окне Claude, Esc, тот же разговор; строка «claude …» ---
"--- ask claude ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$ps5 = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
Tap "page:screen" 3; Shot "97-screen-ask-row"
Tap "claude-shot" 3; Shot "98-ask-overlay"
LogMark
Drag 150 250 560 430
WaitLog 'ask claude ok=' 20 | Out-Null
Start-Sleep 8; Shot "99-ask-claude-hint"
"ask: clipboard has image = $(& $ps5 -NoProfile -STA -Command 'Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Clipboard]::ContainsImage()')" | Out-File -Append shots\info.txt
# Кнопка «Экран» в шапке окна Claude (левее «назад»): выделение, Esc — окно возвращается как было.
[M]::SetCursorPos($cx + 21, 101) | Out-Null; Start-Sleep -Milliseconds 700; Click; Start-Sleep 3; Shot "100-ask-from-shell"
Keys "{ESC}" 3; Shot "101-ask-cancelled"
[M]::SetCursorPos($cx + 21, 101) | Out-Null; Start-Sleep -Milliseconds 700; Click; Start-Sleep 3
LogMark
Drag 150 250 560 430
WaitLog 'ask claude ok=true same=true' 20 | Out-Null
Start-Sleep 3; Shot "102-ask-same-chat"
ShellBtn 0 3
# Быстрая строка: «claude …» — вопрос в чат Claude (отправляет человек).
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3
Keys "claude hello from saar test"; Shot "103-quick-claude"
LogMark
Keys "{ENTER}" 2
WaitLog 'claude quick' 10 | Out-Null
Start-Sleep 6; Shot "104-quick-claude-open"
ShellBtn 0 3
$log = Get-Content shots\selftest.log -Encoding utf8
"claude: $(($log | Where-Object { $_ -match 'claude (plan|day|quick)|mini_open claude|ask claude|snip (start|done) mode=ask|snip cancel|ui ask' } | Select-Object -Last 20) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
$days = Get-ChildItem "$env:APPDATA\*\days.json" -ErrorAction SilentlyContinue | Select-Object -First 1
"day file: $($days.FullName) $($days.Length) bytes" | Out-File -Append shots\info.txt
if ($days) { $raw = Get-Content $days.FullName -Raw -Encoding utf8; "day json: $($raw.Substring(0, [Math]::Min(900, $raw.Length)))" | Out-File -Append -Encoding utf8 shots\info.txt }
$log = Get-Content shots\selftest.log -Encoding utf8
"day: $(($log | Where-Object { $_ -match 'day load|day now|day hello|day track|hello |evening |notice yield|mood=(hello|proud|yawn|love)' } | Select-Object -Last 16) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive3=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_DAY_TEST
$script:shotH = 420
# --- Часть 18: индикаторы, загрузки, сообщения, яркость, перерыв (0.28) ---
# SAAR_BREAK_TEST: жучок зовёт размяться уже через 2,5 минуты за компьютером.
"--- indicators ---" | Out-File -Append -Encoding utf8 shots\selftest.log
"os: $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version)" | Out-File -Append shots\info.txt
function Key($vk) { [M]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [M]::keybd_event($vk, 0, 2, [UIntPtr]::Zero) }
function Chord($a, $b) {
  [M]::keybd_event($a, 0, 0, [UIntPtr]::Zero); [M]::keybd_event($b, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80
  [M]::keybd_event($b, 0, 2, [UIntPtr]::Zero); [M]::keybd_event($a, 0, 2, [UIntPtr]::Zero)
}
# Вторая раскладка — украинская: язык ввода должен меняться по Alt+Shift (или Win+Пробел).
$langs = Get-WinUserLanguageList; $langs.Add("uk-UA"); Set-WinUserLanguageList $langs -Force
"languages: $((Get-WinUserLanguageList | ForEach-Object { $_.LanguageTag }) -join ', ')" | Out-File -Append shots\info.txt
# Доступ к уведомлениям: в прошлых частях Windows Server отказал (access=denied). Записать, что стоит в его настройках
# («Конфиденциальность → Уведомления»), и открыть доступ, как это делает человек в «Параметрах».
$cs = 'SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
foreach ($k in "HKLM:\$cs", "HKCU:\$cs", "HKCU:\$cs\NonPackaged", 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\PushNotifications') {
  $v = Get-ItemProperty $k -ErrorAction SilentlyContinue
  $sub = (Get-ChildItem $k -ErrorAction SilentlyContinue | ForEach-Object { $_.PSChildName }) -join ','
  "consent $k : $(if ($v) { ($v.PSObject.Properties | Where-Object { $_.Name -notlike 'PS*' } | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ' ' } else { 'none' }) sub=[$sub]" | Out-File -Append shots\info.txt
}
foreach ($k in "HKLM:\$cs", "HKCU:\$cs", "HKCU:\$cs\NonPackaged") {
  New-Item $k -Force -ErrorAction SilentlyContinue | Out-Null
  Set-ItemProperty $k -Name Value -Value 'Allow' -ErrorAction SilentlyContinue
}
$env:SAAR_BREAK_TEST = "1"
$script:shotH = 720
[M]::SetCursorPos(200, 600) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 12
Shot "110-indicators-start"
# Сработавший таймер «tea» из прошлых частей занимает капсулу (срочное важнее индикаторов) — закрыть его.
Tap "open" 3; TapFirst "remove:" 2; Tap "collapse" 2
Shot "110b-indicators-clear"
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
LogMark
Chord 0x12 0x10
if (-not (WaitLog 'kbd .*show=lang' 5)) { Chord 0x5B 0x20; Start-Sleep 1; Key 0x1B; WaitLog 'kbd .*show=lang' 5 | Out-Null }
Start-Sleep -Milliseconds 300; Shot "112-lang"
Start-Sleep 3
# Назад на английскую раскладку: дальше строка Alt+Пробел печатает латиницей («volume 30», а не «мщдгьу 30»).
LogMark
Chord 0x12 0x10
if (-not (WaitLog 'kbd lang=0409' 5)) { Chord 0x5B 0x20; Start-Sleep 1; Key 0x1B; WaitLog 'kbd lang=0409' 5 | Out-Null }
Start-Sleep 3
# Загрузка: временный файл, как у Chrome, растёт 9 секунд и становится готовым файлом.
$dl = (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self.Path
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
# Перерыв: жучок зовёт размяться (в проверке — через 2,5 минуты за компьютером).
[M]::SetCursorPos(200, 600) | Out-Null
for ($i = 0; $i -lt 30 -and -not (WaitLog 'rest shown' 4); $i++) { [M]::SetCursorPos(200 + ($i % 2) * 40, 600) | Out-Null }
Start-Sleep 1; Shot "120-rest"
Tap "open" 3; Shot "120b-rest-card"
TapFirst "rest-go:" 3; Shot "120c-rest-timer"
$log = Get-Content shots\selftest.log -Encoding utf8
"indicators: $(($log | Where-Object { $_ -match '^kbd |^dl |^toast|^screens|probe screens|ui: (msg|dl|rest|quick (vol|bri|rest))|shelf add' } | Select-Object -Last 50) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive18=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_BREAK_TEST
$script:shotH = 420
# --- Часть 19: капля с действиями (0.29) — текст и «В заметку», наведение, ссылка → QR-код и мини-окно, снимок → Claude, текст со снимка, загрузка → полка ---
"--- drop ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$script:shotH = 140
[M]::SetCursorPos(200, 600) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 12
# Сработавшие таймеры из прошлых частей занимают капсулу — убрать.
Tap "open" 3; TapFirst "remove:" 2; TapFirst "remove:" 2; Tap "collapse" 2
Shot "120d-drop-start"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'Встреча перенесена на четверг, 15:30'
WaitLog 'drop clip acts=claude,google,note' 6 | Out-Null; Start-Sleep 1; Shot "121-drop-text"
Hover "drop:google"; Shot "121b-drop-hover"
LogMark
Tap "drop:note" 2; WaitLog 'drop note' 4 | Out-Null; Shot "122-drop-note"
# Ссылка: QR-код на карточке (снимок потом читается rqrr), «Скопировать ссылку»; другая ссылка — в мини-окне.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'https://github.com/LGF5411/Saar'
WaitLog 'drop clip acts=open,qr,mini' 6 | Out-Null; Start-Sleep 1; Hover "drop:qr"; Shot "123-drop-link"
Tap "drop:qr" 3; WaitLog 'drop qr len=\d+ ver=[1-9]' 4 | Out-Null
$script:shotH = 740; Shot "123q-drop-qr"; $script:shotH = 140
Set-Clipboard 'x'; Tap "qr-copy" 2
"clipboard after qr-copy: $(Get-Clipboard)" | Out-File -Append shots\info.txt
Tap "collapse" 2
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'https://github.com/LGF5411/Saar/releases'
WaitLog 'drop clip acts=open,qr,mini' 6 | Out-Null; Start-Sleep 1; Hover "drop:mini"
Tap "drop:mini" 8; WaitLog 'mini_open link' 4 | Out-Null
$script:shotH = 740; Shot "123b-drop-link-mini"; $script:shotH = 140
ShellBtn 0 3
# Снимок без текста: «Спросить Claude» — окно Claude и подсказка Ctrl+V (снимок уже в буфере).
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
# (photo.png не годится: на нём снимок Блокнота с текстом — рисуем картинку без букв.)
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object System.Drawing.Bitmap 640, 360; `$g = [System.Drawing.Graphics]::FromImage(`$b); `$g.Clear([System.Drawing.Color]::FromArgb(40, 60, 90)); `$g.FillEllipse([System.Drawing.Brushes]::Orange, 220, 70, 200, 200); `$g.FillRectangle([System.Drawing.Brushes]::SeaGreen, 0, 290, 640, 70); [System.Windows.Forms.Clipboard]::SetImage(`$b)"
WaitLog 'drop img\S+ acts=mark,claude,shelf' 8 | Out-Null; Start-Sleep 1; Hover "drop:claude"     # курсор на капле — она ждёт распознавания
WaitLog 'drop img\S+ text letters' 10 | Out-Null; Shot "124-drop-image"
Tap "drop:claude" 3; WaitLog 'ask claude ok=true .*text=false' 10 | Out-Null
Start-Sleep 6; $script:shotH = 740; Shot "124b-drop-claude"; $script:shotH = 140
"drop: clipboard has image = $(& $ps5 -NoProfile -STA -Command 'Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Clipboard]::ContainsImage()')" | Out-File -Append shots\info.txt
ShellBtn 0 3
# Снимок с коротким текстом не на чужом языке: первой встаёт «Скопировать текст со снимка».
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object System.Drawing.Bitmap 700, 140; `$g = [System.Drawing.Graphics]::FromImage(`$b); `$g.Clear([System.Drawing.Color]::White); `$g.DrawString('Downloads Settings 2026', (New-Object System.Drawing.Font('Segoe UI', 28)), [System.Drawing.Brushes]::Black, 20, 40); [System.Windows.Forms.Clipboard]::SetImage(`$b)"
WaitLog 'drop img\S+ more=mark,text' 12 | Out-Null; Start-Sleep 1; Hover "drop:text"; Shot "125-drop-image-text"
Tap "drop:text" 2
"clipboard after drop text from image: $(Get-Clipboard)" | Out-File -Append shots\info.txt
# Загрузка: «Загружено» и капля — открыть, папка, на полку.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
$tmp = Join-Path $dl "saar-drop-test.zip.crdownload"
[System.IO.File]::WriteAllBytes($tmp, (New-Object byte[] (3MB)))
Start-Sleep 4
Rename-Item $tmp "saar-drop-test.zip"
WaitLog 'drop dl\d+ acts=open,folder,shelf' 10 | Out-Null; Start-Sleep 1; Hover "drop:shelf"; Shot "126-drop-download"
Tap "drop:shelf" 3; WaitLog 'shelf add 1/1 from=download' 4 | Out-Null; Shot "126b-drop-download-shelf"
# Не трогал — капля сама втягивается обратно.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'Купить молоко'
WaitLog 'drop clip' 6 | Out-Null
WaitLog 'drop gone clip' 14 | Out-Null; Start-Sleep 1; Shot "127-drop-gone"
$log = Get-Content shots\selftest.log -Encoding utf8
"drop: $(($log | Where-Object { $_ -match 'ui: drop |claude clip|ask claude|mini_open link|shelf add' } | Select-Object -Last 40) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive19=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
# --- Часть 20: сценарии (вечер, фокус, созвон, игра), карточка по ситуации, подсказка жучка, «?» в строке (0.31) ---
# SAAR_SCENE_TEST: вечер наступает по переключателю, подсказка — одна, сразу после первого фокуса, для «игры» (powershell.exe)
# выбраны SaarAsk (при закрытии спрашивает про сохранение) и SaarTray (прячется в трей) — собираются здесь же из closeapps.cs.
$apps = "$env:TEMP\saarapps"; New-Item -ItemType Directory -Force $apps | Out-Null
& $ps5 -NoProfile -Command "Add-Type -Path .github\closeapps.cs -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly $apps\SaarAsk.exe -OutputType WindowsApplication" 2>&1 | Out-File -Append shots\info.txt
Copy-Item "$apps\SaarAsk.exe" "$apps\SaarTray.exe"; Copy-Item "$apps\SaarAsk.exe" "$apps\Lobby.exe"
"--- scenes ---" | Out-File -Append -Encoding utf8 shots\selftest.log
$env:SAAR_SCENE_TEST = "1"
$script:shotH = 720
[M]::SetCursorPos(200, 600) | Out-Null
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 12
LogMark; $scMark = $script:mark
Tap "open" 3; TapFirst "remove:" 2; TapFirst "remove:" 2; Tap "collapse" 2
# Страница «Сценарии» (Система → Сценарии); вечер: выключить и включить — в проверке это «наступил вечер».
Tap "open" 3; Tap "page:scenes" 3; Shot "130-scenes"
Tap "scene:evening" 2; Tap "scene:evening" 3
WaitLog 'scene evening start' 6 | Out-Null; Shot "131-scenes-evening"
Tap "collapse" 2
# Фокус из строки: «focus 1» — минута; сообщение за это время ждёт, потом жучок зовёт размяться, пришедшее — одной строкой.
# На это время Saar включает «Не беспокоить» в самом Windows (на машине сборки оно включено всегда — сначала сделать как на обычном ПК).
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\quiet.ps1 -Set Unrestricted 2>&1 | Out-File -Append -Encoding utf8 shots\info.txt
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 -Title 'Before focus' 2>&1 | Out-File -Append shots\info.txt
Full "131b-screen-loud"; Start-Sleep 7
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3
Keys "focus 1"; Shot "132-quick-focus"
Keys "{ENTER}" 2
WaitLog 'scene focus start min=1' 5 | Out-Null
$script:shotH = 140; Shot "133-focus"
WaitLog 'scene focus quiet=on' 5 | Out-Null
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\quiet.ps1 2>&1 | Out-File -Append -Encoding utf8 shots\info.txt
LogMark
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 2>&1 | Out-File -Append shots\info.txt
Full "134b-screen-quiet"
WaitLog 'msg held why=focus' 15 | Out-Null; Start-Sleep 1; Shot "134-focus-held"
# Таймер кончился — карточка раскрывается сама (как у любого таймера): «Фокус окончен», пришедшее и «Перерыв 5 минут».
WaitLog 'scene focus end' 80 | Out-Null
WaitLog 'msg summary why=focus' 4 | Out-Null
WaitLog 'scene focus quiet=off' 5 | Out-Null
Start-Sleep 2; $script:shotH = 720; Shot "135-focus-end"
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\quiet.ps1 2>&1 | Out-File -Append -Encoding utf8 shots\info.txt
TapFirst "focus-msgs:" 3; Shot "136-focus-msgs"
TapFirst "msg-read:" 2; Tap "collapse" 2
# Подсказка жучка (обычно раз в день, с 10:00, после 15 минут за компьютером; в проверке — сразу после фокуса).
[M]::SetCursorPos(200, 600) | Out-Null
WaitLog 'hint shown' 45 | Out-Null
Start-Sleep 1; $script:shotH = 140; Shot "137-hint"; $script:shotH = 720
Tap "open" 3; Shot "138-hint-card"
TapFirst "dismiss:" 2
# «?» в строке: что она умеет — примеры кнопками; нажал пример — он в строке.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3
Keys "?" 2; Shot "139-quick-help"
TapFirst "quick-ex:" 2; Shot "139b-quick-ex"
Keys "{ESC}" 2
# Карточка по ситуации: скопировал — раскрытый островок сразу на «только что скопировал»; снимок в буфере — так же.
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
Set-Clipboard 'Созвон с командой в пятницу в 11:00'
WaitLog 'drop clip acts=' 6 | Out-Null
Tap "open" 3
WaitLog 'open how=click page=fresh why=text' 4 | Out-Null; Shot "140-fresh-text"
Tap "fresh:note" 2
WaitLog 'fresh tap text note' 4 | Out-Null; Start-Sleep 1; $script:shotH = 140; Shot "140b-fresh-note"; $script:shotH = 720
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
& $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object System.Drawing.Bitmap 720, 150; `$g = [System.Drawing.Graphics]::FromImage(`$b); `$g.Clear([System.Drawing.Color]::White); `$g.DrawString('Settings Downloads 2026', (New-Object System.Drawing.Font('Segoe UI', 28)), [System.Drawing.Brushes]::Black, 24, 44); [System.Windows.Forms.Clipboard]::SetImage(`$b)"
WaitLog 'drop img\S+ text letters' 12 | Out-Null
Tap "open" 3
WaitLog 'open how=click page=fresh why=image' 4 | Out-Null; Shot "141-fresh-image"
Tap "collapse" 2
# Созвон: программа «Lobby» держит микрофон (такую же запись в реестре делает Windows) — капсула маленькая, сообщения ждут.
$lobby = Start-Process "$apps\Lobby.exe" -PassThru -WindowStyle Minimized
$mk = "HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged\$("$apps\Lobby.exe" -replace '\\', '#')"
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
LogMark
New-Item $mk -Force | Out-Null
New-ItemProperty $mk -Name LastUsedTimeStart -Value ([DateTime]::Now.ToFileTime()) -PropertyType QWord -Force | Out-Null
New-ItemProperty $mk -Name LastUsedTimeStop -Value ([long]0) -PropertyType QWord -Force | Out-Null
WaitLog 'scene call start app=Lobby' 15 | Out-Null
Start-Sleep 1; $script:shotH = 140; Shot "142-call"
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 2>&1 | Out-File -Append shots\info.txt
WaitLog 'msg held why=call' 15 | Out-Null; Start-Sleep 1; Shot "142b-call-held"; $script:shotH = 720
Tap "open" 3; Shot "143-call-card"; Tap "collapse" 2
LogMark
Set-ItemProperty $mk -Name LastUsedTimeStop -Value ([DateTime]::Now.ToFileTime()) -Type QWord
WaitLog 'scene call end' 10 | Out-Null
WaitLog 'msg summary why=call' 4 | Out-Null
Start-Sleep 1; $script:shotH = 140; Shot "144-call-end"; $script:shotH = 720
Remove-Item $mk -Force -ErrorAction SilentlyContinue
Stop-Process -Id $lobby.Id -Force -ErrorAction SilentlyContinue
# Игра: «игра» (powershell.exe) на весь экран — Saar закрывает SaarTray и Edge, а SaarAsk спрашивает про сохранение и остаётся;
# высокая производительность (в проверке — только журнал), сообщения ждут; закрыл игру — вернуть одной кнопкой,
# Edge — с теми же двумя окнами и вкладками.
$procs = { "ask=$(@(Get-Process SaarAsk -ErrorAction SilentlyContinue).Count) tray=$(@(Get-Process SaarTray -ErrorAction SilentlyContinue).Count) edge=$([M]::Titles('msedge'))" }
foreach ($t in 'one', 'two', 'three') { "<!doctype html><title>Saar tab $t</title><h1>$t</h1>" | Out-File -Encoding utf8 "$apps\$t.html" }
$tabs = "file:///" + ($apps -replace '\\', '/')
Start-Process $edge -ArgumentList "--no-first-run", "$tabs/one.html", "$tabs/two.html"; Start-Sleep 7
Start-Process $edge -ArgumentList "--new-window", "$tabs/three.html"; Start-Sleep 3
Start-Process "$apps\SaarAsk.exe"; Start-Process "$apps\SaarTray.exe"; Start-Sleep 2
"scene game apps before: $(& $procs)" | Out-File -Append -Encoding utf8 shots\info.txt
LogMark
$gp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$src\gameform.ps1"
Start-Sleep 4
[M]::SetCursorPos(500, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 2
for ($i = 0; $i -lt 8; $i++) { [M]::SetCursorPos(400 + $i * 15, 620) | Out-Null; Start-Sleep -Milliseconds 150 }
WaitLog 'scene game start exe=powershell.exe' 15 | Out-Null
WaitLog 'scene game closed' 30 | Out-Null      # SaarAsk спрашивает — Saar ждёт ответа 20 с
"scene game apps in game: $(& $procs)" | Out-File -Append -Encoding utf8 shots\info.txt
ShotTop "145-scene-game"; Full "145b-scene-game-screen"
& $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 2>&1 | Out-File -Append shots\info.txt
WaitLog 'msg held why=game' 15 | Out-Null
LogMark
Stop-Process -Id $gp.Id -Force -ErrorAction SilentlyContinue
WaitLog 'scene game end why=exit' 15 | Out-Null
WaitLog 'drop game acts=back' 4 | Out-Null
Start-Sleep 1; $script:shotH = 140; Shot "146-game-over"; $script:shotH = 720
Tap "open" 3; Shot "147-game-over-card"
TapFirst "game-back:" 3
WaitLog 'apps_back .*true' 6 | Out-Null; Start-Sleep 7
"scene game apps back: $(& $procs)" | Out-File -Append -Encoding utf8 shots\info.txt
Full "148-game-apps-back"
Stop-Process -Name SaarAsk, SaarTray, msedge -Force -ErrorAction SilentlyContinue
$log = @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $scMark)
"scenes: $(($log | Where-Object { $_ -match 'ui: (scene |msg (held|summary|hold)|hint |open how|fresh tap|quick focus|drop game)|^close_apps|^apps_back|^power_|^quiet ' } | Select-Object -Last 80) -join ' | ')" | Out-File -Append -Encoding utf8 shots\info.txt
"alive20=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_SCENE_TEST
# --- Часть 21: раздачи игр и новогодний островок (0.32) ---
. "$PSScriptRoot\smoke-ny.ps1"
# --- Часть 22: телефон и ПК (0.33) ---
. "$PSScriptRoot\smoke-phone.ps1"
# --- Часть 23: пометки на снимках и закреплённые снимки (0.34) ---
. "$PSScriptRoot\smoke-mark.ps1"
# --- Часть 25: живой перевод (0.36) ---
. "$PSScriptRoot\smoke-live.ps1"
$script:shotH = 420
. "$PSScriptRoot\smoke-update.ps1"
