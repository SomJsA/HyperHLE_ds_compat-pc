using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;

namespace DeadSpaceBootstrap
{
    // Headless fixture commands. This deliberately calls the same SaveDocument
    // and SaveBackup classes as the launcher; it is not a second writer.
    internal static class SaveFixture
    {
        internal static int Run(string[] args)
        {
            string resultPath = null;
            try
            {
                string command = args.Length > 1 ? args[1] : "";
                var options = Options(args, 2, out resultPath);
                object result;
                switch (command)
                {
                    case "inspect": result = Inspect(options); break;
                    case "edit": result = Edit(options); break;
                    case "edit-in-place": result = EditInPlace(options); break;
                    case "copy-set": result = CopySet(options); break;
                    case "check": result = Check(options); break;
                    case "verify": result = Verify(options); break;
                    case "restore": result = Restore(options); break;
                    default: throw new InvalidDataException("未知 fixture 命令：" + command);
                }
                WriteResult(resultPath, result);
                return 0;
            }
            catch (Exception error)
            {
                WriteResult(resultPath, new Dictionary<string, object> { { "ok", false }, { "error", error.Message } });
                return 1;
            }
        }

        private static Dictionary<string, string> Options(string[] args, int start, out string resultPath)
        {
            var options = new Dictionary<string, string>(StringComparer.Ordinal);
            resultPath = null;
            for (int index = start; index < args.Length; index += 2)
            {
                if (index + 1 >= args.Length || !args[index].StartsWith("--", StringComparison.Ordinal))
                    throw new InvalidDataException("参数必须成对：--name value");
                string name = args[index].Substring(2);
                options[name] = args[index + 1];
                if (name == "result") resultPath = args[index + 1];
            }
            return options;
        }

        private static string Required(Dictionary<string, string> options, string name)
        {
            string value;
            if (!options.TryGetValue(name, out value) || String.IsNullOrEmpty(value))
                throw new InvalidDataException("缺少 --" + name);
            return value;
        }

        private static Dictionary<string, string> Changes(Dictionary<string, string> options)
        {
            string path = Required(options, "changes");
            if (new FileInfo(path).Length > 1024 * 1024) throw new InvalidDataException("changes 文件过大");
            var parsed = new JavaScriptSerializer().DeserializeObject(File.ReadAllText(path, Encoding.UTF8)) as Dictionary<string, object>;
            if (parsed == null) throw new InvalidDataException("changes 必须是 JSON 对象");
            var changes = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (var pair in parsed) changes[pair.Key] = Convert.ToString(pair.Value);
            if (changes.Count == 0) throw new InvalidDataException("changes 为空");
            return changes;
        }

        private static object Inspect(Dictionary<string, string> options)
        {
            string profile = Required(options, "profile");
            string file = Path.GetFullPath(Required(options, "file"));
            var document = new SaveDocument(file);
            SaveSchema.Validate(document, profile);
            var editable = new List<string>();
            foreach (SaveValue value in document.Values.Values)
                if (value.Editable) editable.Add(value.Path);
            editable.Sort(StringComparer.Ordinal);
            return new Dictionary<string, object>
            {
                { "ok", true }, { "profile", profile }, { "file", file },
                { "sha256", document.Sha256 }, { "bytes", new FileInfo(file).Length },
                { "fields", document.Values.Count }, { "editable", editable.Count },
                { "editable_fields", editable },
                { "level", document.Values["current_level/level_id"].Value },
                { "save_type", document.Values["current_level/savetype"].Value }
            };
        }

