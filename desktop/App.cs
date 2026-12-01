using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Threading;
using System.Windows.Forms;

namespace PuddingPet;

internal static class App
{
    [STAThread]
    public static int Main(string[] args)
    {
        System.Windows.Forms.Application.SetHighDpiMode(System.Windows.Forms.HighDpiMode.PerMonitorV2);
        string? Option(string name)
        {
            var index = Array.IndexOf(args, name);
            return index >= 0 && index + 1 < args.Length ? args[index + 1] : null;
        }
        var verify = Option("--verify");
        var data = Path.GetFullPath(Option("--data-dir") ?? Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "PuddingPet"));
        var identity = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(data)))[..16];
        using var instance = new Mutex(true, "Local\\PuddingPet-" + identity, out var created);
        if (!created)
        {
            NativeMethods.PostMessage(new IntPtr(0xffff), PetWindow.ShowMessage, IntPtr.Zero, IntPtr.Zero);
            return 0;
        }
        try
        {
            var window = new PetWindow(new ConfigurationStore(data), verify);
            Application.ThreadException += (_, error) => window.Fail(error.Exception);
            Application.Run(window);
            return window.ExitCode;
        }
        catch (Exception exception)
        {
            if (verify is not null)
            {
                Directory.CreateDirectory(verify);
                File.WriteAllText(Path.Combine(verify, "native-review.json"), JsonSerializer.Serialize(new { success = false, error = exception.ToString() }));
            }
            else MessageBox.Show("桌宠未能打开。\n" + exception.Message, "Pudding Pet", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }
}
