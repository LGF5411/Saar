# Часть 23 проверки (0.34): пометки на снимках и снимки, закреплённые поверх окон.
# Снимаем окошко с «паролем», размываем пароль, рисуем и подписываем; готовую картинку читает распознавание Windows.
# Запускается из smoke.ps1: внутри полной проверки или одна (ручной запуск с smoke=mark); Shot, Tap, Full, [M] — оттуда.
"--- mark ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
Add-Type @"
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public class Front {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool OpenClipboard(IntPtr h);
  [DllImport("user32.dll")] static extern bool CloseClipboard();
  [DllImport("user32.dll")] static extern bool EmptyClipboard();
  [DllImport("user32.dll")] static extern IntPtr SetClipboardData(uint format, IntPtr mem);
  [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint flags, UIntPtr size);
  [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr mem);
  [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr mem);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string cls, string name, uint style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr p);
  [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr h);
  static volatile bool held;
  // Держать буфер обмена, как это делают другие программы: открыли своим окном — и никто больше ни прочитать, ни положить не может
  // (без окна не годится: двух «ничьих» Windows пускает в буфер вместе). С текстом — сначала скопировать его и тут же занять буфер.
  public static bool Hold(string text) {
    held = true;
    var ready = new System.Threading.ManualResetEvent(false);
    new System.Threading.Thread(() => {
      var own = CreateWindowExW(0, "STATIC", "holder", 0, 0, 0, 0, 0, new IntPtr(-3), IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
      Take(own);
      if (text != null) {
        var mem = GlobalAlloc(0x42, new UIntPtr((uint)(text.Length + 1) * 2));
        Marshal.Copy(text.ToCharArray(), 0, GlobalLock(mem), text.Length); GlobalUnlock(mem);
        EmptyClipboard(); SetClipboardData(13, mem); CloseClipboard(); Take(own);
      }
      ready.Set();
      for (int i = 0; held && i < 1500; i++) System.Threading.Thread.Sleep(10);
      CloseClipboard(); DestroyWindow(own);
    }).Start();
    return ready.WaitOne(4000);
  }
  static void Take(IntPtr own) { for (int i = 0; i < 300 && !OpenClipboard(own); i++) System.Threading.Thread.Sleep(5); }
  public static void Let() { held = false; }
  public static string Name() { uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid); try { return Process.GetProcessById((int)pid).ProcessName; } catch { return "?"; } }
}
"@
$script:shotH = 560
$pics = Join-Path ([Environment]::GetFolderPath('MyPictures')) 'Saar'
$box = Join-Path $env:TEMP 'saar-mark'; New-Item -ItemType Directory -Force $box | Out-Null
$ps5 = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
function Say($text) { "mark: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Read-Pic($path) { if ($path -and (Test-Path -LiteralPath $path)) { ((& $ps5 -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\ocr.ps1" $path) -join ' ').Trim() } else { 'no file' } }
function LastLog($pattern) { Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match $pattern } | Select-Object -Last 1 }
function Newest($like) { Get-ChildItem -LiteralPath $pics -Filter $like -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1 }
function PicSize($path) { if (-not $path) { return 'no file' }; $i = [System.Drawing.Image]::FromFile($path); "$($i.Width)x$($i.Height)"; $i.Dispose() }
# Кнопка на панели пометок: где они, окно пишет в журнал само (строка «ui: mark map»).
function Bar($key) {
  $line = LastLog 'ui: mark map '; $pt = if ($line) { ($line -replace '^ui: mark map ', '' | ConvertFrom-Json).$key }
  if (-not $pt) { Say "bar $key not found"; return }
  MoveTo $pt[0] $pt[1]; Start-Sleep -Milliseconds 500; Click; Start-Sleep -Milliseconds 500
}

