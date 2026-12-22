using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;

static class Desktop
{
    [DllImport("user32")] public static extern bool SetProcessDPIAware();
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32")] public static extern bool RegisterHotKey(IntPtr window, int id, uint modifiers, int key);
    [DllImport("user32")] static extern void mouse_event(int flags, int x, int y, int data, int extra);
    [StructLayout(LayoutKind.Sequential)]
    struct Input
    {
        public int type;
        public ushort vk, scan;
        public int flags, time;
        public IntPtr extra;
        public long padding;
    }
    [DllImport("user32")] static extern uint SendInput(uint count, Input[] events, int size);
    public static void Type(string text)
    {
        foreach (char c in text)
        {
            var pair = new Input[] { new Input { type = 1, scan = c, flags = 4 }, new Input { type = 1, scan = c, flags = 6 } };
            if (SendInput(2, pair, Marshal.SizeOf(typeof(Input))) != 2) throw new Exception("Typing blocked");
        }
    }
    public static Rectangle ScreenArea { get { return Screen.PrimaryScreen.Bounds; } }
    public static Point Position(Step s)
    {
        var r = ScreenArea;
        return new Point(s.x * (r.Width - 1) / 1000, s.y * (r.Height - 1) / 1000);
    }
    public static void Run(Step s, bool locate)
    {
        s.Check();
        if (locate && s.Pointer) Cursor.Position = Position(s);
        switch (s.action)
        {
            case "double": mouse_event(6, 0, 0, 0, 0); goto case "click";
            case "click": mouse_event(6, 0, 0, 0, 0); break;
            case "right": mouse_event(24, 0, 0, 0, 0); break;
            case "up": case "down": mouse_event(2048, 0, 0, s.action == "up" ? 480 : -480, 0); break;
            case "key": SendKeys.SendWait(Commands.Keys[s.value]); break;
            case "type": Type(s.value); break;
        }
    }
    public static string Capture()
    {
        var area = ScreenArea;
        int width = Math.Min(1440, area.Width);
        using (var full = new Bitmap(area.Width, area.Height))
        using (var g = Graphics.FromImage(full))
        using (var stream = new MemoryStream())
        {
            g.CopyFromScreen(area.Location, Point.Empty, area.Size);
            using (var small = new Bitmap(full, width, width * area.Height / area.Width)) small.Save(stream, ImageFormat.Jpeg);
            return Convert.ToBase64String(stream.ToArray());
        }
    }
}

class Grid : Form
{
    protected override bool ShowWithoutActivation { get { return true; } }
    protected override CreateParams CreateParams
    {
        get
        {
            var p = base.CreateParams; p.ExStyle |= 0x08000020; return p;
        }
    }
    public Grid()
    {
        FormBorderStyle = FormBorderStyle.None;
        StartPosition = FormStartPosition.Manual;
        ShowInTaskbar = false; TopMost = true; BackColor = Color.MidnightBlue; Opacity = .55;
    }
    public static Rectangle Cell(Rectangle r, int number)
    {
        int col = (number - 1) % 3, row = (number - 1) / 3;
        return Rectangle.FromLTRB(r.X + r.Width * col / 3, r.Y + r.Height * row / 3,
            r.X + r.Width * (col + 1) / 3, r.Y + r.Height * (row + 1) / 3);
    }
    protected override void OnPaint(PaintEventArgs e)
    {
        using (var font = new Font("Segoe UI", Math.Min(32, Math.Max(7, Height / 7)), FontStyle.Bold))
            for (int i = 1; i <= 9; i++)
            {
                var r = Cell(ClientRectangle, i);
                e.Graphics.DrawRectangle(Pens.Aquamarine, r);
                TextRenderer.DrawText(e.Graphics, i.ToString(), font, r, Color.White, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
            }
    }
}
