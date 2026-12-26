// Offline. The guide is a build resource with no script or network requests.
using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;
using System.Reflection;
using System.Text;

namespace DeadSpaceBootstrap
{
    internal sealed partial class LauncherForm
    {
        private const string GuideVersion = "R8.5";
        private void GraphicsGuide(bool automatic)
        {
            string stamp = Path.Combine(Path.GetDirectoryName(iniPath), "graphics-guide.seen");
            if (automatic && Environment.GetEnvironmentVariable("TOUCHHLE_DS_TEST_LAUNCH") == "1") return;
            try
            {
                if (automatic && File.Exists(stamp) && File.ReadAllText(stamp).Trim() == GuideVersion) return;
                bool en = DeadSpaceUi.UiLanguage.English;
                string html;
                using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("Restored.Graphics.html"))
                using (var reader = new StreamReader(stream, Encoding.UTF8))
                    html = reader.ReadToEnd();
                if (!en) html = html.Replace("lang=\"en\"", "lang=\"zh\"");
                using (var page = new Form())
                using (var close = new Button())
                using (var browser = new WebBrowser())
                {
                    page.Text = en ? "Check your graphics settings" : "请关注画面设置";
                    page.BackColor = Color.FromArgb(7,18,28);
                    page.StartPosition = FormStartPosition.CenterParent;
                    var area = Screen.FromControl(this).WorkingArea;
                    page.Size = new Size(Math.Min(960,area.Width-12),Math.Min(810,area.Height-12));
                    page.MinimizeBox = false;
                    page.ShowInTaskbar = false;
                    close.Text = en ? "Close" : "关闭";
                    close.ForeColor = Color.FromArgb(7,18,28);
                    close.BackColor = Color.FromArgb(139,236,228);
                    close.FlatStyle = FlatStyle.Flat;
                    close.DialogResult = DialogResult.OK;
                    close.Dock = DockStyle.Bottom;
                    close.Height = 40;
                    page.CancelButton = close;
                    browser.Dock = DockStyle.Fill;
                    browser.AllowWebBrowserDrop = false;
                    browser.IsWebBrowserContextMenuEnabled = false;
                    browser.NewWindow += delegate(object sender, System.ComponentModel.CancelEventArgs e) {e.Cancel=true;};
                    browser.Navigating += delegate(object sender, WebBrowserNavigatingEventArgs e) {
                        if (e.Url != null && e.Url.Scheme != "about") e.Cancel = true;
                    };
                    page.Controls.Add(browser);
                    page.Controls.Add(close);
                    bool rendered = false;
                    browser.DocumentCompleted += delegate {
                        rendered = browser.Document != null && browser.Document.GetElementById("render") != null
                            && browser.Document.GetElementById("guide-end") != null;
                    };
                    browser.DocumentText = html;
                    page.ShowDialog(this);
                    if (rendered) {
                        Directory.CreateDirectory(Path.GetDirectoryName(stamp));
                        File.WriteAllText(stamp, GuideVersion);
                    }
                }
            }
            catch (Exception error) {
                status.Text = DeadSpaceUi.UiLanguage.English ? "Graphics guide unavailable. " + error.Message : "画质说明暂不可用。" + error.Message;
            }
        }
    }
}