# Окошко, которое «снимают»: логин можно показать, пароль — нельзя.
@'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.TopMost = $true; $f.ShowInTaskbar = $false
$f.Location = New-Object System.Drawing.Point(150, 150); $f.Size = New-Object System.Drawing.Size(640, 320); $f.BackColor = [System.Drawing.Color]::White
$y = 24
foreach ($t in 'Account settings', 'Login: winter forest', 'Password: ORANGE TIGER', 'Press the blue button') {
  $l = New-Object System.Windows.Forms.Label; $l.Text = $t; $l.AutoSize = $true; $l.Font = New-Object System.Drawing.Font('Segoe UI', 18)
  $l.Location = New-Object System.Drawing.Point(26, $y); $f.Controls.Add($l); $y += 62
}
$b = New-Object System.Windows.Forms.Panel; $b.BackColor = [System.Drawing.Color]::RoyalBlue; $b.Location = New-Object System.Drawing.Point(430, 206); $b.Size = New-Object System.Drawing.Size(160, 46); $f.Controls.Add($b)
[System.Windows.Forms.Application]::Run($f)
'@ | Out-File -Encoding utf8 "$box\form.ps1"
$form = Start-Process $ps5 -PassThru -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', "$box\form.ps1"

[M]::SetCursorPos(200, 700) | Out-Null
if (-not (Test-Path shots\selftest.log)) { New-Item shots\selftest.log -ItemType File | Out-Null }
LogMark; $mkMark = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 13
[M]::SetCursorPos(60, 700) | Out-Null; Click; Start-Sleep 1      # работаем в Блокноте: сюда должен вернуться фокус
Say "in front before: $([Front]::Name())"

# --- Снимок области: рядом с островком «Пометить» ---
# Окошко — тоже «поверх всех» и открылось позже Saar: раскрытая карточка должна лечь на него, а не под него.
Tap "open" 3; Tap "page:screen" 3; Full "199-mark-card"; LogMark; Tap "snip:area" 4
Pull 152 152 788 468
WaitLog 'drop img\S+ (acts|more)=' 12 | Out-Null; Start-Sleep 2; Hover "drop:mark"; Full "200-mark-drop"
$plain = Newest 'Saar *.png'
Say "plain shot: $(PicSize $plain.FullName) reads: $(Read-Pic $plain.FullName)"
Hover "drop:mark"
LogMark; if (Pos "drop:mark") { Tap "drop:mark" 1 } else { Tap "open" 3; TapFirst "cimg-mark:" 1 }      # капля уже ушла: распознавание на этой машине долгое
WaitLog 'ui: mark open' 15 | Out-Null; Start-Sleep 1; [M]::SetCursorPos(60, 700) | Out-Null; Start-Sleep 1; Full "201-mark-open"
Say "in front while marking: $([Front]::Name())"

# --- Рисуем: размыть пароль, рамка, стрелка, номер, подпись ---
Bar "blur"; Pull 292 298 520 340
Bar "box"; Pull 168 230 440 280
Keys "1" 1; Pull 700 250 660 345
Bar "num"; MoveTo 560 378; Start-Sleep -Milliseconds 300; Click; Start-Sleep 1
Bar "text"; Bar "#ffd60a"; MoveTo 500 200; Start-Sleep -Milliseconds 300; Click; Start-Sleep 1
Keys "look here" 1; Full "202-mark-typing"
Keys "{ENTER}" 1; [M]::SetCursorPos(60, 700) | Out-Null; Start-Sleep 1; Full "203-mark-drawn"
LogMark; Keys "{ENTER}" 1
WaitLog 'mark done' 10 | Out-Null; WaitLog 'drop img\S+ acts=pin' 8 | Out-Null; Start-Sleep 1; Hover "drop:pin"; Full "204-mark-done"
$done = Newest '*с пометками.png'
Say "marked shot: $(PicSize $done.FullName) reads: $(Read-Pic $done.FullName)"
$clip = "$box\clip.png"; & $ps5 -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$i = [System.Windows.Forms.Clipboard]::GetImage(); if (`$i) { `$i.Save('$clip', [System.Drawing.Imaging.ImageFormat]::Png) }"
Say "clipboard picture: $(if (Test-Path $clip) { PicSize $clip } else { 'none' })"
Say "in front after: $([Front]::Name())"

