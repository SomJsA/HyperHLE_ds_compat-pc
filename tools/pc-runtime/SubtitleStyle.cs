using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Web.Script.Serialization;

namespace DeadSpaceBootstrap
{
    internal static class SubtitleStyle
    {
        internal const string Current = "current";
        internal const string Classic = "classic";
        private const int MaxStyleBytes = 1024 * 1024;
        private const string DefaultResource = "DeadSpaceBootstrap.DefaultOverlayStyle.json";

        internal static string IdAt(int index)
        {
            return index == 1 ? Classic : Current;
        }

        internal static int IndexOf(string id)
        {
            return String.Equals(id, Classic, StringComparison.OrdinalIgnoreCase) ? 1 : 0;
        }

        internal static string Resolve(string userStyle, string dataRoot, string choice)
        {
            string existing = File.Exists(userStyle) ? userStyle : null;
            if (IndexOf(choice) == 0) return existing;

            var serializer = new JavaScriptSerializer { MaxJsonLength = MaxStyleBytes };
            Dictionary<string, object> root = null;
            if (existing != null && new FileInfo(existing).Length <= MaxStyleBytes)
                root = ParseStyle(serializer, File.ReadAllText(existing));
            if (root == null)
            {
                using (Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(DefaultResource))
                {
                    if (stream == null) throw new InvalidDataException("Default overlay style not found.");
                    using (var reader = new StreamReader(stream, Encoding.UTF8))
                        root = ParseStyle(serializer, reader.ReadToEnd());
                }
                if (root == null) throw new InvalidDataException("Invalid default overlay style.");
            }

            var layers = (Dictionary<string, object>)root["layers"];
            object value;
            var subtitle = layers.TryGetValue("subtitle", out value) ? value as Dictionary<string, object> : null;
            if (subtitle == null) subtitle = new Dictionary<string, object>();
            layers["subtitle"] = subtitle;
            subtitle["align"] = "center";
            subtitle["anchor"] = "bottom-center";
            subtitle["x"] = 50;
            subtitle["y"] = 98;
            subtitle["width"] = 67;
            subtitle["padding"] = 2.5;
            subtitle["lineHeight"] = 1.04;
            subtitle["radius"] = 1;
            // Native rendering still owns the panel around the dialogue.
            // Place HD glyphs inside it without drawing a second panel.
            subtitle["opacity"] = 0;
            subtitle["strokeOpacity"] = 0;
            subtitle["color"] = "#EDF3F4";

            byte[] bytes = new UTF8Encoding(false).GetBytes(serializer.Serialize(root));
            if (bytes.Length > MaxStyleBytes) throw new InvalidDataException("Subtitle style exceeds the runtime limit.");
            // A derived file never replaces the user style or an existing preset.
            // The runtime can continue reading a previous version while this one is written.
            string digest;
            using (SHA256 sha = SHA256.Create())
                digest = BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-", "").ToLowerInvariant();
            string directory = Path.Combine(dataRoot, "overlay-language");
            Directory.CreateDirectory(directory);
            string destination = Path.Combine(directory, "subtitle-classic-" + digest + ".json");
            if (File.Exists(destination))
            {
                if (new FileInfo(destination).Length == bytes.Length)
                {
                    byte[] present = File.ReadAllBytes(destination);
                    if (present.Length != bytes.Length)
                        throw new InvalidDataException("Subtitle preset changed while being checked.");
                    int i = 0;
                    while (i < bytes.Length && bytes[i] == present[i]) i++;
                    if (i == bytes.Length) return destination;
                }
                throw new InvalidDataException("Existing subtitle preset has unexpected contents.");
            }
            string temporary = destination + ".tmp-" + Guid.NewGuid().ToString("N");
            try
            {
                File.WriteAllBytes(temporary, bytes);
                File.Move(temporary, destination);
            }
            finally
            {
                if (File.Exists(temporary)) File.Delete(temporary);
            }
            return destination;
        }

        private static Dictionary<string, object> ParseStyle(JavaScriptSerializer serializer, string text)
        {
            Dictionary<string, object> value;
            try { value = serializer.DeserializeObject(text) as Dictionary<string, object>; }
            catch (ArgumentException) { return null; }
            catch (InvalidOperationException) { return null; }
            object schema, layers;
            return value != null
                && value.TryGetValue("schema", out schema) && Object.Equals(schema, 1)
                && value.TryGetValue("layers", out layers) && layers is Dictionary<string, object>
                ? value : null;
        }
    }
}
