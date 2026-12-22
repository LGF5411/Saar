// «Созвон» для проверки (часть 24): открывает поток связи, как Discord или Zoom, — Windows видит разговор и глушит остальное.
// С любым словом в строке запуска — говорит, насколько громко сейчас на выходе звуковой карты (0–1), после всех приглушений.
using System;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Threading;

[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
class DeviceEnumerator { }

[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IDevices
{
    void EnumAudioEndpoints(int flow, int states, out IntPtr list);
    void GetDefaultAudioEndpoint(int flow, int role, out IDevice device);
}

[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IDevice
{
    void Activate(ref Guid iid, int context, IntPtr settings, [MarshalAs(UnmanagedType.IUnknown)] out object made);
}

[StructLayout(LayoutKind.Sequential)]
struct ClientProperties { public int Size, Offload, Category, Options; }

[ComImport, Guid("726778CD-F60A-4EDA-82DE-E47610CD78AA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IClient
{
    void Initialize(int share, int flags, long buffer, long period, IntPtr format, IntPtr session);
    void GetBufferSize(out int frames);
    void GetStreamLatency(out long latency);
    void GetCurrentPadding(out int frames);
    [PreserveSig] int IsFormatSupported(int share, IntPtr format, out IntPtr closest);
    void GetMixFormat(out IntPtr format);
    void GetDevicePeriod(out long usual, out long least);
    void Start();
    void Stop();
    void Reset();
    void SetEventHandle(IntPtr handle);
    void GetService(ref Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object made);
    void IsOffloadCapable(int category, out int capable);
    void SetClientProperties(ref ClientProperties properties);
}

[ComImport, Guid("F294ACFC-3146-4483-A7BF-ADDCA7C260E2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IRender
{
    void GetBuffer(int frames, out IntPtr data);
    void ReleaseBuffer(int frames, int flags);
}

[ComImport, Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMeter { void GetPeakValue(out float peak); }

static class Call
{
    const int Render = 0, Usual = 0, Communications = 2, AnyContext = 23, CategoryCommunications = 3, Silent = 2;

    static object Open(int role, Guid iid)
    {
        IDevice device; object made;
        ((IDevices)new DeviceEnumerator()).GetDefaultAudioEndpoint(Render, role, out device);
        device.Activate(ref iid, AnyContext, IntPtr.Zero, out made);
        return made;
    }

    [MTAThread]
    static void Main(string[] args)
    {
        if (args.Length > 0)
        {
            var meter = (IMeter)Open(Usual, typeof(IMeter).GUID);
            float top = 0, now;
            for (int i = 0; i < 40; i++) { meter.GetPeakValue(out now); top = Math.Max(top, now); Thread.Sleep(20); }
            Console.WriteLine(top.ToString("0.000", CultureInfo.InvariantCulture));
            return;
        }
        var client = (IClient)Open(Communications, typeof(IClient).GUID);
        var properties = new ClientProperties { Size = 16, Category = CategoryCommunications };
        client.SetClientProperties(ref properties);
        IntPtr format; client.GetMixFormat(out format);
        client.Initialize(0, 0, 10000000, 0, format, IntPtr.Zero);
        int size, waiting; client.GetBufferSize(out size);
        object made; Guid iid = typeof(IRender).GUID; client.GetService(ref iid, out made);
        var render = (IRender)made;
        IntPtr data;
        render.GetBuffer(size, out data); render.ReleaseBuffer(size, Silent);
        client.Start();
        for (;;)      // собеседник молчит, но разговор идёт
        {
            Thread.Sleep(200);
            client.GetCurrentPadding(out waiting);
            if (size > waiting) { render.GetBuffer(size - waiting, out data); render.ReleaseBuffer(size - waiting, Silent); }
        }
    }
}
