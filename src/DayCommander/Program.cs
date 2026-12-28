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

var leftPanel = new PanelState(left);
settings.Left.ApplyTo(leftPanel);
var rightPanel = new PanelState(right);
settings.Right.ApplyTo(rightPanel);
CommandHistory history = CommandHistory.Load(store.HistoryFile);
bool rightActive = false;
string? warning = store.LoadError;

// The panels come back after the console (Ctrl+O, or a typed command): Terminal.Gui is shut down
// while the console is in use and started again, with the same panels, afterwards.
while (true)
{
    ConsoleRequest? request;
    using (IApplication app = Application.Create().Init())
    {
        using MainWindow window = new(store, settings, leftPanel, rightPanel, history, rightActive) { StartupWarning = warning };
        app.Run(window);
        request = window.Request;
        rightActive = window.RightActive;
    }

    if (request is null)
    {
        break;
    }

    warning = null;
    string directory = request.Directory;
    if (request.Command is { } command)
    {
        ConsoleMode.RunCommand(command, directory);
    }
    else
    {
        directory = ConsoleMode.Run(directory, history);
    }

    // The active panel follows a "cd" made in the console; both show what the commands changed.
    PanelState active = rightActive ? rightPanel : leftPanel;
    if (!string.Equals(active.CurrentPath, directory, StringComparison.Ordinal))
    {
        active.ChangeDirectory(directory);
    }

    leftPanel.Refresh();
    rightPanel.Refresh();
}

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
