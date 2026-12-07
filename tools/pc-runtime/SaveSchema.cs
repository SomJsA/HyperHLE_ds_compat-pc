using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;

namespace DeadSpaceBootstrap
{
    // Version binding for the save editor. The game's SBIN v2 container is
    // shared, but the meaning of several actor/objective fields is not. A
    // profile is accepted only when the selected IPA, the data root and the
    // container's required fields all agree.
    internal sealed class SaveProfile
    {
        internal string Id;
        internal string Bundle;
        internal string ExecutableSha256;
        internal string[] RequiredPaths;
    }

    internal static class SaveSchema
    {
        private static readonly Dictionary<string, SaveProfile> Known = new Dictionary<string, SaveProfile>(StringComparer.Ordinal)
        {
            { "current", Profile("current", "com.ea.deadspace.bv",
                "4732db2574300a5407b783c72e0caa6002e961441379cbb86ef5780fa06d36f0") },
            { "iphone-1.0.3", Profile("iphone-1.0.3", "com.ea.deadspace.inc",
                "cb751c1e6c4dffb67b08496c574df2bbf9bf637a86a1f44ce0d2c0cd2a7f3436") },
            { "ipad-1.0.3", Profile("ipad-1.0.3", "com.ea.deadspace.ipad.bv",
                "28888b16cf63e7b548f197d046f71bb658a0ba05dd3fb33d015f64c820022d2f") },
            { "ipad-1.0.3-build-1.3.11", Profile("ipad-1.0.3-build-1.3.11", "com.ea.deadspace.ipad.bv",
                "dfaf979d0726de925d803c4baa9108acf7fdbfae221618b11ec1b315e9c9305b") },
            { "ipad-world-1.3.11", Profile("ipad-world-1.3.11", "com.ea.deadspace.ipad.bv",
                "4be1a481ca9127dd118a7088b2810fb1fd86e69210d952f248335b9a07b797a6") },
            { "world-1.0.1", Profile("world-1.0.1", "com.ea.deadspace.bv",
                "311a769fc23614981649384fb264f638574999dde05bbe709faef3a5cd5aca8f") }
        };

        private static SaveProfile Profile(string id, string bundle, string executable)
        {
            return new SaveProfile
            {
                Id = id, Bundle = bundle, ExecutableSha256 = executable,
                RequiredPaths = new[]
                {
                    "current_level/level_id", "current_level/savetype",
                    "misc/difficulty",
                    "player/inventory/credits", "player/inventory/nodes",
                    "player/upgrade_level_rig", "player/upgrade_level_health",
                    "player/upgrade_level_o2", "player/weapons/plasmacutter/clip"
                }
            };
        }

        internal static SaveProfile Get(string id)
        {
            SaveProfile profile;
            if (String.IsNullOrEmpty(id) || !Known.TryGetValue(id, out profile))
                throw new InvalidDataException("未知的存档版本：" + (id ?? ""));
            return profile;
        }

        internal static void Validate(SaveDocument document, string profileId)
        {
            SaveProfile profile = Get(profileId);
            foreach (string path in profile.RequiredPaths)
            {
                SaveValue value;
                if (!document.Values.TryGetValue(path, out value))
                    throw new InvalidDataException("存档缺少该版本必需字段：" + path);
            }
            if (!String.Equals(profileId, "world-1.0.1", StringComparison.Ordinal)
                && !document.Values.ContainsKey("player/hp"))
                throw new InvalidDataException("存档缺少该版本必需字段：player/hp");
            SaveValue level = document.Values["current_level/level_id"];
            if (level.Type != 13 || String.IsNullOrEmpty(level.Value) || level.Value.Length > 64
                || level.Value.IndexOfAny(new[] { '/', '\\', ':', ' ' }) >= 0)
                throw new InvalidDataException("关卡标识无效，拒绝写入");
            SaveValue savetype = document.Values["current_level/savetype"];
            if (savetype.Type != 13 || String.IsNullOrEmpty(savetype.Value))
                throw new InvalidDataException("保存类型无效，拒绝写入");
            SaveValue difficulty = document.Values["misc/difficulty"];
            if (difficulty.Type != 13 || String.IsNullOrEmpty(difficulty.Value))
                throw new InvalidDataException("难度字段无效，拒绝写入");
        }

        internal static string MarkerPath(string dataRootOrVar)
        {
            string path = Path.GetFullPath(dataRootOrVar);
            if (String.Equals(Path.GetFileName(path), "var", StringComparison.OrdinalIgnoreCase))
                path = Path.GetDirectoryName(Path.GetDirectoryName(path));
            return Path.Combine(path, "save-profile.json");
        }

        internal static void EnsureMarker(string dataRootOrVar, string profileId, string executableSha)
        {
            SaveProfile profile = Get(profileId);
            string marker = MarkerPath(dataRootOrVar);
            SaveStorage.RequireNoLinks(marker);
            if (File.Exists(marker))
            {
                var root = new JavaScriptSerializer().DeserializeObject(File.ReadAllText(marker, Encoding.UTF8)) as Dictionary<string, object>;
                string recorded = root != null && root.ContainsKey("profile") ? Convert.ToString(root["profile"]) : null;
                if (!String.Equals(recorded, profileId, StringComparison.Ordinal))
                    throw new InvalidDataException("资料根属于 " + (recorded ?? "未知版本") + "，拒绝用 " + profileId + " 写入");
                return;
            }
            Directory.CreateDirectory(Path.GetDirectoryName(marker));
            File.WriteAllText(marker,
                new JavaScriptSerializer().Serialize(new Dictionary<string, object>
                {
                    { "schema", 1 }, { "profile", profileId }, { "bundle", profile.Bundle },
                    { "executable_sha256", executableSha ?? profile.ExecutableSha256 }
                }), new UTF8Encoding(false));
        }

        internal static string ProfileForRoot(string dataRoot)
        {
            string marker = MarkerPath(dataRoot);
            if (!File.Exists(marker)) return null;
            var root = new JavaScriptSerializer().DeserializeObject(File.ReadAllText(marker, Encoding.UTF8)) as Dictionary<string, object>;
            return root != null && root.ContainsKey("profile") ? Convert.ToString(root["profile"]) : null;
        }
    }
}
