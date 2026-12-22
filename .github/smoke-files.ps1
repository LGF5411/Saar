# Части 8–14: полка, картинки в буфере, списки и диски, запись экрана, строка Alt+Пробел, перевод с экрана.
# Запускается из smoke.ps1 (smoke=files или полная проверка); Shot, Tap, WaitLog, [M] — оттуда.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
StartSaar
Tap "open" 3; Shot "42b-files-start"
# --- Часть 8: полка — файлы из буфера, копирование, «показать в папке», перетаскивание наружу и внутрь ---
"--- shelf ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Copy-Item shots\42b-files-start.png "$src\photo.png"
"Saar shelf test" | Out-File -Encoding utf8 "$src\notes.txt"
"inbound" | Out-File -Encoding utf8 "$src\inbound.txt"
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

Tap "page:shelf" 3
$t = Pos "shelf-item:0"
LogMark
if ($t) { "probe tile: $([W]::Chain($t[0], $t[1]))" | Out-File -Append shots\info.txt; DragPath @(@($t[0], $t[1]), @(60, 520, 700, "out-target")); WaitLog '^shelf drag 1 result=Ok\(1\)' 4 | Out-Null; Start-Sleep 3; Shot "44-shelf-drag-out" }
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
"alive14=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
