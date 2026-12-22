# Части 8–10: полка, картинки в буфере, списки и диски.
# Запускается из smoke.ps1: одна (smoke=shelf) или внутри полной проверки; Shot, Tap, WaitLog, [M] — оттуда.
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
Remove-Item "$env:TEMP\saar-drop.txt" -ErrorAction SilentlyContinue
$fp = Start-Process $ps5 -PassThru -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$PSScriptRoot\dropform.ps1"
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
"alive10=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
