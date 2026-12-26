using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Windows.Forms;
class PcRenderResolutionTest
{
    static BindingFlags Instance = BindingFlags.NonPublic | BindingFlags.Instance;
    static void Check(bool condition, string message) { if (!condition) throw new Exception(message); }
    static object Call(object owner, string name, params object[] args) { return owner.GetType().GetMethod(name, Instance).Invoke(owner, args); }
    static object Field(object owner, string name) { return owner.GetType().GetField(name, Instance).GetValue(owner); }
    static void CheckResolution(Form form, string mode, int scale, string output, int w, int h, int? reference, bool follow)
    {
        object[] args = { null, 0, false };
        Call(form, "ResolveResolution", args);
        Check((string)args[0] == output && (int)args[1] == scale && (bool)args[2] == follow,
            "Unexpected launch resolution for " + mode + " " + output + " " + args[1] + "x");
        object[] diagArgs = { null, 0 };
        object diag = Call(form, "RenderResolutionDiagnostic", diagArgs);
        Func<string,object> read = key => diag.GetType().GetProperty(key).GetValue(diag, null);
        Check((int)diagArgs[1] == scale && (string)diagArgs[0] == output && (string)read("mode") == mode,
            "Diagnostic mode/scale/output differs from launch");
        Check((int?)read("reference_height") == reference && (int)read("requested_internal_width") == w &&
              (int)read("requested_internal_height") == h && (bool)read("follow_output") == (follow && output != null),
              "Incorrect diagnostic display extent for " + mode + " " + output);
        string expected = w + " × " + h;
        string summary = ((Label)Field(form, "renderResolutionSummary")).Text;
        Check(summary.Contains(expected) && (output == null || summary.Contains(output.Replace("x"," × "))),
            "Resolution summary differs from launch: " + summary + ", expected " + expected);
        foreach (string name in new[] {"Native", "Smart", "Custom"})
            Check(((RadioButton)Field(form,"mode"+name)).Checked == (name.ToLowerInvariant()==mode), "Stale mode button " + name);
        Check(((ComboBox)Field(form,"scaleHack")).Enabled == (mode=="custom") &&
              ((CheckBox)Field(form,"customFollowOutput")).Enabled == (mode=="custom"), "Stale mode controls");
    }
    [STAThread] static void Main(string[] args)
    {
        try { Run(args); }
        catch(Exception error) { Console.Error.WriteLine("FAIL "+error.GetType().FullName+": "+error.Message);
            if(error.InnerException!=null)Console.Error.WriteLine("INNER "+error.InnerException.GetType().FullName+": "+error.InnerException.Message);
            Environment.ExitCode=1; }
    }
    static void Run(string[] args)
    {
        var assembly = Assembly.LoadFrom(Path.GetFullPath(args[0]));
        var calculator = assembly.GetType("DeadSpaceBootstrap.PcRenderResolution", true);
        var calc = calculator.GetMethod("ScaleForHeight", BindingFlags.NonPublic | BindingFlags.Static);
        var guestCalc = calculator.GetMethod("ScaleForGuestHeight", BindingFlags.NonPublic | BindingFlags.Static);
        int[,] cases = {{1,2},{320,2},{321,2},{720,4},{1080,4},{1280,4},{1440,6},{2160,8},{4320,14}};
        for (int row=0; row<cases.GetLength(0); row++) {
            int scale=(int)calc.Invoke(null,new object[]{cases[row,0]});
            Check(scale==cases[row,1],"Height mapping wrong");
            Check(scale*320>=cases[row,0] && (scale-2)*320<cases[row,0] && scale%2==0,"Automatic resolution did not choose smallest covering even multiplier");
        }
        foreach (int bad in new[]{0,-1,Int32.MaxValue}) {
            bool rejected=false;try {calc.Invoke(null,new object[]{bad});}catch(TargetInvocationException){rejected=true;}
            Check(rejected,"Invalid/unrepresentable height accepted");
        }
        int[,] legacyCases = {{900,480,2},{1080,480,3},{1440,480,3},{900,1024,1},{1080,1024,2},{2160,1024,3}};
        for (int row=0; row<legacyCases.GetLength(0); row++) {
            int scale=(int)guestCalc.Invoke(null,new object[]{legacyCases[row,0],legacyCases[row,1]});
            Check(scale==legacyCases[row,2],"Legacy guest-height mapping wrong");
            Check(scale*legacyCases[row,1]>=legacyCases[row,0] && (scale-1)*legacyCases[row,1]<legacyCases[row,0],"Legacy automatic mode is not the smallest covering integer");
        }
        foreach (object[] bad in new[]{new object[]{0,480},new object[]{900,0},new object[]{900,-1}}) {
            bool rejected=false;try {guestCalc.Invoke(null,bad);}catch(TargetInvocationException){rejected=true;}
            Check(rejected,"Invalid legacy guest dimensions accepted");
        }
        string root=Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1])), "resolution-"+Guid.NewGuid().ToString("N"));
        string package=Path.Combine(root,"package"), docs=Path.Combine(root,"documents");
        Directory.CreateDirectory(package); Directory.CreateDirectory(docs);
        var type=assembly.GetType("DeadSpaceBootstrap.LauncherForm",true);
        var hw=assembly.GetType("DeadSpaceBootstrap.DisplayHardware",true);
        var hardware=Activator.CreateInstance(hw,true);
        Action<int,int> screen = (w,h) => {
            hw.GetField("Width",Instance).SetValue(hardware,w);
            hw.GetField("Height",Instance).SetValue(hardware,h);
        };
        screen(3840,2160);
        Application.EnableVisualStyles();
        using(var form=(Form)Activator.CreateInstance(type,Instance,null,new object[]{package,docs,hardware},null)) {
            string ini=(string)Field(form,"iniPath");
            Check(ini.StartsWith(docs+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase) && File.Exists(ini),
                "Fresh settings not isolated in the fixture");
            Check(((ComboBox)Field(form,"msaaSamples")).SelectedIndex==2 && ((ComboBox)Field(form,"anisotropy")).SelectedIndex==1
                && ((RadioButton)Field(form,"texture4x")).Checked && ((CheckBox)Field(form,"hdTextures")).Checked,
                "Fresh PC defaults must all be 4x");
            var scale=(ComboBox)Field(form,"scaleHack");
            var output=(ComboBox)Field(form,"displayResolution");
            var summary=(Label)Field(form,"renderResolutionSummary");
            var pages=(List<Panel>)Field(form,"pages");
            var page=scale.Parent as Panel;
            Check(page!=null && pages.Contains(page) && page==summary.Parent && page==output.Parent, "Resolution controls not on graphics page");
            Check(summary.Bottom<=scale.Top && summary.Height>=50 && scale.Width>=300 && scale.DropDownWidth>=400, "Hidden or clipped resolution controls");
            var smartButton=(RadioButton)Field(form,"modeSmart");
            var nativeButton=(RadioButton)Field(form,"modeNative");
            var customButton=(RadioButton)Field(form,"modeCustom");
            var followOutput=(CheckBox)Field(form,"customFollowOutput");
            Check(smartButton.Top==nativeButton.Top && nativeButton.Top==customButton.Top
                && smartButton.Right<=nativeButton.Left && nativeButton.Right<=customButton.Left
                && customButton.Right<=page.AutoScrollMinSize.Width && customButton.Bottom<=followOutput.Top
                && followOutput.Bottom<=summary.Top, "Preset row is clipped, misplaced or overlaps its preview");
            CheckResolution(form,"smart",8,"3840x2160",3840,2560,2160,false);
            // A display-only profile stub is sufficient: no game or real data is loaded.
            var profileField=type.GetField("resourceProfile", Instance);
            var profile=Activator.CreateInstance(profileField.FieldType,true);
            profile.GetType().GetField("Id",Instance).SetValue(profile,"current");
            profileField.SetValue(form,profile);
            Call(form,"ApplyResourceResolutionOptions");
            Call(form,"RefreshRenderResolutionSummary");
            CheckResolution(form,"smart",8,"3840x2160",4552,2560,2160,true);
            output.SelectedItem="1920 × 1080";
            CheckResolution(form,"smart",4,"1920x1080",2276,1280,1080,true);
            ((ComboBox)Field(form,"msaaSamples")).SelectedIndex=0;
            ((ComboBox)Field(form,"anisotropy")).SelectedIndex=0;
            ((CheckBox)Field(form,"hdTextures")).Checked=false;
            CheckResolution(form,"smart",4,"1920x1080",2276,1280,1080,true);
            ((RadioButton)Field(form,"modeNative")).Checked=true;
            CheckResolution(form,"native",1,"1920x1080",480,320,null,false);
            Call(form,"SaveSettings");
            ((RadioButton)Field(form,"modeCustom")).Checked=true;
            Call(form,"LoadSettings");
            CheckResolution(form,"native",1,"1920x1080",480,320,null,false);

            ((RadioButton)Field(form,"modeCustom")).Checked=true;
            scale.SelectedIndex=0;
            CheckResolution(form,"custom",8,"1920x1080",3840,2560,2160,false);
            Call(form,"SaveSettings");
            Check(File.ReadAllText(ini).Contains("scale_id=0"),"Automatic policy was replaced by computed scale");
            screen(2560,1440);
            Call(form,"LoadSettings");
            CheckResolution(form,"custom",6,"1920x1080",2880,1920,1440,false);
            Call(form,"SelectRenderScale",3);
            var aspect=(CheckBox)Field(form,"customFollowOutput");
            aspect.Checked=true;
            Call(form,"SaveSettings");
            aspect.Checked=false; ((RadioButton)Field(form,"modeSmart")).Checked=true;
            Call(form,"LoadSettings");
            Check(aspect.Checked,"Saved custom aspect checkbox not restored");
            CheckResolution(form,"custom",3,"1920x1080",1707,960,null,true);
            ((ComboBox)Field(form,"msaaSamples")).SelectedIndex=2;
            ((CheckBox)Field(form,"hdTextures")).Checked=true;
            CheckResolution(form,"custom",3,"1920x1080",1707,960,null,true);
            aspect.Checked=false;
            screen(0,0); output.SelectedIndex=0;
            CheckResolution(form,"custom",3,null,1440,960,null,false);
            scale.SelectedIndex=0;
            bool unknown=false;try{Call(form,"SelectedRenderScale");}catch(TargetInvocationException e){unknown=e.InnerException is InvalidOperationException;}
            Check(unknown,"Unknown screen silently assigned fake native resolution");
            output.SelectedItem="1920 × 1080";
            CheckResolution(form,"custom",4,"1920x1080",1920,1280,1080,false);
            screen(3840,2160);
            Call(form,"ApplyDefaults");
            CheckResolution(form,"smart",8,"3840x2160",4552,2560,2160,true);
            Check(!aspect.Checked,"Defaults retained custom aspect state");

            typeof(Control).GetMethod("SetState",Instance).Invoke(form,new object[]{2,true});
            form.CreateControl();Call(form,"SelectPage",pages.IndexOf(page));
            foreach(Control button in page.Controls) if(button is Button && button.Top<summary.Top)
                foreach(Control label in page.Controls) if(label is Label && label.Top<summary.Top)
                    Check(!button.Bounds.IntersectsWith(label.Bounds),"Hardware review button covers heading");
            foreach(Control control in page.Controls)
                if(control!=summary && control.Visible)
                    Check(!control.Bounds.IntersectsWith(summary.Bounds),"Resolution readout overlaps "+control.Text);
            Control slider=(Control)Field(form,"safeBlackGray");
            foreach(Control control in page.Controls)
                if(control!=slider && control.Visible) Check(!control.Bounds.IntersectsWith(slider.Bounds),"Gray slider overlaps "+control.Text);
            using(var bitmap=new Bitmap(form.Width,form.Height)){form.DrawToBitmap(bitmap,new Rectangle(Point.Empty,bitmap.Size));bitmap.Save(args[1]);}
        }
        Console.WriteLine("PASS physical and legacy policies, all three resolution modes, scaled full-aspect diagnostics, config reload/reset, unknown display, hidden layout");
    }
}
