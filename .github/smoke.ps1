# Проверочный запуск на сборочной машине: открыть Saar, понажимать мышью, снять экран.
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class M {
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[M]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force shots | Out-Null
$env:SAAR_SELFTEST = "$PWD\shots\selftest.log"
$env:SAAR_DEMO = "1"
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$cx = [int]($b.Width / 2)
"screen $($b.Width)x$($b.Height)" | Out-File shots\info.txt

function Shot($name) {
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
  $w = [Math]::Min(640, $b.Width); $h = [Math]::Min(420, $b.Height)
  $crop = $bmp.Clone((New-Object System.Drawing.Rectangle ([int](($b.Width - $w) / 2)), 0, $w, $h), $bmp.PixelFormat)
  $crop.Save("$PWD\shots\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose(); $crop.Dispose()
}
function Click { [M]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80; [M]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Wheel($d) { [M]::mouse_event(0x0800, 0, 0, $d, [UIntPtr]::Zero) }

Start-Process notepad -WindowStyle Maximized
Start-Sleep 4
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
Get-Content shots\selftest.log -ErrorAction SilentlyContinue
