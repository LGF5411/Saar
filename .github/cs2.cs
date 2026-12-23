// «CS2» для проверки (smoke-cs.ps1): окно cs2.exe на весь экран, которое сворачивается, едва из него уйдёшь, — как игра в полноэкранном
// режиме. Та же программа под именем vlc.exe — кино на весь экран: оно остаётся на месте.
using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;

static class Stand {
  [STAThread]
  static void Main() {
    bool game = Path.GetFileName(Application.ExecutablePath).ToLower() == "cs2.exe";
    var form = new Form { Text = game ? "Counter-Strike 2" : "Saar film stand-in", FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual,
      Bounds = Screen.PrimaryScreen.Bounds, BackColor = game ? Color.FromArgb(74, 84, 66) : Color.FromArgb(28, 34, 66) };
    form.Controls.Add(new Label { Text = game ? "CS2 (test window)" : "Film (test window)", ForeColor = Color.White, Font = new Font("Segoe UI", 20), Dock = DockStyle.Fill, TextAlign = ContentAlignment.MiddleCenter });
    if (game) form.Deactivate += delegate { form.WindowState = FormWindowState.Minimized; };
    Application.Run(form);
  }
}
