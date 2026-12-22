// Программы для проверки рабочих мест: SaarSlow открывается через 3 секунды, SaarSplash сначала показывает заставку,
// SaarHome через полсекунды после запуска сама встаёт на своё прежнее место (так делают мессенджеры), остальные — просто окно.
// Собирается на машине проверки; что делать, программа понимает по имени своего файла.
using System;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Threading;
using System.Windows.Forms;

static class SeatApps {
  [STAThread]
  static void Main() {
    string name = Path.GetFileNameWithoutExtension(Assembly.GetExecutingAssembly().Location);
    if (name == "SaarSlow") Thread.Sleep(3000);
    if (name == "SaarSplash") {
      Form splash = Window("Loading " + name, new Rectangle(400, 260, 220, 120), Color.DarkSlateBlue);
      splash.FormBorderStyle = FormBorderStyle.None;
      After(1500, delegate { splash.Close(); });
      Application.Run(splash);
    }
    Form form = Window(name, new Rectangle(90, 90, 420, 300), Color.FromArgb(name.GetHashCode() & 0x7f7f7f | unchecked((int)0xff000000)));
    if (name == "SaarHome") form.Shown += delegate { After(500, delegate { form.Bounds = new Rectangle(120, 140, 500, 330); }); };
    Application.Run(form);
  }
  static Form Window(string title, Rectangle at, Color color) {
    Form form = new Form();
    form.Text = title;
    form.StartPosition = FormStartPosition.Manual;
    form.Bounds = at;
    form.BackColor = color;
    return form;
  }
  static void After(int ms, Action run) {
    System.Windows.Forms.Timer timer = new System.Windows.Forms.Timer();
    timer.Interval = ms;
    timer.Tick += delegate { timer.Stop(); run(); };
    timer.Start();
  }
}
