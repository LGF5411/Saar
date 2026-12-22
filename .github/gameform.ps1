# A fake full-screen game for the checks: DirectX 11 frames on the WARP software adapter (no GPU on the build machine).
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
