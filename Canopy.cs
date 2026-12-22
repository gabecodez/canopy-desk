using System;
using System.Drawing;
using System.Speech.Recognition;
using System.Windows.Forms;
using System.Threading;
using System.Threading.Tasks;
using System.IO;

class Canopy : Form
{
    readonly Color mint = Color.FromArgb(111, 236, 192), dark = Color.FromArgb(17, 26, 34);
    TextBox command, url, model, key, log;
    Button mic, approve;
    ComboBox mode;
    Label status;
    Grid grid = new Grid();
    SpeechRecognitionEngine ear;
    CancellationTokenSource session;
    TaskCompletionSource<bool> confirmation;
    IntPtr previous, target;
    bool listening; CheckBox continuous;
    string config = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "CanopyDesk", "settings.txt");
    T Place<T>(T c, string text, int x, int y, int w, int h) where T : Control
    {
        c.Text = text; c.Bounds = new Rectangle(x, y, w, h);
        c.ForeColor = ForeColor; c.BackColor = Color.FromArgb(34, 47, 59);
        Controls.Add(c); return c;
    }
    Label Caption(string s, int y)
    {
        var l = Place(new Label(), s, 20, y, 390, 25); l.BackColor = dark; l.ForeColor = mint; return l;
    }
    Button ActionButton(string s, int x, int y, int w, Action act)
    {
        var b = Place(new Button { FlatStyle = FlatStyle.Flat }, s, x, y, w, 39);
        b.FlatAppearance.BorderSize = 0; b.Click += (a, e) => act(); return b;
    }
    TextBox Field(string s, int y, int w = 390)
    {
        return Place(new TextBox { BorderStyle = BorderStyle.FixedSingle }, s, 20, y, w, 28);
    }
    protected override bool ShowWithoutActivation { get { return true; } }
    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 6 && m.WParam.ToInt64() != 0 && m.LParam != IntPtr.Zero) previous = m.LParam;
        if (m.Msg == 0x312)
        {
            switch (m.WParam.ToInt32())
            {
                case 8: Listen(); break;
                case 9: Approve(); break;
                case 10: Stop(); break;
            }
            return;
        }
        base.WndProc(ref m);
    }
    public Canopy()
    {
        Text = "Canopy   /   Voice control";
        Font = new Font("Segoe UI", 10);
        BackColor = dark; ForeColor = Color.WhiteSmoke;
        ClientSize = new Size(430, 640); FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false; StartPosition = FormStartPosition.CenterScreen;
        Caption("C A N O P Y     /     DESKTOP", 18);
        continuous = Place(new CheckBox(), "Keep listening", 273, 16, 137, 26); continuous.BackColor = dark;
        status = Caption("Ready   ·   F8 to speak", 51);
        status.Font = new Font("Segoe UI", 13, FontStyle.Bold);
        mic = ActionButton("F8   Listen", 20, 93, 140, Listen);
        mic.BackColor = mint; mic.ForeColor = dark;
        approve = ActionButton("F9   Approve", 168, 93, 124, Approve); approve.Enabled = false;
        ActionButton("F10   Stop", 300, 93, 110, Stop).ForeColor = Color.LightSalmon;
        command = Field("", 150, 300);
        ActionButton("Run", 328, 143, 82, () => Submit(command.Text));
        command.KeyDown += (o, e) => { if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress = true; Submit(command.Text); } };
        Caption("CONTROL MODE", 200);
        mode = Place(new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList }, "", 20, 226, 390, 30);
        mode.Items.AddRange(new[] { "Offline commands", "Local vision   /   Ollama or compatible", "BYOK   /   OpenAI or compatible" });
        Caption("API BASE URL", 270); url = Field("", 297);
        Caption("VISION MODEL", 339); model = Field("", 365);
        Caption("API KEY    ·    session only", 406); key = Field("", 432); key.UseSystemPasswordChar = true;
        log = Place(new TextBox { Multiline = true, ReadOnly = true, ScrollBars = ScrollBars.Vertical, BorderStyle = BorderStyle.None }, "", 20, 481, 390, 140);
        mode.SelectedIndexChanged += (o, e) =>
        {
            bool local = mode.SelectedIndex == 1;
            url.Enabled = model.Enabled = mode.SelectedIndex != 0; key.Enabled = mode.SelectedIndex == 2;
            url.Text = local ? "http://127.0.0.1:11434/v1" : "https://api.openai.com/v1";
            model.Text = local ? "gemma3:4b" : "gpt-4.1-mini"; key.Clear();
            if (mode.SelectedIndex == 0) { url.Clear(); model.Clear(); }
        };
        mode.SelectedIndex = 0;
        try
        {
            if (File.Exists(config))
            {
                var lines = File.ReadAllLines(config);
                if (lines.Length == 3) { mode.SelectedIndex = int.Parse(lines[0]); url.Text = lines[1]; model.Text = lines[2]; }
            }
        }
        catch { mode.SelectedIndex = 0; }
        url.TextChanged += (o, e) => key.Clear();
        Note("Focus an app and press F8. Say “show grid”, “zoom five”, “click two”, “type hello”, or “scroll down”.\r\nFor a visual task choose a model and say “assist” followed by your goal.");
        Shown += (o, e) => { for (int i = 8; i <= 10; i++) if (!Desktop.RegisterHotKey(Handle, i, 0x4000, (int)Keys.F1 + i - 1)) Note("F" + i + " unavailable. Use the button."); };
        FormClosing += (o, e) => { Stop(); if (ear != null) ear.Dispose(); grid.Dispose(); };
    }
    void Note(string text) { log.AppendText(text + "\r\n"); }
    void Stop()
    {
        continuous.Checked = false; if (session != null) session.Cancel();
        if (confirmation != null) confirmation.TrySetCanceled();
        if (listening && ear != null) ear.RecognizeAsyncCancel();
        grid.Hide(); status.Text = "Ready   ·   F8 to speak";
    }
    void Listen()
    {
        if (session != null) { Stop(); return; }
        if (listening) { Stop(); return; }
        try
        {
            if (ear == null)
            {
                ear = new SpeechRecognitionEngine(new System.Globalization.CultureInfo("en-US"));
                Commands.LoadSpeech(ear);
                ear.RecognizeCompleted += (o, e) =>
                {
                    ear.SetInputToNull(); listening = false; mic.Text = "F8   Listen"; status.Text = "Ready   ·   F8 to speak";
                    if (e.Cancelled) return;
                    if (e.Error != null) { Note(e.Error.Message); return; }
                    if (e.Result == null || e.Result.Confidence < .45) { if (continuous.Checked) BeginInvoke(new Action(Resume)); else Note("Unclear speech. Try again."); return; }
                    Submit(e.Result.Text);
                };
            }
            ear.SetInputToDefaultAudioDevice();
            ear.RecognizeAsync(RecognizeMode.Single);
            listening = true; mic.Text = "Cancel"; status.Text = "Listening …";
        }
        catch (Exception ex) { continuous.Checked = false; if (ear != null) ear.Dispose(); ear = null; Note(ex.Message); }
    }
    void Resume() { if (continuous.Checked && !listening && session == null) Listen(); }
    bool GridCommand(string s)
    {
        if (s == "show grid" || s == "grid") { grid.Bounds = Desktop.ScreenArea; grid.Show(); return true; }
        if (!grid.Visible) return false;
        if (s == "hide grid") { grid.Hide(); return true; }
        var words = s.Split(' ');
        int n = Array.IndexOf("zero one two three four five six seven eight nine".Split(' '), words[words.Length - 1]);
        if (n < 1) int.TryParse(words[words.Length - 1], out n);
        if (n < 1 || n > 9 || !(words.Length == 1 || (words.Length == 2 && (words[0] == "zoom" || words[0] == "click" || words[0] == "move"))))
        {
            Note("Choose a grid number or say hide grid."); return true;
        }
        var r = Grid.Cell(grid.Bounds, n);
        if (words[0] == "click" || words[0] == "move" || r.Width < 24 || r.Height < 24)
        {
            grid.Hide(); Cursor.Position = new Point(r.Left + r.Width / 2, r.Top + r.Height / 2);
            if (words[0] == "click") Desktop.Run(new Step { action = "click" }, false);
        }
        else { grid.Bounds = r; grid.Invalidate(); }
        return true;
    }
    async Task Review(string prompt, CancellationToken ct)
    {
        status.Text = "F9 approve   ·   F10 cancel"; Note(prompt);
        confirmation = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        approve.Enabled = true;
        try { await confirmation.Task; ct.ThrowIfCancellationRequested(); }
        finally { approve.Enabled = false; confirmation = null; }
    }
    void Approve() { if (confirmation != null) confirmation.TrySetResult(true); }
    async Task FocusTarget(CancellationToken ct)
    {
        Hide();
        if (target != IntPtr.Zero) Desktop.SetForegroundWindow(target);
        await Task.Delay(300, ct);
        if (target == IntPtr.Zero || Desktop.GetForegroundWindow() != target) throw new Exception("Focus the target app and retry with F8.");
    }
    async void Submit(string input)
    {
        if (listening || session != null || String.IsNullOrWhiteSpace(input)) return;
        string s = input.Trim().ToLowerInvariant().TrimEnd('.', '?', '!');
        if (s == "stop" || s == "cancel") { Stop(); return; }
        Note("› " + input); command.Clear();
        target = Desktop.GetForegroundWindow(); if (target == Handle) target = previous;
        session = new CancellationTokenSource(); var ct = session.Token;
        bool hidden = !Visible || WindowState == FormWindowState.Minimized;
        try
        {
            if (GridCommand(s)) { if (!s.StartsWith("click") && target != IntPtr.Zero && Desktop.GetForegroundWindow() == Handle) Desktop.SetForegroundWindow(target); return; }
            var direct = Commands.Parse(input);
            if (direct != null)
            {
                await FocusTarget(ct); Desktop.Run(direct, false); await Task.Delay(150, ct); target = Desktop.GetForegroundWindow(); Note("Executed " + direct); return;
            }
            if (mode.SelectedIndex == 0 || !s.StartsWith("assist ")) { Note("Unknown command. For vision, choose a model and start with assist."); return; }
            continuous.Checked = false; var api = new Planner { Endpoint = url.Text.Trim(), Model = model.Text.Trim(), Token = key.Text.Trim() };
            var addr = api.Address();
            if (mode.SelectedIndex == 1 && !(addr.Host == "127.0.0.1" || addr.Host == "localhost" || addr.Host == "[::1]")) throw new Exception("Local mode requires loopback");
            Directory.CreateDirectory(Path.GetDirectoryName(config));
            File.WriteAllLines(config, new[] { mode.SelectedIndex.ToString(), api.Endpoint, api.Model });
            Show(); WindowState = FormWindowState.Normal; TopMost = true;
            await Review("Share primary screen and goal with " + addr.Authority + " for up to 12 steps? F9 allows capture. Each action needs separate approval.", ct);
            string history = "";
            for (int i = 0; i < 12; i++)
            {
                await FocusTarget(ct);
                string image = Desktop.Capture();
                status.Text = "Planning step " + (i + 1) + " …"; Show(); TopMost = true;
                var step = await api.Next(input, history, image, ct);
                ct.ThrowIfCancellationRequested();
                if (step.action == "done") { Note(step.value); return; }
                if (step.Pointer) Cursor.Position = Desktop.Position(step);
                await Review("Proposed " + step, ct);
                await FocusTarget(ct);
                Desktop.Run(step, true);
                history += "\n" + step;
                await Task.Delay(850, ct);
                target = Desktop.GetForegroundWindow();
            }
            Note("Step limit reached.");
        }
        catch (OperationCanceledException) { Note(ct.IsCancellationRequested ? "Stopped." : "Request timed out."); }
        catch (Exception ex) { Note(ex.Message); }
        finally
        {
            TopMost = false; status.Text = "Ready   ·   F8 to speak";
            session.Dispose(); session = null; if (continuous.Checked) BeginInvoke(new Action(Resume));
            if (!Visible) { Show(); if (hidden) WindowState = FormWindowState.Minimized; Desktop.SetForegroundWindow(target); }
        }
    }
    [STAThread]
    static int Main(string[] args)
    {
        Desktop.SetProcessDPIAware(); Application.EnableVisualStyles();
        if (args.Length > 0 && args[0] == "--test") return Tests.Run();
        Application.Run(new Canopy()); return 0;
    }
}