        private static object Edit(Dictionary<string, string> options)
        {
            string profile = Required(options, "profile");
            string file = Path.GetFullPath(Required(options, "file"));
            string output = Path.GetFullPath(Required(options, "out"));
            var changes = Changes(options);
            SaveStorage.RequireNoLinks(output);
            if (File.Exists(output)) throw new IOException("输出已存在，拒绝覆盖：" + output);
            Directory.CreateDirectory(Path.GetDirectoryName(output));
            var document = new SaveDocument(file);
            SaveSchema.Validate(document, profile);
            byte[] edited = document.EditBytes(changes);
            using (var stream = new FileStream(output, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                stream.Write(edited, 0, edited.Length);
            var check = new SaveDocument(output);
            SaveSchema.Validate(check, profile);
            foreach (var change in changes)
            {
                SaveValue actual;
                if (!check.Values.TryGetValue(change.Key, out actual))
                    throw new InvalidDataException("写后缺少字段：" + change.Key);
                if (actual.Value != change.Value.Trim())
                    throw new InvalidDataException("写后回读不一致：" + change.Key + "=" + actual.Value);
            }
            return new Dictionary<string, object>
            {
                { "ok", true }, { "profile", profile }, { "source", file }, { "out", output },
                { "source_sha256", document.Sha256 }, { "out_sha256", check.Sha256 },
                { "bytes", edited.Length }, { "changes", changes }
            };
        }

        private static object EditInPlace(Dictionary<string, string> options)
        {
            string profile = Required(options, "profile");
            string directory = Path.GetFullPath(Required(options, "dir"));
            string name = Required(options, "name");
            var changes = Changes(options);
            SaveStorage.RequireStopped();
            if (!String.Equals(profile, "current", StringComparison.Ordinal))
                SaveSchema.EnsureMarker(directory, profile, null);
            string file = Path.Combine(directory, name);
            var document = new SaveDocument(file);
            SaveSchema.Validate(document, profile);
            byte[] edited = document.EditBytes(changes);
            string backup = SaveBackup.WriteEdits(directory,
                new Dictionary<string, byte[]> { { name, edited } },
                new Dictionary<string, string> { { name, document.Sha256 } },
                profile, "fixture edit " + name);
            var check = new SaveDocument(file);
            SaveSchema.Validate(check, profile);
            foreach (var change in changes)
                if (check.Values[change.Key].Value != change.Value.Trim())
                    throw new InvalidDataException("写后回读不一致：" + change.Key);
            return new Dictionary<string, object>
            {
                { "ok", true }, { "profile", profile }, { "file", file },
                { "before_sha256", document.Sha256 }, { "after_sha256", check.Sha256 },
                { "backup", backup }, { "changes", changes }
            };
        }

        private static object CopySet(Dictionary<string, string> options)
        {
            string profile = Required(options, "profile");
            string source = Path.GetFullPath(Required(options, "source"));
            string target = Path.GetFullPath(Required(options, "target"));
            if (Directory.Exists(target) || File.Exists(target)) throw new IOException("目标已存在，拒绝覆盖：" + target);
            SaveStorage.RequireNoLinks(source); SaveStorage.RequireNoLinks(target);
            Directory.CreateDirectory(target);
            int count = 0;
            foreach (string file in Directory.GetFiles(source))
            {
                string name = Path.GetFileName(file);
                if (!name.EndsWith(".sb", StringComparison.OrdinalIgnoreCase) && name != "last_version.txt") continue;
                SaveStorage.RequireNoLinks(file);
                byte[] bytes = File.ReadAllBytes(file);
                if (name.EndsWith("_CheckpointSave.sb", StringComparison.OrdinalIgnoreCase))
                    SaveSchema.Validate(new SaveDocument(file, bytes), profile);
                string destination = Path.Combine(target, name);
                using (var stream = new FileStream(destination, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                    stream.Write(bytes, 0, bytes.Length);
                count++;
            }
            if (!String.Equals(profile, "current", StringComparison.Ordinal))
                SaveSchema.EnsureMarker(target, profile, null);
            return new Dictionary<string, object>
            {
                { "ok", true }, { "profile", profile }, { "source", source }, { "target", target },
                { "files", count }, { "marker", SaveSchema.MarkerPath(target) }
            };
        }

        private static object Check(Dictionary<string, string> options)
        {
            string profile = Required(options, "profile");
            string file = Path.GetFullPath(Required(options, "file"));
            string root;
            if (!options.TryGetValue("root", out root) || String.IsNullOrEmpty(root))
                root = Path.GetDirectoryName(file);
            string recorded = SaveSchema.ProfileForRoot(root);
            if (recorded != null && !String.Equals(recorded, profile, StringComparison.Ordinal))
                throw new InvalidDataException("资料根绑定 " + recorded + "，拒绝 " + profile);
            var document = new SaveDocument(file);
            SaveSchema.Validate(document, profile);
            return new Dictionary<string, object>
            {
                { "ok", true }, { "profile", profile }, { "file", file },
                { "marker", recorded ?? "missing" }, { "sha256", document.Sha256 },
                { "level", document.Values["current_level/level_id"].Value }
            };
        }

        private static object Verify(Dictionary<string, string> options)
        {
            string profile = Required(options, "profile");
            string file = Path.GetFullPath(Required(options, "file"));
            var changes = Changes(options);
            var document = new SaveDocument(file);
            SaveSchema.Validate(document, profile);
            var actual = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (var change in changes)
            {
                SaveValue value;
                if (!document.Values.TryGetValue(change.Key, out value))
                    throw new InvalidDataException("缺少字段：" + change.Key);
                actual[change.Key] = value.Value;
                if (value.Value != change.Value.Trim())
                    throw new InvalidDataException(change.Key + " 期望 " + change.Value + " 实际 " + value.Value);
            }
            return new Dictionary<string, object>
            {
                { "ok", true }, { "profile", profile }, { "file", file },
                { "sha256", document.Sha256 }, { "verified", actual }
            };
        }

        private static object Restore(Dictionary<string, string> options)
        {
            string profile = Required(options, "profile");
            string manifest = Path.GetFullPath(Required(options, "manifest"));
            string directory = Path.GetFullPath(Required(options, "dir"));
            string backup = SaveBackup.Restore(manifest, directory, profile);
            return new Dictionary<string, object>
            {
                { "ok", true }, { "profile", profile }, { "manifest", manifest },
                { "directory", directory }, { "pre_restore_backup", backup }
            };
        }

        private static void WriteResult(string path, object value)
        {
            if (String.IsNullOrEmpty(path)) return;
            string json = new JavaScriptSerializer { MaxJsonLength = 16 * 1024 * 1024 }.Serialize(value);
            Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path)));
            File.WriteAllText(path, json, new UTF8Encoding(false));
        }
    }
}
