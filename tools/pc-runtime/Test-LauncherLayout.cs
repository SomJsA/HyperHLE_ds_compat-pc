using System;
using System.Collections;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Windows.Forms;

// Compiled into a separate build-time verifier. Never show the form, create a
// game process or point the launcher at live player data.
internal static class LauncherLayoutTest
{
    const BindingFlags Instance = BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
    // Control.Visible includes ancestor visibility. The form must stay hidden.
    static readonly MethodInfo GetState = typeof(Control).GetMethod(
        "GetState", Instance, null, new Type[] { typeof(int) }, null);

    static bool OwnVisible(Control c)
    {
        return (bool)GetState.Invoke(c, new object[] { 2 }); // STATE_VISIBLE
    }

    static string Describe(Control c)
    {
        return c.GetType().Name + " " + c.Tag + " " + c.Text + " " + c.Bounds;
    }

    static void Inspect(Panel page, int index, string state)
    {
        page.PerformLayout();
        var rows = new List<Control>();
        int bottom = 0;
        foreach (Control c in page.Controls)
        {
            if (!OwnVisible(c)) continue;
            foreach (Control prior in rows)
            {
                Rectangle overlap = Rectangle.Intersect(prior.Bounds, c.Bounds);
                if (overlap.Width > 2 && overlap.Height > 2)
                    throw new Exception("Page " + index + " " + state + " overlap: "
                        + Describe(prior) + " and " + Describe(c));
            }
            rows.Add(c);
            bottom = Math.Max(bottom, c.Bottom - page.AutoScrollPosition.Y);
        }
        if (rows.Count == 0 || !page.AutoScroll)
            throw new Exception("Missing settings page " + index);
        if (index == 2 && page.AutoScrollMinSize.Height + 2 < bottom)
            throw new Exception("Movement options exceed scroll range " + bottom);
        Console.WriteLine("Page {0} {1}: {2} visible controls, bottom {3}, scroll {4}",
            index, state, rows.Count, bottom, page.AutoScrollMinSize.Height);
    }

    static void CheckFold(Panel page)
    {
        Button toggle = null;
        Panel body = null;
        foreach (Control c in page.Controls)
        {
            if (Object.Equals(c.Tag, "advanced-toggle")) toggle = c as Button;
            if (Object.Equals(c.Tag, "advanced-content")) body = c as Panel;
        }
        if (toggle == null || body == null || OwnVisible(body))
            throw new Exception("Invalid initial advanced movement state");
        foreach (bool open in new bool[] { true, false })
        {
            page.AutoScrollPosition = new Point(0, 90);
            toggle.GetType().GetMethod("OnClick", Instance).Invoke(toggle, new object[] { EventArgs.Empty });
            if (OwnVisible(body) != open) throw new Exception("Movement toggle did not take effect");
            Inspect(page, 2, open ? "expanded" : "collapsed");
        }
    }

    [STAThread]
    static int Main(string[] args)
    {
        try
        {
            Application.EnableVisualStyles();
            Environment.SetEnvironmentVariable("TOUCHHLE_UI_LANGUAGE", args[2]);
            Environment.SetEnvironmentVariable("TOUCHHLE_DS_TEST_LAUNCH", "1");
            Assembly assembly = Assembly.LoadFrom(Path.GetFullPath(args[0]));
            Type launcher = assembly.GetType("DeadSpaceBootstrap.LauncherForm", true);
            Type display = assembly.GetType("DeadSpaceBootstrap.DisplayHardware", true);
            object config = Activator.CreateInstance(display, true);
            display.GetField("Width", Instance).SetValue(config, 1920);
            display.GetField("Height", Instance).SetValue(config, 1080);
            string root = Path.Combine(Path.GetFullPath(args[1]), "layout-" + args[2] + "-" + Guid.NewGuid().ToString("N"));
            string program = Path.Combine(root, "package");
            Directory.CreateDirectory(Path.Combine(program, "Game"));
            string documents = Directory.CreateDirectory(Path.Combine(root, "documents")).FullName;
            using (Form form = (Form)Activator.CreateInstance(launcher, Instance, null,
                new object[] { program, documents, config }, null))
            {
                var pages = (IList)launcher.GetField("pages", Instance).GetValue(form);
                foreach (int index in new int[] { 1, 2, 4, 7 })
                {
                    launcher.GetMethod("SelectPage", Instance).Invoke(form, new object[] { index });
                    var page = (Panel)pages[index];
                    Inspect(page, index, "initial");
                    if (index == 2) CheckFold(page);
                }
                if (form.Visible) throw new Exception("Launcher unexpectedly visible");
            }
            return 0;
        }
        catch (Exception error)
        {
            Console.Error.WriteLine(error);
            return 1;
        }
    }
}
