using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using DeadSpaceResources;

// Compile alongside pc-runtime/ResourceProfiles.cs using the same Framework
// references as ResourceProfilesTest. Arguments: stock IPA, marker, DATA APK,
// HD APK, then one or more iOS DATA releases. Uses only disposable test copies.
internal static class MobilePackageImportTest
{
    private static void Check(bool ok, string name)
    {
        if (!ok) throw new Exception(name);
    }

    private static void Verify(string file, string origin)
    {
        string path;
        using (var input = GameSource.Open(file))
        {
            path = input.GamePath;
            Check(input.Origin == origin, "origin " + origin);
            var profile = input.Profile();
            Check(profile.Id == "current", "app fingerprint");
            if (origin == "android" || origin == "ios")
                Check(profile.OriginalBytes == 532322054L, "wrong install size");
        }
        Check(File.Exists(file), "lost source");
        if (path != Path.GetFullPath(file)) Check(!File.Exists(path), "leaked temporary IPA");
        Console.WriteLine("PASS " + origin + " " + Path.GetFileName(file));
    }

    private static void Reject(string path)
    {
        try { IpaProfiles.Inspect(path); }
        catch (InvalidDataException) { return; }
        throw new Exception("Invalid package accepted");
    }

    private static void WriteEntry(ZipArchive zip, string name, string body)
    {
        using (var w = new StreamWriter(zip.CreateEntry(name).Open())) w.Write(body);
    }

    public static int Main(string[] args)
    {
        Check(args.Length >= 5, "need release fixtures");
        Verify(args[0], "ipa");
        Verify(args[1], "marker");
        foreach (var file in args.Skip(4)) Verify(file, "ios");
        Verify(args[2], "android");
        Verify(args[3], "android");
        foreach (bool english in new[] { false, true })
        {
            foreach (var origin in new[] { "ipa", "marker", "", null })
                Check(GameSource.Welcome(origin, english) == null, "unexpected message");
            Check(GameSource.Welcome("ios", english).Contains(english ? "genius" : "天才"), "iOS");
            Check(GameSource.Welcome("android", english).Contains(english ? "on purpose" : "故意"), "APK");
        }

        string temp = Path.Combine(Path.GetTempPath(), "mobile-test-" + Guid.NewGuid().ToString("N") + ".data");
        try
        {
            using (var apk = ZipFile.OpenRead(args[2]))
            using (var zip = ZipFile.Open(temp, ZipArchiveMode.Create))
            {
                WriteEntry(zip, "AndroidManifest.xml", "test");
                using (var id = new StreamReader(apk.GetEntry("assets/touchHLE_bundled/bundle.id").Open()))
                    WriteEntry(zip, "assets/future/bundle.id", id.ReadToEnd());
                using (var src = apk.GetEntry("assets/touchHLE_bundled/DeadSpace.ipa").Open())
                using (var dest = zip.CreateEntry("assets/future/R9.IPA", CompressionLevel.NoCompression).Open())
                    src.CopyTo(dest);
            }
            Verify(temp, "android");
            using (var zip = ZipFile.Open(temp, ZipArchiveMode.Update))
                WriteEntry(zip, "assets/second.ipa", "ambiguous");
            Reject(temp);
            File.Delete(temp);
            foreach (var invalid in new[] {
                new[] { "Payload/Shell.app/Info.plist" },
                new[] { "AndroidManifest.xml" },
                new[] { "AndroidManifest.xml", "assets/DeadSpace.ipa", "assets/bundle.id" },
                new[] { "Payload/Test.app/Info.plist", "Payload/Test.app/DeadSpace.ipa" },
                new[] { "AndroidManifest.xml", "vandal.json" },
                new[] { "Payload/Test.app/Info.plist", "Payload/Test.app/Info.plist" }
            })
            {
                using (var zip = ZipFile.Open(temp, ZipArchiveMode.Create))
                    foreach (var name in invalid) WriteEntry(zip, name, "not a game");
                Reject(temp);
                File.Delete(temp);
            }
            File.WriteAllText(temp, "damaged");
            Reject(temp);
        }
        finally { if (File.Exists(temp)) File.Delete(temp); }
        Console.WriteLine("PASS fallback, rejection and localized messages");
        return 0;
    }
}