# --- Закрепить: поверх окон, фокус не отбирает; тянется, колесо меняет размер ---
LogMark; if (Pos "drop:pin") { Tap "drop:pin" 1 } else { Tap "open" 3; Tap "page:screen" 3; TapFirst "cimg-pin:" 1 }
WaitLog 'pin-1 shown' 12 | Out-Null; Stop-Process -Id $form.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 3
Say "in front with a pin: $([Front]::Name())"
[M]::SetCursorPos(60, 700) | Out-Null; Start-Sleep 1; Full "205-pin"
Pull 300 420 480 560; Start-Sleep 1; Wheel -120; Start-Sleep 1; Wheel -120; Start-Sleep 1; Full "206-pin-moved"
Say "pin: $(LastLog 'pin-1 shown') -> $(LastLog 'pin-1 zoom')"

# --- Строка «mark»: выделил — сразу рисуешь; P закрепляет на том же месте ---
[M]::SetCursorPos(60, 700) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
AltSpace; Start-Sleep 3; Keys "mark" 1; Shot "207-mark-quick"; LogMark; Keys "{ENTER}" 4
$held = [Front]::Hold($null); Pull 40 60 340 220      # буфер занят, когда Saar кладёт в него снимок: должен дождаться, пока отпустят
$waits = WaitLog 'clip own waits' 8 100; [Front]::Let()
WaitLog 'ui: mark open' 15 | Out-Null; Start-Sleep 1
Say "busy while copying: held=$held waits=$waits | $(LastLog '^clip own ok') | $(LastLog 'snip done')"
Keys "1" 1; Pull 80 180 200 110; Keys "p" 1
WaitLog 'pin-2 shown' 12 | Out-Null; Start-Sleep 2; [M]::SetCursorPos(60, 700) | Out-Null; Start-Sleep 1; Full "208-pin-in-place"
Say "second pin: $(LastLog 'pin-2 new') | $(LastLog 'pin-2 shown')"

# --- Весь экран: панель ложится на край; первый Esc с пометкой предупреждает, второй закрывает ---
Tap "open" 3; Tap "page:screen" 3; Shot "209-pins-row"
Tap "pins-close" 2; Say "pins closed: $(LastLog 'pins closed')"
LogMark; Tap "snip:full" 1; WaitLog 'drop img\S+ (acts|more)=' 14 | Out-Null; Start-Sleep 1; Hover "drop:mark"
if (Pos "drop:mark") { Tap "drop:mark" 1 } else { Tap "open" 3; TapFirst "cimg-mark:" 1 }
WaitLog 'ui: mark open' 15 | Out-Null; Start-Sleep 1
Keys "2" 1; Pull 200 300 500 500; Keys "{ESC}" 1; Full "210-mark-full"
LogMark; Keys "{ESC}" 1; Say "second Esc closes: $(WaitLog 'mark cancel' 5)"
Start-Sleep 1; Say "in front at the end: $([Front]::Name())"

# --- Чужое копирование, когда буфер тут же занял кто-то ещё: заметить на следующем круге, а не пропустить ---
LogMark; $held = [Front]::Hold('Busy clipboard, still here'); $waits = WaitLog '^clip busy' 5; [Front]::Let()
Say "busy while reading: held=$held waits=$waits read=$(WaitLog 'clip len=26 own=false' 6) | $(LastLog '^clip busy')"

$log = @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $mkMark)
Say "log: $(($log | Where-Object { $_ -match '^(mark |pin-|pins |snip done)|ui: (mark (open|add|done|pin|cancel|failed)|drop img|clip-image)' } | Select-Object -Last 70) -join ' | ')"
Say "alive23=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Stop-Process -Id $form.Id -Force -ErrorAction SilentlyContinue
