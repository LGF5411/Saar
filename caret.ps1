Add-Type -AssemblyName System.Windows.Forms, Accessibility
Add-Type -ReferencedAssemblies Accessibility -TypeDefinition @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class C {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct GTI { public int cb; public int flags; public IntPtr active, focus, capture, menu, move, caret; public RECT rc; }
  [StructLayout(LayoutKind.Sequential)] public struct KI { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] public struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI ki; }
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint tid, ref GTI g);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("oleacc.dll")] static extern int AccessibleObjectFromWindow(IntPtr h, uint id, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out object o);
  [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] p, int cb);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  static string Class(IntPtr h) { var s = new StringBuilder(100); GetClassName(h, s, 100); return s.ToString(); }
  public static string Title() { var s = new StringBuilder(400); GetWindowText(GetForegroundWindow(), s, 400); return s.ToString(); }
  public static string Look() {
    var top = GetForegroundWindow(); var g = new GTI(); g.cb = Marshal.SizeOf(typeof(GTI));
    bool ok = GetGUIThreadInfo(GetWindowThreadProcessId(top, IntPtr.Zero), ref g);
    string gui = g.caret == IntPtr.Zero ? "-" : string.Format("{0},{1} {2}x{3} in {4}", g.rc.l, g.rc.t, g.rc.r - g.rc.l, g.rc.b - g.rc.t, Class(g.caret));
    var watch = Stopwatch.StartNew(); string msaa = "-";
    var h = g.focus == IntPtr.Zero ? top : g.focus; object o; var iid = new Guid("618736e0-3c3d-11cf-810c-00aa00389b71");
    int hr = AccessibleObjectFromWindow(h, 0xFFFFFFF8, ref iid, out o);
    if (hr == 0 && o is Accessibility.IAccessible) { try { int l, t, w, b; ((Accessibility.IAccessible)o).accLocation(out l, out t, out w, out b, 0); msaa = l + "," + t + " " + w + "x" + b; } catch (Exception e) { msaa = "err " + e.Message.Split('\n')[0]; } } else msaa = "hr " + hr.ToString("x");
    return string.Format("top={0} focus={1} parent={2} | gui {3} | msaa {4} ({5} ms)", Class(top), ok ? Class(g.focus) : "?", Class(GetParent(h)), gui, msaa, watch.ElapsedMilliseconds);
  }
  public static void Type(string text) {
    foreach (char c in text) { var p = new INPUT[2]; for (int i = 0; i < 2; i++) { p[i].type = 1; p[i].ki.scan = c; p[i].ki.flags = (uint)(4 | (i == 1 ? 2 : 0)); } SendInput(2, p, Marshal.SizeOf(typeof(INPUT))); }
  }
}
'@
[C]::SetProcessDPIAware() | Out-Null
function Click($x, $y) { [C]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 120; [C]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [C]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 450 }
function Case($name) { "{0,-26} before {1}" -f $name, [C]::Look(); [C]::Type('zx'); Start-Sleep -Milliseconds 300; "{0,-26} after  {1}" -f '', [C]::Look(); "{0,-26} title  {1}" -f '', [C]::Title() }
function Front($p) { for ($i = 0; $i -lt 40; $i++) { $p.Refresh(); if ($p.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 300 }; [C]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [C]::SetForegroundWindow($p.MainWindowHandle) | Out-Null; [C]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 700 }
$url = 'file:///' + ("$PWD\page.html" -replace '\\', '/')
$browsers = [ordered]@{ edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"; chrome = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"; firefox = "$env:ProgramFiles\Mozilla Firefox\firefox.exe" }
foreach ($b in $browsers.Keys) {
  "=== $b"; if (-not (Test-Path $browsers[$b])) { 'none'; continue }
  $a = if ($b -eq 'firefox') { '-no-remote', '-profile', (New-Item -ItemType Directory -Force "$env:TEMP\ff").FullName, '-new-window', $url } else { '--no-first-run', '--no-default-browser-check', "--user-data-dir=$env:TEMP\p-$b", '--window-position=20,20', '--window-size=980,680', "--app=$url" }
  Start-Process $browsers[$b] -ArgumentList $a
  $win = $null; for ($i = 0; $i -lt 60 -and -not $win; $i++) { Start-Sleep -Milliseconds 500; $win = Get-Process | Where-Object { $_.MainWindowTitle -like 'probe *' } | Select-Object -First 1 }
  if (-not $win) { 'no window'; continue }
  Start-Sleep 2; Front $win; "title $([C]::Title())"
  $at = (([C]::Title() -replace '^probe ', '') -split ' ')[0] -split ';'; $names = 'blank', 'text', 'area', 'line', 'rich', 'role', 'btn'
  Case "$b just opened"
  for ($n = 0; $n -lt $names.Count; $n++) { $x, $y = $at[$n] -split ','; Click ([int]$x) ([int]$y); Case "$b $($names[$n])" }
  $x, $y = $at[2] -split ','; Click ([int]$x) ([int]$y); Case "$b area again"; $x, $y = $at[0] -split ','; Click ([int]$x) ([int]$y); Case "$b blank after area"
  Get-Process | Where-Object { $_.ProcessName -in 'msedge', 'chrome', 'firefox' } | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1
}
'=== notepad'; $p = Start-Process notepad -PassThru; Start-Sleep 3; Front $p; Case 'notepad'; Case 'notepad again'; Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
'=== explorer'; New-Item -ItemType Directory -Force C:\probe | Out-Null; 'a', 'b', 'zebra' | ForEach-Object { Set-Content "C:\probe\$_.txt" $_ }; explorer.exe C:\probe; Start-Sleep 4; Case 'explorer list'
[System.Windows.Forms.SendKeys]::SendWait('^f'); Start-Sleep 1; Case 'explorer search'
[System.Windows.Forms.SendKeys]::SendWait('{ESC}'); [System.Windows.Forms.SendKeys]::SendWait('%d'); Start-Sleep 1; Case 'explorer address'
[System.Windows.Forms.SendKeys]::SendWait('%{F4}'); Start-Sleep 1
'=== cmd'; $p = Start-Process cmd -PassThru; Start-Sleep 3; Case 'cmd'; Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
'=== wpf'
$wpf = @'
Add-Type -AssemblyName PresentationFramework
$w = [Windows.Markup.XamlReader]::Parse('<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Title="wpf" Width="500" Height="300" Topmost="True"><StackPanel><TextBox Name="T" Height="60"/><ListBox Name="L" Height="80"><ListBoxItem>one</ListBoxItem><ListBoxItem>zoo</ListBoxItem></ListBox></StackPanel></Window>')
$w.Add_Loaded({ $w.Activate(); $w.Content.Children[[int]$env:WHICH].Focus() }); $w.ShowDialog()
'@
foreach ($which in 0, 1) { $env:WHICH = $which; $p = Start-Process powershell -PassThru -ArgumentList '-NoProfile', '-STA', '-Command', ('"' + ($wpf -replace '"', '\"') + '"'); Start-Sleep 5; Front $p; Case "wpf $(('textbox', 'listbox')[$which])"; Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
'=== settings'; Start-Process ms-settings:about; Start-Sleep 5; Case 'settings page'; [System.Windows.Forms.SendKeys]::SendWait('^f'); [System.Windows.Forms.SendKeys]::SendWait('{TAB}'); Start-Sleep 1; Case 'settings tab'
exit 0
