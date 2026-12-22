using System;
using System.IO;
using System.Drawing;
using System.Speech.Recognition;
using System.Speech.Synthesis;
using System.Windows.Forms;

static class Tests
{
    class Fake : System.Net.Http.HttpMessageHandler
    {
        protected override async System.Threading.Tasks.Task<System.Net.Http.HttpResponseMessage> SendAsync(System.Net.Http.HttpRequestMessage request, System.Threading.CancellationToken token)
        {
            Assert(request.RequestUri.AbsolutePath == "/v1/chat/completions");
            Assert(request.Headers.Authorization.ToString() == "Bearer test");
            Assert((await request.Content.ReadAsStringAsync()).Contains("data:image/jpeg;base64,AAAA"));
            return new System.Net.Http.HttpResponseMessage
            {
                Content = new System.Net.Http.StringContent(
                new System.Web.Script.Serialization.JavaScriptSerializer().Serialize(new { choices = new[] { new { message = new { content = "{\"action\":\"key\",\"value\":\"tab\"}" } } } }))
            };
        }
    }
    static void Assert(bool ok) { if (!ok) throw new Exception("Assertion failed"); }
    public static int Run()
    {
        string file = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "test.log");
        try
        {
            Assert(Commands.Parse("bold").value == "bold");
            Assert(Commands.Parse("Type Hello!").value == "Hello!");
            Assert(Commands.Parse("Press Enter.").value == "enter");
            Assert(Commands.Parse("scroll down").action == "down");
            Assert(Commands.Parse("erase everything") == null);
            Assert(Grid.Cell(new Rectangle(0, 0, 300, 300), 5) == new Rectangle(100, 100, 100, 100));
            Assert(Planner.Decode("{\"action\":\"click\",\"x\":500,\"y\":300}").y == 300);
            foreach (var invalid in new[] { "{\"action\":\"shell\"}", "{\"action\":\"click\"}", "{\"action\":\"move\",\"x\":1001,\"y\":1}", "{\"action\":\"key\",\"value\":\"%{F4}\"}" })
            {
                bool rejected = false; try { Planner.Decode(invalid); } catch { rejected = true; }
                Assert(rejected);
            }
            bool blocked = false; try { new Planner { Endpoint = "http://example.org" }.Address(); } catch { blocked = true; }
            Assert(blocked);
            var mock = new Planner { Endpoint = "http://localhost:11434/v1", Model = "test", Token = "test", Transport = new System.Net.Http.HttpClient(new Fake()) }; Assert(mock.Next("goal", "", "AAAA", System.Threading.CancellationToken.None).GetAwaiter().GetResult().value == "tab");
            using (var form = new Canopy()) { Assert(form.Controls.Count >= 12); }
            File.WriteAllText(file, "Commands, grid, model validation, endpoint and UI passed.\n");
            using (var stream = new MemoryStream())
            using (var voice = new SpeechSynthesizer())
            using (var ear = new SpeechRecognitionEngine(new System.Globalization.CultureInfo("en-US")))
            {
                voice.SetOutputToWaveStream(stream); voice.Speak("scroll down"); voice.SetOutputToNull();
                stream.Position = 0; Commands.LoadSpeech(ear); ear.SetInputToWaveStream(stream);
                var result = ear.Recognize();
                Assert(result != null);
                File.AppendAllText(file, "Synthetic speech heard " + result.Text + " " + result.Confidence);
                Assert(result.Confidence >= .45 && Commands.Parse(result.Text).action == "down");
            }
            return 0;
        }
        catch (Exception e) { File.AppendAllText(file, e.ToString()); return 1; }
    }
}



