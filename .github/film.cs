// «Фильм» для проверки живого перевода: пёстрая движущаяся картинка и субтитры поверх неё или реплика в игре, которая печатается по буквам.
// film.exe subs|youtube|thin|yellow|chat|game|grow|black [x y w h] — пишет в film.log, когда какая реплика появилась (миллисекунды от начала суток).
// grow: пока рядом лежит файл grow.txt, окно больше, а субтитры крупнее и в другом месте — как видео, развёрнутое на весь экран.
// black: фильм с защитой — вместо кино чернота, и только субтитры поверх неё видны, с четырнадцатой секунды.
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Windows.Forms;

class Film : Form {
    static readonly string[] Lines = {
        "I never thought I would see this place again.",
        "The bridge is gone. We have to find\nanother way before the sun goes down.",
        "Who told you that?",
        "Nobody. I just figured it out myself.",
        "Listen to me carefully. If something happens,\nrun and don't look back.",
        "We're out of time!",
        "It's not what you think it is.",
        "Bring me ten wolf pelts\nand I'll make it worth your while.",
        "Have you seen my daughter? She was here this morning.",
        "Hold the line! Reinforcements are on the way.",
    };
    readonly string mode;
    readonly DateTime start = DateTime.Now;
    readonly Random dice = new Random(7);
    readonly float[] spots = new float[60];
    readonly Rectangle small;
    int said = -1;
    bool big;
    Film(string mode, Rectangle at) {
        this.mode = mode; small = at;
        Text = "Saar film test"; FormBorderStyle = FormBorderStyle.None; StartPosition = FormStartPosition.Manual; Bounds = at;
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer, true);
        for (int i = 0; i < spots.Length; i++) spots[i] = (float)dice.NextDouble();
        var tick = new Timer { Interval = 33 };
        tick.Tick += (s, e) => {
            if (mode == "grow" && big != File.Exists("grow.txt")) { big = !big; Bounds = big ? new Rectangle(0, 0, 1010, 640) : small; Log("--- window " + Width + "x" + Height); }
            Invalidate();
        };
        tick.Start();
    }
    static void Log(string text) { File.AppendAllText("film.log", (long)DateTime.Now.TimeOfDay.TotalMilliseconds + " " + text.Replace("\n", " / ") + "\r\n"); }
    protected override void OnPaint(PaintEventArgs e) {
        var g = e.Graphics; float t = (float)(DateTime.Now - start).TotalSeconds; int w = ClientSize.Width, h = ClientSize.Height;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (var sky = new LinearGradientBrush(ClientRectangle, Color.FromArgb(120, 150, 190), Color.FromArgb(70, 60, 50), 90f)) g.FillRectangle(mode == "black" ? Brushes.Black : (Brush)sky, ClientRectangle);
        for (int i = 0; i + 3 < spots.Length && mode != "black"; i += 4) {
            float x = (spots[i] * w * 1.4f + t * (20 + 60 * spots[i + 1])) % (w * 1.4f) - w * 0.2f, y = spots[i + 2] * h, r = 30 + spots[i + 3] * 120;
            using (var b = new SolidBrush(Color.FromArgb(60 + (int)(190 * spots[i]), 60 + (int)(190 * spots[i + 1]), 60 + (int)(190 * spots[i + 3])))) g.FillEllipse(b, x, y - r / 2, r * 1.6f, r);
        }
        // Реплика — 2,6 с, пауза — 0,5 с; в игре реплика ещё и печатается: 28 букв в секунду.
        float each = mode == "game" ? 5.2f : mode == "grow" ? 6.5f : 3.1f, pause = 0.5f, from = t - (mode == "black" ? 14f : 1.5f);
        if (from < 0) return;
        int n = (int)(from / each); float into = from - n * each;
        if (into > each - pause) return;
        string line = Lines[n % Lines.Length];
        if (n != said) { said = n; Log(line); }
        if (mode == "game") {
            var box = new Rectangle(w / 8, h - 170, w * 3 / 4, 140);
            using (var b = new SolidBrush(Color.FromArgb(205, 14, 12, 26))) g.FillRectangle(b, box);
            using (var p = new Pen(Color.FromArgb(180, 200, 180, 120), 2)) g.DrawRectangle(p, box);
            string typed = line.Substring(0, Math.Min(line.Length, (int)(into * 28)));
            using (var f = new Font("Georgia", 20f, FontStyle.Regular, GraphicsUnit.Point)) using (var b = new SolidBrush(Color.FromArgb(238, 226, 196))) g.DrawString(typed, f, b, new RectangleF(box.X + 24, box.Y + 20, box.Width - 48, box.Height - 40));
            return;
        }
        if (mode == "youtube") {
            // Белым по тёмной полупрозрачной плашке, каждая строка — своя.
            using (var f = new Font("Arial", 28f, FontStyle.Regular, GraphicsUnit.Pixel)) {
                string[] rows = line.Split('\n');
                for (int i = 0; i < rows.Length; i++) {
                    var size = g.MeasureString(rows[i], f); float x = (w - size.Width) / 2, y = h - 60 - (rows.Length - i) * size.Height;
                    using (var b = new SolidBrush(Color.FromArgb(191, 8, 8, 8))) g.FillRectangle(b, x - 6, y, size.Width + 12, size.Height);
                    g.DrawString(rows[i], f, Brushes.White, x, y);
                }
            }
            return;
        }
        if (mode == "thin" || mode == "chat") {
            // Белым с одной лишь тенью: старые фильмы, чат поверх игры.
            using (var f = new Font(mode == "chat" ? "Segoe UI" : "Arial", mode == "chat" ? 17f : 32f, FontStyle.Regular, GraphicsUnit.Pixel)) {
                string[] rows = line.Split('\n');
                for (int i = 0; i < rows.Length; i++) {
                    var size = g.MeasureString(rows[i], f); float x = mode == "chat" ? 40 : (w - size.Width) / 2, y = h - 50 - (rows.Length - i) * size.Height;
                    g.DrawString(rows[i], f, Brushes.Black, x + 2, y + 2); g.DrawString(rows[i], f, Brushes.White, x, y);
                }
            }
            return;
        }
        bool yellow = mode == "yellow";
        using (var path = new GraphicsPath()) using (var middle = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Far }) {
            float em = mode != "grow" ? 34f : big ? 42f : 26f, top = big ? h * 0.2f : h - 150;
            path.AddString(line, new FontFamily("Arial"), (int)FontStyle.Bold, em, new RectangleF(0, top, w, 130), middle);
            using (var edge = new Pen(Color.Black, yellow ? 4 : 6) { LineJoin = LineJoin.Round }) g.DrawPath(edge, path);
            using (var fill = new SolidBrush(yellow ? Color.FromArgb(255, 226, 50) : Color.White)) g.FillPath(fill, path);
        }
    }
    [STAThread]
    static void Main(string[] a) {
        int[] at = { 0, 0, 1000, 600 };
        for (int i = 0; i < 4 && i + 1 < a.Length; i++) at[i] = int.Parse(a[i + 1]);
        Application.Run(new Film(a.Length > 0 ? a[0] : "subs", new Rectangle(at[0], at[1], at[2], at[3])));
    }
}
