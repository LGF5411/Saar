// Программы для проверки сценариев: SaarAsk при закрытии спрашивает про сохранение, остальные (SaarTray, Lobby) прячутся в трей.
// Собирается на машине проверки; что делать, программа понимает по имени своего файла.
using System;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Windows.Forms;

static class CloseApps {
  [STAThread]
  static void Main() {
    string name = Path.GetFileNameWithoutExtension(Assembly.GetExecutingAssembly().Location);
    bool ask = name == "SaarAsk";
    Application.EnableVisualStyles();
    Form form = new Form();
    form.Text = ask ? "Draft - SaarAsk" : name;
    form.StartPosition = FormStartPosition.Manual;
    form.Location = new Point(ask ? 60 : 460, 380);
    form.Size = new Size(360, 200);
    Label label = new Label();
    label.Text = ask ? "unsaved text" : "lives in the tray";
    label.Dock = DockStyle.Fill;
    form.Controls.Add(label);
    form.FormClosing += delegate(object sender, FormClosingEventArgs e) {
      if (ask) e.Cancel = MessageBox.Show(form, "Save changes?", name, MessageBoxButtons.YesNoCancel) == DialogResult.Cancel;
      else { e.Cancel = true; form.Hide(); }
    };
    Application.Run(form);
  }
}
