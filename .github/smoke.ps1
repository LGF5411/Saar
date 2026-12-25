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
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(IntPtr cls, string title);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  // Закрыть окно с таким заголовком, как крестиком.
  public static void Dismiss(string title) { var h = FindWindowW(IntPtr.Zero, title); if (h != IntPtr.Zero) PostMessageW(h, 0x10, IntPtr.Zero, IntPtr.Zero); }
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  // Вывести окно вперёд: Windows пускает туда только после ввода, хватает и пустого движения мыши.
  public static void Front(IntPtr h) { mouse_event(1, 0, 0, 0, UIntPtr.Zero); SetForegroundWindow(h); }
  // Окно с таким заголовком уже на экране.
  public static bool Shown(string title) { var h = FindWindowW(IntPtr.Zero, title); return h != IntPtr.Zero && IsWindowVisible(h); }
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

# Когда что было, в секундах от начала проверки: видно, какая часть и какое ожидание съедает время (times.txt).
$script:clock = [Diagnostics.Stopwatch]::StartNew()
function Tick($what) { "{0,5:n0}  {1}" -f $script:clock.Elapsed.TotalSeconds, $what | Out-File -Append -Encoding utf8 shots\times.txt }
$script:shotH = 420
function Shot($name) {
  Tick $name
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
  $w = [Math]::Min(880, $b.Width); $h = [Math]::Min($script:shotH, $b.Height)
  $crop = $bmp.Clone((New-Object System.Drawing.Rectangle ([int](($b.Width - $w) / 2)), 0, $w, $h), $bmp.PixelFormat)
  $crop.Save("$PWD\shots\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose(); $crop.Dispose()
}
function Click { [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80; [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
# Сборочная Windows при входе показывает своё окно про файл подкачки. «Свернуть всё» его не трогает, и печать уходила бы в него.
function NoDialog { [M]::Dismiss('System Properties') }
# Настоящее движение мыши (SetCursorPos окно, которое тянут, не замечает).
function MoveTo($x, $y) { [M]::mouse_event(0x8001, [uint32][Math]::Round($x * 65535 / ($b.Width - 1)), [uint32][Math]::Round($y * 65535 / ($b.Height - 1)), 0, [UIntPtr]::Zero) }
function Pull($x0, $y0, $x1, $y1) {
  MoveTo $x0 $y0; Start-Sleep -Milliseconds 350; [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200
  for ($i = 1; $i -le 6; $i++) { MoveTo ($x0 + ($x1 - $x0) * $i / 6) ($y0 + ($y1 - $y0) * $i / 6); Start-Sleep -Milliseconds 60 }
  Start-Sleep -Milliseconds 250; [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 400
}
# Нажать на кнопку островка по её имени: программа сама пишет в журнал, где какие кнопки (строка «ui: map»).
# 0.30: пять вкладок по делам, остальные страницы — подвкладки внутри: нет страницы в карте — сначала её вкладка.
$script:pageRoot = @{ weather = 'home'; city = 'home'; day = 'home'; ai = 'home'; add = 'home'; text = 'screen'; shelf = 'clip'; phone = 'clip'; control = 'pc'; game = 'pc'; scenes = 'pc'; ny = 'home'; free = 'game'; checkup = 'game'; play = 'game'; cs = 'game'; places = 'screen'; talk = 'note'; gist = 'note'; subs = 'screen' }
function Tap($key, $wait = 2) {
  for ($i = 0; $i -lt 6; $i++) {      # кнопка могла только что появиться: карта пишется через 0,7 с после показа
    $log = @(Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -like 'ui: map *' -or $_ -like 'ui: mode=*' })
    $line = $log | Where-Object { $_ -like 'ui: map *' } | Select-Object -Last 1
    $map = if ($line) { $line.Substring(8) | ConvertFrom-Json } else { $null }
    $pt = if ($map) { $map.$key } else { $null }
    if ($line -and $log[-1] -like 'ui: mode=*' -and $i -lt 5) { Start-Sleep -Milliseconds 300; continue }      # карточку только что открыли или свернули, а карта ещё прежняя
    if ($pt -or $key -like 'page:*' -or ($key -eq 'open' -and $map.'page:home') -or ($key -eq 'collapse' -and $map.open)) { break }
    Start-Sleep -Milliseconds 300
  }
  if (-not $line) { "tap $key : no map" | Out-File -Append shots\info.txt; return }
  if ($pt) { $pt = @(([int](($b.Width - 760) / 2) + $pt[0]), $pt[1]) }
  elseif ($key -like 'page:*' -and $script:pageRoot.ContainsKey($key.Substring(5))) {
    Tap "page:$($script:pageRoot[$key.Substring(5)])" 2
    $pt = Pos $key
  }
  # Просили открыть уже открытую карточку или свернуть свёрнутую — это не потеря, и «not found» для check.txt не пишем.
  if (-not $pt -and (($key -eq 'open' -and $map.'page:home') -or ($key -eq 'collapse' -and $map.open))) { "tap $key : already" | Out-File -Append shots\info.txt; return }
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
function Hotkey($vk, [switch]$shift) {   # Ctrl+Alt+клавиша, с -shift — Ctrl+Alt+Shift+клавиша
  $keys = @(0x11, 0x12) + $(if ($shift) { 0x10 }) + $vk
  foreach ($k in $keys) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }
  Start-Sleep -Milliseconds 80
  [array]::Reverse($keys)
  foreach ($k in $keys) { [M]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
}
function Wheel($d) { [M]::mouse_event(0x0800, 0, 0, $d, [UIntPtr]::Zero) }
# Ждать новую строку в журнале Saar (после отметки LogMark), не дольше $secs секунд.
function LastLog($pattern) { Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match $pattern } | Select-Object -Last 1 }
function LogMark { $script:mark = @(Get-Content shots\selftest.log -Encoding utf8).Count }
function WaitLog($pattern, $secs, $step = 500, [switch]$quiet) {
  for ($t = 0; $t -lt $secs * 1000; $t += $step) {
    if (@(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $script:mark | Where-Object { $_ -match $pattern }).Count) { return $true }
    Start-Sleep -Milliseconds $step
  }
  if (-not $quiet) { "wait '$pattern': not in $secs s" | Out-File -Append shots\info.txt }
  return $false
}

# «Игра» на весь экран. PowerShell на медленной машине открывает её окно и дольше 5 секунд: раньше щелчок успевал попасть
# в «Блокнот», и игра оставалась без фокуса — ждать само окно и щёлкать, пока Saar её не заметит.
function GameOn($file) {
  LogMark
  $game = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", $file
  for ($i = 0; $i -lt 90 -and -not [M]::Shown('Saar game test'); $i++) { Start-Sleep -Milliseconds 500 }
  for ($i = 0; $i -lt 3; $i++) {
    Start-Sleep 1; [M]::SetCursorPos(500, 600) | Out-Null; Start-Sleep -Milliseconds 500; Click
    if (WaitLog '^fullscreen exe=powershell' 6) { break }
  }
  return $game
}

# Нажать первую кнопку, имя которой начинается так.
function TapFirst($prefix, $wait = 2) {
  for ($i = 0; $i -lt 10; $i++) {      # карта только что открытой карточки пишется не сразу
    $line = Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -like 'ui: map *' } | Select-Object -Last 1
    $key = if ($line) { ($line.Substring(8) | ConvertFrom-Json).PSObject.Properties.Name | Where-Object { $_ -like "$prefix*" } | Select-Object -First 1 } else { $null }
    if ($key) { break }
    Start-Sleep -Milliseconds 300
  }
  if (-not $line) { "tapfirst $prefix : no map" | Out-File -Append shots\info.txt; return }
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
  Tick $name
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
  $bmp.Save("$PWD\shots\$name.png", [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}
# Страница загрузилась — у окна её заголовок. Edge на машине сборки иногда застревает на «Loading…» — тогда второй запуск.
function EdgeReady($secs) {
  for ($i = 0; $i -lt $secs; $i++) {
    if (Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like 'Saar media test*' }) { return $true }
    Start-Sleep 1
  }
  return $false
}
# Кнопки шапки оболочки: рамка 440 px по центру, верх рамки на 78 px, шапка 46 px.
function ShellBtn($n, $wait = 3) { [M]::SetCursorPos($cx + 196 - 36 * $n, 101) | Out-Null; Start-Sleep -Milliseconds 700; Click; Start-Sleep $wait }
function Drag($x0, $y0, $x1, $y1) {
  [M]::SetCursorPos($x0, $y0) | Out-Null; Start-Sleep -Milliseconds 500
  [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200
  [M]::SetCursorPos([int](($x0 + $x1) / 2), [int](($y0 + $y1) / 2)) | Out-Null; Start-Sleep -Milliseconds 200
  [M]::SetCursorPos($x1, $y1) | Out-Null; Start-Sleep -Milliseconds 300
  [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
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
function ShotTop($name, $h = 110) {   # верх экрана во всю ширину: строка стоит в углу
  Tick $name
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
function Key($vk) { [M]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [M]::keybd_event($vk, 0, 2, [UIntPtr]::Zero) }
function Chord($a, $b) {
  [M]::keybd_event($a, 0, 0, [UIntPtr]::Zero); [M]::keybd_event($b, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80
  [M]::keybd_event($b, 0, 2, [UIntPtr]::Zero); [M]::keybd_event($a, 0, 2, [UIntPtr]::Zero)
}
# Доступ к уведомлениям других программ: на Windows Server он закрыт (access=denied). Записать, что стоит в его настройках
# («Конфиденциальность → Уведомления»), и открыть, как это делает человек в «Параметрах».
function AllowToasts {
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
}
# Запустить Saar для части. На свежей машине это первый запуск за день: Saar здоровается (раз в день) — привет закрыть, чтобы не мешал.
# Ночью (23–5) Saar не здоровается — и ждать привета незачем; не ждать и там, где он уже был: часть до этой запускала Saar сама.
function Night { $h = (Get-Date).Hour; $h -ge 23 -or $h -lt 5 }
function StartSaar {
  NoDialog; [M]::SetCursorPos(200, 600) | Out-Null
  LogMark
  if (Select-String -Path shots\selftest.log -Pattern 'ui: hello shown' -Quiet) { $script:greeted = $true }
  $script:p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
  WaitLog 'ui: map' 60 | Out-Null
  # Привет ждёт погоду до 12 с (helloCheck в app.js): когда она медлит, ждать его надо дольше.
  if (-not $script:greeted -and -not (Night) -and (WaitLog 'hello shown' 25)) { $script:greeted = $true; Start-Sleep 2; Tap "open" 3; TapFirst "dismiss:" 2 }
  [M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
}

# Общее для частей: Edge с проверочной страницей, прежний PowerShell (буфер обмена и окна WinForms), папка для своих файлов.
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$page = "file:///" + ("$PWD\.github\media-test.html" -replace '\\', '/')
$ps5 = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
$src = "$env:TEMP\saar-src"; New-Item -ItemType Directory -Force $src | Out-Null
# Первый запуск Edge на свежей машине закрывает страницу своим «Добро пожаловать» — отключить его политикой.
$policy = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge'; New-Item -Path $policy -Force | Out-Null
New-ItemProperty -Path $policy -Name HideFirstRunExperience -Value 1 -PropertyType DWord -Force | Out-Null
$dl = (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self.Path

NoDialog; Start-Process notepad -WindowStyle Maximized
Start-Sleep 4
# Каждая часть — свой файл: сама запускает Saar и не ждёт ничего от других. Какая часть на какой машине — .github/plan.sh;
# на одной может идти и несколько подряд: SAAR_SMOKE=tr+line.
if (-not (Test-Path shots\selftest.log)) { New-Item shots\selftest.log -ItemType File | Out-Null }
# Первый запуск на свежей машине — до полуминуты (WebView2 ещё не в памяти): прогреть, чтобы все части начинали одинаково.
# Пример данных (SAAR_DEMO) ничего не сохраняет, и для части это по-прежнему первый запуск за день.
LogMark
$warm = Start-Process "src-tauri\target\release\saar.exe" -PassThru
$sw = [Diagnostics.Stopwatch]::StartNew()
"warm: ready=$(WaitLog 'ui: map' 90) in $([int]$sw.Elapsed.TotalSeconds) s" | Out-File -Append -Encoding utf8 shots\info.txt
Tick "warm"
Stop-Process -Id $warm.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 3
foreach ($part in $env:SAAR_SMOKE -split '\+') {
  $file = "$PSScriptRoot\smoke-$part.ps1"
  if (-not (Test-Path $file)) { "нет части $part" | Out-File -Append -Encoding utf8 shots\info.txt; continue }
  $script:shotH = 420
  $partStart = $script:clock.Elapsed.TotalSeconds; Tick "--- $part"
  . $file
  "time: $part $([int]($script:clock.Elapsed.TotalSeconds - $partStart)) s" | Out-File -Append -Encoding utf8 shots\info.txt
}
Tick "end"
Get-Content shots\info.txt
