// «Программа Claude» для проверки: окно claude.exe и ярлык в «Пуске» с именем для уведомлений — как у настоящей.
// Второй запуск (так Saar открывает программу по имени) не создаёт второго окна, а показывает первое. Крестик прячет окно
// к часам, программа живёт дальше.
using System;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

static class ClaudeApp {
  const string Id = "com.squirrel.AnthropicClaude.claude";
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern int SetCurrentProcessExplicitAppUserModelID(string id);

  [ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLink { }
  [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("000214F9-0000-0000-C000-000000000046")]
  interface IShellLinkW {
    void GetPath(IntPtr file, int size, IntPtr data, uint flags); void GetIDList(out IntPtr list); void SetIDList(IntPtr list);
    void GetDescription(IntPtr text, int size); void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string text);
    void GetWorkingDirectory(IntPtr dir, int size); void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string dir);
    void GetArguments(IntPtr args, int size); void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string args);
    void GetHotkey(out short key); void SetHotkey(short key); void GetShowCmd(out int cmd); void SetShowCmd(int cmd);
    void GetIconLocation(IntPtr icon, int size, out int index); void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string icon, int index);
    void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string path, uint reserved); void Resolve(IntPtr window, uint flags);
    void SetPath([MarshalAs(UnmanagedType.LPWStr)] string file);
  }
  [StructLayout(LayoutKind.Sequential, Pack = 4)] struct Key { public Guid Set; public uint Id; }
  [StructLayout(LayoutKind.Explicit, Size = 24)] struct Value { [FieldOffset(0)] public ushort Kind; [FieldOffset(8)] public IntPtr Text; }
  [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("886d8eeb-8cf2-4446-8d02-cdba1dbdcf99")]
  interface IPropertyStore { void GetCount(out uint count); void GetAt(uint at, out Key key); void GetValue(ref Key key, out Value value); void SetValue(ref Key key, ref Value value); void Commit(); }
  [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("0000010b-0000-0000-C000-000000000046")]
  interface IPersistFile { void GetClassID(out Guid id); [PreserveSig] int IsDirty(); void Load([MarshalAs(UnmanagedType.LPWStr)] string file, uint mode); void Save([MarshalAs(UnmanagedType.LPWStr)] string file, [MarshalAs(UnmanagedType.Bool)] bool remember); }

  static void Shortcut() {
    string menu = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Claude.lnk");
    var link = (IShellLinkW)new ShellLink();
    link.SetPath(Assembly.GetExecutingAssembly().Location);
    var key = new Key { Set = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), Id = 5 };
    var value = new Value { Kind = 31, Text = Marshal.StringToCoTaskMemUni(Id) };
    var store = (IPropertyStore)link; store.SetValue(ref key, ref value); store.Commit();
    ((IPersistFile)link).Save(menu, true);
  }

  [STAThread]
  static void Main(string[] args) {
    SetCurrentProcessExplicitAppUserModelID(Id);
    bool first; var one = new Mutex(true, "SaarTestClaude", out first);
    var again = new EventWaitHandle(false, EventResetMode.AutoReset, "SaarTestClaudeShow");
    if (!first) { again.Set(); return; }
    Shortcut();
    Application.EnableVisualStyles();
    var form = new Form { Text = "Claude", StartPosition = FormStartPosition.Manual, Location = new Point(40, 300), Size = new Size(420, 260), BackColor = Color.FromArgb(38, 38, 36) };
    form.Controls.Add(new Label { Text = "Claude (test window)", ForeColor = Color.White, Dock = DockStyle.Fill, TextAlign = ContentAlignment.MiddleCenter });
    var timer = new System.Windows.Forms.Timer { Interval = 100 };
    timer.Tick += delegate { if (again.WaitOne(0)) { form.Show(); form.WindowState = FormWindowState.Normal; form.Activate(); } };
    form.FormClosing += (sender, e) => { if (e.CloseReason == CloseReason.UserClosing) { e.Cancel = true; form.Hide(); } };
    timer.Start();
    Application.Run(form);
    GC.KeepAlive(one);
  }
}
