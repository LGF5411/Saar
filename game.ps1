param([int]$rate, [int]$secs)
# A window that draws DirectX 11 frames at the given rate (0 = as fast as it can) and closes itself.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
public static class Dx {
    [StructLayout(LayoutKind.Sequential)]
    public struct ModeDesc { public uint Width, Height, RefreshNum, RefreshDen, Format, ScanlineOrdering, Scaling; }
    [StructLayout(LayoutKind.Sequential)]
    public struct SwapDesc { public ModeDesc BufferDesc; public uint SampleCount, SampleQuality, BufferUsage, BufferCount; public IntPtr OutputWindow; public int Windowed; public uint SwapEffect, Flags; }
    [DllImport("d3d11.dll")]
    static extern int D3D11CreateDeviceAndSwapChain(IntPtr adapter, int driverType, IntPtr software, uint flags, IntPtr levels, uint numLevels, uint sdk, ref SwapDesc desc, out IntPtr chain, out IntPtr device, out int level, out IntPtr context);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)]
    delegate int PresentFn(IntPtr self, uint sync, uint flags);
    public static void Run(IntPtr hwnd, int rate, int secs) {
        SwapDesc d = new SwapDesc();
        d.BufferDesc.Width = 64; d.BufferDesc.Height = 64; d.BufferDesc.Format = 28;
        d.SampleCount = 1; d.BufferUsage = 0x20; d.BufferCount = 1; d.OutputWindow = hwnd; d.Windowed = 1;
        IntPtr chain, device, context; int level;
        if (D3D11CreateDeviceAndSwapChain(IntPtr.Zero, 5, IntPtr.Zero, 0, IntPtr.Zero, 0, 7, ref d, out chain, out device, out level, out context) < 0) Environment.Exit(3);
        PresentFn present = (PresentFn)Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(Marshal.ReadIntPtr(chain), 8 * IntPtr.Size), typeof(PresentFn));
        Thread t = new Thread(delegate() {
            Stopwatch w = Stopwatch.StartNew(); long n = 0;
            while (w.Elapsed.TotalSeconds < secs) {
                present(chain, 0, 0); n++;
                while (rate > 0 && w.Elapsed.TotalSeconds * rate < n) Thread.SpinWait(50);
            }
            Environment.Exit(0);
        });
        t.IsBackground = true; t.Start();
    }
}
"@
$f = New-Object System.Windows.Forms.Form
$f.Text = 'probe'; $f.Width = 300; $f.Height = 200
$f.Add_Shown({ [Dx]::Run($f.Handle, $rate, $secs) })
[System.Windows.Forms.Application]::Run($f)
