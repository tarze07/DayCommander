using DayCommander;
using DayCommander.Core;
using Terminal.Gui.App;
using Terminal.Gui.Input;
using Terminal.Gui.Views;

// Usage: DayCommander [leftPath] [rightPath]
//        DayCommander --version
if (args is ["--version"] or ["-v"])
{
    Console.WriteLine($"DayCommander {Program.Version}");
    return;
}

SettingsStore store = SettingsStore.Default();
AppSettings settings = store.Load();

string left = args.Length > 0 ? args[0] : StartPath(settings.Left.Path);
string right = args.Length > 1 ? args[1] : args.Length > 0 ? left : StartPath(settings.Right.Path);

// F9 opens the pull-down menu (and closes it again), as in Midnight Commander.
MenuBar.DefaultKey = Key.F9;

using IApplication app = Application.Create().Init();
app.Run(new MainWindow(store, settings, left, right) { StartupWarning = store.LoadError });

// The remembered directory if it is enabled and still exists, else the current directory.
string StartPath(string? remembered) =>
    settings.RememberDirectories && !string.IsNullOrEmpty(remembered) && Directory.Exists(remembered)
        ? remembered
        : Environment.CurrentDirectory;

internal static partial class Program
{
    /// <summary>The product version without the "+commit" build suffix.</summary>
    public static string Version { get; } =
        (typeof(Program).Assembly
            .GetCustomAttributes(typeof(System.Reflection.AssemblyInformationalVersionAttribute), false)
            .OfType<System.Reflection.AssemblyInformationalVersionAttribute>()
            .FirstOrDefault()?.InformationalVersion ?? "0.0.0")
        .Split('+')[0];
}
