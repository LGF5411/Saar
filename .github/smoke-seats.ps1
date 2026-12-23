# Часть 27 (0.39): рабочие места. Настоящие окна: расставить, запомнить словом в строке, всё закрыть и перемешать — и тем же словом
# вернуть. Программа с заставкой, медленная, та, что после запуска переставляет себя сама, папка Проводника, развёрнутое окно, сайт.
# Запускается из smoke.ps1: внутри полной проверки или одна (smoke=seats); Shot, Tap, Keys, WaitLog, [M] — оттуда.
"--- seats ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 740
function Say($text) { "seats: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
Add-Type @"
using System; using System.Collections.Generic; using System.Text; using System.Runtime.InteropServices;
public class Seat {
  delegate bool Each(IntPtr h, IntPtr p);
  [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  static string Title(IntPtr h) { var s = new StringBuilder(200); GetWindowTextW(h, s, 200); return s.ToString().TrimStart('*'); }
  static IntPtr Find(string title) {
    var found = IntPtr.Zero;
    EnumWindows((h, p) => { if (IsWindowVisible(h) && Title(h).StartsWith(title)) found = h; return found == IntPtr.Zero; }, IntPtr.Zero);
    return found;
  }
  public static bool Open(string title) { return Find(title) != IntPtr.Zero; }
  // Где окно: «x,y wxh», «max …», «min» или «нет».
  public static string At(string title) {
    var h = Find(title); if (h == IntPtr.Zero) return "no window";
    if (IsIconic(h)) return "min";
    R r; GetWindowRect(h, out r);
    return IsZoomed(h) ? "max" : r.l + "," + r.t + " " + (r.r - r.l) + "x" + (r.b - r.t);
  }
  public static void Put(string title, int x, int y, int w, int t) { var h = Find(title); ShowWindow(h, 9); SetWindowPos(h, IntPtr.Zero, x, y, w, t, 0x40); }
  public static void Show(string title, int cmd) { ShowWindow(Find(title), cmd); }
  public static void Close(string title) { PostMessageW(Find(title), 0x10, IntPtr.Zero, IntPtr.Zero); }
  public static string Front() { return Title(GetForegroundWindow()); }
  // Кто над кем: заголовки сверху вниз, только наши.
  public static string Order(string[] names) {
    var seen = new List<string>();
    EnumWindows((h, p) => { var t = Title(h); if (IsWindowVisible(h) && !IsIconic(h)) foreach (var n in names) if (t.StartsWith(n)) seen.Add(n); return true; }, IntPtr.Zero);
    return string.Join(" > ", seen);
  }
}
"@
function WaitWindow($title, $secs = 25) { for ($i = 0; $i -lt $secs * 2 -and -not [Seat]::Open($title); $i++) { Start-Sleep -Milliseconds 500 }; [Seat]::Open($title) }
function Line($text) { [M]::SetCursorPos(200, 700) | Out-Null; LogMark; AltSpace; WaitLog 'quick open' 5 | Out-Null; Start-Sleep 1; Keys $text 2 }
$apps = "$env:TEMP\seatapps"; New-Item -ItemType Directory -Force $apps | Out-Null
& $ps5 -NoProfile -Command "Add-Type -Path .github\seatapps.cs -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly $apps\SaarBase.exe -OutputType WindowsApplication" 2>&1 | Out-File -Append shots\info.txt
foreach ($name in 'SaarHome', 'SaarSlow', 'SaarSplash', 'SaarExtra') { Copy-Item "$apps\SaarBase.exe" "$apps\$name.exe" }
$folder = "$env:TEMP\SaarFolder"; New-Item -ItemType Directory -Force $folder | Out-Null; "note" | Out-File "$folder\note.txt"
$ours = 'SaarSplash', 'SaarHome', 'SaarSlow', 'SaarFolder', 'SaarBase'

function Browsers { 'msedge', 'chrome', 'firefox' | ForEach-Object { if (Get-Process $_ -ErrorAction SilentlyContinue) { "$_ $([M]::Titles($_))" } } }

(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
StartSaar
# --- Расставить: внизу развёрнутое, над ним четыре ---
foreach ($name in 'SaarBase', 'SaarSlow', 'SaarHome', 'SaarSplash') { Start-Process "$apps\$name.exe" }
Start-Process explorer.exe $folder
foreach ($name in $ours) { if (-not (WaitWindow $name)) { Say "did not open: $name" } }
Start-Sleep 3
[Seat]::Show('SaarBase', 3); Start-Sleep 1
[Seat]::Put('SaarFolder', 20, 380, 480, 330); [Seat]::Put('SaarSlow', 560, 60, 400, 260); [Seat]::Put('SaarHome', 40, 60, 460, 300); [Seat]::Put('SaarSplash', 520, 340, 440, 350)
Start-Sleep 2
$want = @{}; foreach ($name in $ours) { $want[$name] = [Seat]::At($name) }
$wantOrder = [Seat]::Order($ours)
Say "set: $(($ours | ForEach-Object { "$_ $($want[$_])" }) -join ' | ')"
Say "set order: [$wantOrder]"
Full "290-seats-set"
# --- Страница: что открыто, схема экрана; запомнить — словом в строке ---
Tap "open" 3; Tap "page:places" 4; Shot "291-seats-page"; Tap "collapse" 2
Line "save place study"; Shot "292-seats-save"
Keys "{ENTER}" 1; Say "saved: $(WaitLog 'ui: place saved' 8) $(LastLog 'ui: place saved')"
Say "order after saving: [$([Seat]::Order($ours))]"
# --- Всё закрыть и перемешать ---
foreach ($name in 'SaarHome', 'SaarSlow', 'SaarSplash', 'SaarFolder') { [Seat]::Close($name) }
[Seat]::Put('SaarBase', 300, 200, 500, 400)
Start-Process "$apps\SaarExtra.exe"; WaitWindow 'SaarExtra' | Out-Null
[Seat]::Show('Untitled', 3); Start-Sleep 2
$mess = @{}; foreach ($name in 'SaarBase', 'SaarExtra', 'Untitled') { $mess[$name] = [Seat]::At($name) }
Full "293-seats-mess"
# --- Одно слово — и всё на местах ---
function Check($title) {
  $bad = 0
  foreach ($name in $ours) { $now = [Seat]::At($name); if ($now -ne $want[$name]) { $bad++; Say "$title DIFF $name want=$($want[$name]) now=$now" } }
  $order = [Seat]::Order($ours); if ($order -ne $wantOrder) { Say "$title ORDER want=[$wantOrder] now=[$order]" }
  Say "$title same=$($ours.Count - $bad)/$($ours.Count) order=$($order -eq $wantOrder) front=$([Seat]::Front()) others: Untitled $([Seat]::At('Untitled')), SaarExtra $([Seat]::At('SaarExtra'))"
}
Line "study"; Shot "294-seats-word"
Keys "{ENTER}" 1; Shot "295-seats-opening"
Say "word: $(WaitLog '^place done' 50) $(LastLog '^place done') | $(LastLog '^place go')"
Start-Sleep 1; $script:shotH = 140; Shot "296-seats-done"; $script:shotH = 740
Hover "drop:place-undo"; Full "297-seats-back"; Check "word"
# --- «Вернуть как было» — капля рядом с капсулой ---
LogMark; Tap "drop:place-undo" 2; Say "undo: $(WaitLog '^place back' 8) $(LastLog '^place back')"
foreach ($name in $mess.Keys) { $now = [Seat]::At($name); Say "undo $name same=$($now -eq $mess[$name]) want=$($mess[$name]) now=$now" }
Full "298-seats-undo"
# --- Второй раз: программы уже открыты — только переставить ---
Line "study"; Keys "{ENTER}" 1; Say "again: $(WaitLog '^place done' 30) $(LastLog '^place done') | $(LastLog '^place go')"; Check "again"
# --- Сайт: открывается вместе с местом один раз, второй вкладки нет ---
Tap "open" 3; Tap "page:places" 4; TapFirst "place-edit:" 2; Tap "#plsite" 1; Keys "example.com" 1; TapFirst "place-site:" 2; Shot "299-seats-site"; Tap "collapse" 2
Line "study"; Keys "{ENTER}" 1; Say "site: $(WaitLog '^place done' 40) $(LastLog '^place go') | front=$([Seat]::Front())"
Start-Sleep 4; Full "300-seats-site-open"; Say "browser: $(Browsers)"
Line "study"; Keys "{ENTER}" 1; Say "site again: $(WaitLog '^place done' 40) $(LastLog '^place go') | browser: $(Browsers) | Example $([Seat]::At('Example'))"
Check "site"
Say "alive=$(-not $p.HasExited)"
# --- «Настройки»: сколько Saar занимает без дела — меряет сам, пока его не трогают ---
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 2
$env:SAAR_DOZE_TEST = "5"; StartSaar; Remove-Item Env:SAAR_DOZE_TEST
Say "idle: $(WaitLog '^idle game=false' 45) $(LastLog '^idle game=false')"
Tap "open" 3; Tap "page:settings" 3; $script:shotH = 420; Shot "301-settings-idle"
# --- Убрать за собой ---
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Get-Process msedge, chrome, firefox, SaarBase, SaarHome, SaarSlow, SaarSplash, SaarExtra -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
[Seat]::Close('SaarFolder'); [Seat]::Show('Untitled', 3); Start-Sleep 1
