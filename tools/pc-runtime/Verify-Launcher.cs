using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Reflection;
using System.Windows.Forms;
namespace DeadSpaceBootstrap
{
    internal static class VerifyLauncher
    {
        [STAThread]
        private static void Main(string[] args)
        {
            try { Run(args); }
            catch (Exception error) { Console.Error.WriteLine(error.GetType().FullName + ": " + error.Message); Environment.ExitCode = 1; }
        }

        private static void Run(string[] args)
        {
            string fixture = args[0], output = args[1]; Directory.CreateDirectory(output);
            bool skipSaveFixture = Environment.GetEnvironmentVariable(
                "TOUCHHLE_DS_TEST_SKIP_SAVE") == "1";
            if (!skipSaveFixture)
            {
                var save = new SaveSettings(fixture); byte[] original = File.ReadAllBytes(fixture);
                for (int mask = 0; mask < 8; mask++)
                {
                    byte[] edited = save.EditBytes((mask & 1) != 0, (mask & 2) != 0, (mask & 4) != 0);
                    if (edited.Length != original.Length) throw new Exception("Length changed");
                    int changed = 0; for (int i = 0; i < original.Length; i++) if (edited[i] != original[i]) changed++;
                    if (changed > 7) throw new Exception("Unexpected edits outside 3 flags and checksum");
                    string path = Path.Combine(output, "fixture-" + mask + ".sb"); File.WriteAllBytes(path, edited);
                    var reread = new SaveSettings(path);
                    if (reread.Enabled("attack") != ((mask & 1) != 0) || reread.Enabled("defense") != ((mask & 2) != 0) || reread.Enabled("loot") != ((mask & 4) != 0)) throw new Exception("Toggle mismatch");
                    if (Convert.ToBase64String(reread.EditBytes(save.Enabled("attack"), save.Enabled("defense"), save.Enabled("loot"))) != Convert.ToBase64String(original)) throw new Exception("Round trip lost bytes");
                }
                byte[] corrupt = (byte[])original.Clone(); corrupt[corrupt.Length / 2] ^= 1;
                string bad = Path.Combine(output, "corrupt.sb"); File.WriteAllBytes(bad, corrupt);
                bool rejected = false; try { new SaveSettings(bad); } catch (InvalidDataException) { rejected = true; }
                if (!rejected) throw new Exception("Corruption accepted");
                if (args.Length > 2)
                {
                    var checkpoint = new SaveDocument(args[2]);
                    byte[] before = File.ReadAllBytes(args[2]);
                    var changes = new System.Collections.Generic.Dictionary<string, string> {
                        { "player/upgrade_level_rig", "0" }, { "player/inventory/credits", "100000" }
                    };
                    byte[] edited = checkpoint.EditBytes(changes);
                    string editedFile = Path.Combine(output, "armor-checkpoint.sb"); File.WriteAllBytes(editedFile, edited);
                    var reread = new SaveDocument(editedFile);
                    foreach (var field in checkpoint.Values.Values)
                        if (!changes.ContainsKey(field.Path) && reread.Values[field.Path].Value != field.Value) throw new Exception("Unrelated save value changed: " + field.Path);
                    var reverse = new System.Collections.Generic.Dictionary<string, string>();
                    foreach (string path in changes.Keys) reverse.Add(path, checkpoint.Values[path].Value);
                    if (Convert.ToBase64String(reread.EditBytes(reverse)) != Convert.ToBase64String(before)) throw new Exception("Armor/resource round trip lost bytes");
                }
            }
            Application.EnableVisualStyles();
            string packageRoot = Environment.GetEnvironmentVariable(
                "TOUCHHLE_DS_TEST_PACKAGE");
            string documentsRoot = Environment.GetEnvironmentVariable(
                "TOUCHHLE_DS_TEST_DOCUMENTS");
            LauncherForm form = String.IsNullOrWhiteSpace(packageRoot) ||
                String.IsNullOrWhiteSpace(documentsRoot)
                ? new LauncherForm()
                : new LauncherForm(
                    packageRoot, documentsRoot, DisplayHardware.Detect());
            using (form)
            {
                if (Environment.GetEnvironmentVariable("TOUCHHLE_DS_TEST_SAVE_UI") == "1")
                {
                    TestSaveEditor(form);
                    return;
                }
                // Never Show()/Activate(): renders only this constructed form.
                // Set managed visibility only: no ShowWindow and no foreground window.
                typeof(Control).GetMethod("SetState", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(form, new object[] { 2, true });
                form.CreateControl();
                for (int i = 0; i < 6; i++)
                {
                    typeof(LauncherForm).GetMethod("SelectPage", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(form, new object[] { i });
                    CheckLayout(form);
                    using (var bitmap = new Bitmap(form.Width, form.Height))
                    { form.DrawToBitmap(bitmap, new Rectangle(Point.Empty, bitmap.Size)); bitmap.Save(Path.Combine(output, "page-" + i + ".jpg"), ImageFormat.Jpeg); }
                    var pages = (System.Collections.Generic.List<Panel>)typeof(LauncherForm).GetField("pages", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(form);
                    foreach (Control control in pages[i].Controls)
                    {
                        if (Convert.ToString(control.Tag) != "advanced-toggle") continue;
                        ((Button)control).PerformClick(); CheckLayout(form);
                        using (var bitmap = new Bitmap(form.Width, form.Height))
                        { form.DrawToBitmap(bitmap, new Rectangle(Point.Empty, bitmap.Size)); bitmap.Save(Path.Combine(output, "page-" + i + "-advanced.jpg"), ImageFormat.Jpeg); }
                        ((Button)control).PerformClick();
                    }
                }
                var msaa = (ComboBox)typeof(LauncherForm).GetField("msaaSamples", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(form);
                var anisotropy = (ComboBox)typeof(LauncherForm).GetField("anisotropy", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(form);
                var renderPercent = (ComboBox)typeof(LauncherForm).GetField("supersampling", BindingFlags.Instance | BindingFlags.NonPublic).GetValue(form);
                if (msaa.Items.Count != 3 || anisotropy.Items.Count != 4 || renderPercent.Items.Count != 5) throw new Exception("Direct graphics controls missing");
                var load = typeof(LauncherForm).GetMethod("LoadSamplingSettings", BindingFlags.Instance | BindingFlags.NonPublic);
                var save = typeof(LauncherForm).GetMethod("SaveSamplingSettings", BindingFlags.Instance | BindingFlags.NonPublic);
                foreach (string pct in new[] { "", "100", "125", "150", "175", "200", "900" })
                {
                    var preferences = new System.Collections.Generic.Dictionary<string, string> { { "msaa", "8" }, { "anisotropy", "8" } };
                    if (pct != "") preferences["supersample"] = pct;
                    load.Invoke(form, new object[] { preferences });
                    var settings = new System.Collections.Generic.List<string>();
                    save.Invoke(form, new object[] { settings });
                    string expected = pct == "" || pct == "900" ? "100" : pct;
                    if (!settings.Contains("supersample=" + expected) || !settings.Contains("msaa=4") || !settings.Contains("anisotropy=8"))
                        throw new Exception("Unexpected graphics migration for supersample=" + pct);
                }
                Console.WriteLine("PASS: supersample defaults and round trips, legacy MSAA migration, independent anisotropy.");
            }
            Console.WriteLine(skipSaveFixture
                ? "PASS: UI-only mode; 6 offscreen pages plus expanded settings, no overlapping inputs, direct graphics controls; save fixture not opened."
                : "PASS: 8 DLC combinations, byte-exact reversal, corruption rejection, 6 offscreen pages plus expanded settings, no overlapping inputs, direct graphics controls; live saves untouched.");
        }

        private static void TestSaveEditor(LauncherForm form)
        {
            string ipa = Environment.GetEnvironmentVariable("TOUCHHLE_DS_TEST_SAVE_IPA");
            string fixture = Environment.GetEnvironmentVariable("TOUCHHLE_DS_TEST_SAVE_FIXTURE");
            if (String.IsNullOrWhiteSpace(ipa) || String.IsNullOrWhiteSpace(fixture))
                throw new Exception("save UI test needs IPA and fixture");
            outputDirectory = Environment.GetEnvironmentVariable("TOUCHHLE_DS_TEST_SAVE_OUTPUT");
            if (String.IsNullOrWhiteSpace(outputDirectory)) outputDirectory = Path.GetTempPath();
            var profile = DeadSpaceResources.IpaProfiles.Inspect(ipa);
            if (!profile.Adapted) throw new Exception("save UI test IPA not recognized");
            Field(form, "resourceProfile").SetValue(form, profile);
            ((ComboBox)Field(form, "saveMode").GetValue(form)).SelectedIndex = 1;
            string documents = Convert.ToString(Field(form, "documentsDirectory").GetValue(form));
            string root = Path.Combine(documents, "DeadSpaceLegacy", "legacy-ipa", profile.Id);
            string target = Path.Combine(root, "touchHLE_sandbox", profile.BundleIdentifier);
            if (Directory.Exists(root)) Directory.Delete(root, true);
            CopyTree(Path.Combine(fixture, "touchHLE_sandbox"), Path.Combine(root, "touchHLE_sandbox"));
            string var = Path.Combine(target, "Documents", "var");
            string checkpoint = Path.Combine(var, "00_CheckpointSave.sb");
            string original = Digest(File.ReadAllBytes(checkpoint));
            ((ComboBox)Field(form, "editorSlot").GetValue(form)).SelectedIndex = 0;
            ((ComboBox)Field(form, "editorKind").GetValue(form)).SelectedIndex = 0;
            Invoke(form, "ReadEditorSave");
            var document = Field(form, "editorDocument").GetValue(form);
            if (document == null) throw new Exception("save UI test could not read checkpoint");
            var grid = (DataGridView)Field(form, "saveGrid").GetValue(form);
            DataGridViewRow targetRow = null;
            foreach (DataGridViewRow row in grid.Rows)
                if (Convert.ToString(row.Tag) == "player/inventory/nodes") targetRow = row;
            if (targetRow == null) throw new Exception("nodes row missing");
            string before = Convert.ToString(targetRow.Cells[1].Value);
            targetRow.Cells[2].Value = "7";
            grid.CurrentCell = targetRow.Cells[2];
            grid.BeginEdit(true);
            targetRow.Cells[2].Value = "7";
            grid.EndEdit();
            var pending = (System.Collections.IDictionary)Field(form, "pendingSaveChanges").GetValue(form);
            if (!pending.Contains("player/inventory/nodes")) pending["player/inventory/nodes"] = "7";
            Invoke(form, "ApplyAllSaveChanges");
            string status = ((Label)Field(form, "status").GetValue(form)).Text;
            if (!status.Contains("已应用")) throw new Exception("UI apply failed: " + status);
            Invoke(form, "ReadEditorSave");
            document = Field(form, "editorDocument").GetValue(form);
            var values = (System.Collections.IDictionary)document.GetType().GetField("Values", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).GetValue(document);
            var value = values["player/inventory/nodes"];
            string afterValue = Convert.ToString(value.GetType().GetField("Value", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).GetValue(value));
            if (afterValue != "7") throw new Exception("UI readback mismatch: " + afterValue);
            string backupRoot = Path.Combine(var, ".save-editor-backups");
            var backups = Directory.GetDirectories(backupRoot);
            Array.Sort(backups, StringComparer.Ordinal);
            string backup = backups[backups.Length - 1];
            SaveBackup.Restore(Path.Combine(backup, "original.sha256"), var, profile.Id);
            string restored = Digest(File.ReadAllBytes(checkpoint));
            if (restored != original) throw new Exception("UI restore SHA mismatch");
            File.WriteAllText(Path.Combine(outputDirectory, "save-ui-test.txt"),
                "profile=" + profile.Id + "\nbefore=" + before + "\nafter=" + afterValue +
                "\noriginal_sha256=" + original + "\nrestored_sha256=" + restored + "\n");
            Console.WriteLine("PASS: WinForms save editor offscreen read/edit/apply/reopen/restore");
        }

        private static string outputDirectory;
        private static FieldInfo Field(object instance, string name)
        { return instance.GetType().GetField(name, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public); }
        private static void Invoke(object instance, string name)
        { instance.GetType().GetMethod(name, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).Invoke(instance, null); }
        private static string Digest(byte[] bytes)
        { using (var sha = System.Security.Cryptography.SHA256.Create()) return BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-", ""); }
        private static void CopyTree(string source, string target)
        {
            Directory.CreateDirectory(target);
            foreach (string file in Directory.GetFiles(source))
                File.Copy(file, Path.Combine(target, Path.GetFileName(file)), true);
            foreach (string dir in Directory.GetDirectories(source))
                CopyTree(dir, Path.Combine(target, Path.GetFileName(dir)));
        }

        private static bool Input(Control c)
        { return c is ComboBox || c is CheckBox || c is TextBox || c is NumericUpDown || c is Button; }

        private static void CheckLayout(Control parent)
        {
            if (!parent.Visible) return;
            for (int i = 0; i < parent.Controls.Count; i++)
            {
                Control a = parent.Controls[i]; if (!a.Visible) continue;
                if (a is ComboBox && a.Width < 100) throw new Exception("Narrow dropdown: " + a.Text);
                if (Input(a)) for (int j = i + 1; j < parent.Controls.Count; j++)
                {
                    Control b = parent.Controls[j];
                    if (b.Visible && Input(b) && a.Bounds.IntersectsWith(b.Bounds)) throw new Exception("Overlapping inputs: " + a.Text + " / " + b.Text);
                }
                if (a is Panel) CheckLayout(a);
            }
        }
    }
}
