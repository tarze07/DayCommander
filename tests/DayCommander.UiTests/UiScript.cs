using System.Diagnostics;
using System.Text;
using DayCommander.Core;
using Terminal.Gui.App;
using Terminal.Gui.Drivers;
using Terminal.Gui.Input;
using Terminal.Gui.Views;

[assembly: CollectionBehavior(DisableTestParallelization = true)]

namespace DayCommander.UiTests;

/// <summary>
/// Drives the real <see cref="MainWindow"/> in Terminal.Gui's virtual ANSI terminal.
/// Steps run one per main-loop iteration: keys are injected as if typed, waits poll the
/// screen text or the file system. A nested modal Run (a dialog) keeps iterating, so the
/// steps after a key that opens a dialog operate on that dialog.
/// </summary>
internal sealed class UiScript : IDisposable
{
    private readonly List<(string Name, Func<bool> Run)> _steps = [];
    private readonly Stopwatch _clock = new();
    private int _next;
    private long _stepStartedMs;
    private int _startedIndex = -1;
    private Exception? _failure;
    private bool _stopping;

    /// <summary>Creates an empty left and right directory under a fresh temp root.</summary>
    public UiScript(Action<AppSettings>? configure = null)
    {
        Root = Path.Combine(Path.GetTempPath(), "dc-ui-" + Guid.NewGuid().ToString("N")[..8]);
        Directory.CreateDirectory(Root);
        SettingsPath = Path.Combine(Root, "settings.json");
        Settings = new AppSettings { ConfirmQuit = false };
        configure?.Invoke(Settings);
        LeftPath = Directory.CreateDirectory(Path.Combine(Root, "left")).FullName;
        RightPath = Directory.CreateDirectory(Path.Combine(Root, "right")).FullName;
    }

    public string Root { get; }

    public string SettingsPath { get; }

    public AppSettings Settings { get; }

    public string LeftPath { get; }

    public string RightPath { get; }

    public string Left(string name) => Path.Combine(LeftPath, name);

    public string Right(string name) => Path.Combine(RightPath, name);

    public MainWindow Window { get; private set; } = null!;

    public IApplication App { get; private set; } = null!;

    /// <summary>Makes the window instead of the usual one over <see cref="LeftPath"/> and <see cref="RightPath"/>.</summary>
    public Func<SettingsStore, MainWindow>? CreateWindow { get; set; }

    /// <summary>The command history file next to the test settings.</summary>
    public string HistoryPath => Path.Combine(Root, "history.txt");

    /// <summary>How long a single wait may take (CI machines can be slow).</summary>
    public TimeSpan StepTimeout { get; init; } = TimeSpan.FromSeconds(30);

    public string Screen => App.ToString() ?? string.Empty;

    public UiScript Press(Key key) => Do($"press {key}", () => App.Keyboard.RaiseKeyDownEvent(key));

    public UiScript Type(string text)
    {
        foreach (char c in text)
        {
            Press(new Key(c));
        }

        return this;
    }

    public UiScript Do(string name, Action action)
    {
        _steps.Add((name, () =>
        {
            action();
            return true;
        }));
        return this;
    }

    public UiScript WaitUntil(string name, Func<bool> condition)
    {
        _steps.Add(("wait: " + name, condition));
        return this;
    }

    public UiScript WaitForText(string text) => WaitUntil($"screen shows \"{text}\"", () => Screen.Contains(text, StringComparison.Ordinal));

    public UiScript WaitForNoText(string text) => WaitUntil($"screen no longer shows \"{text}\"", () => !Screen.Contains(text, StringComparison.Ordinal));

    /// <summary>Waits until every dialog (including background-operation progress) has closed.</summary>
    public UiScript WaitForMainWindow() => WaitUntil("back in the main window", () => ReferenceEquals(App.TopRunnable, Window));

    /// <summary>Closes the application with F10 once the main window is on top again.</summary>
    public UiScript Quit() => WaitForMainWindow().Press(Key.F10);

    /// <summary>Runs the main window until the script has finished and the window was closed.</summary>
    public void Run()
    {
        MenuBar.DefaultKey = Key.F9;
        App = Application.Create();
        App.Init(DriverRegistry.Names.ANSI);
        App.Driver!.SetScreenSize(120, 40);
        try
        {
            var store = new SettingsStore(SettingsPath);
            Window = CreateWindow?.Invoke(store) ?? new MainWindow(store, Settings, LeftPath, RightPath);
            App.Iteration += OnIteration;
            _clock.Start();
            App.Run(Window);
        }
        finally
        {
            App.Iteration -= OnIteration;
            Window?.Dispose();
            App.Dispose();
        }

        if (_failure is not null)
        {
            throw new Xunit.Sdk.XunitException(_failure.Message, _failure);
        }

        if (_next < _steps.Count)
        {
            throw new Xunit.Sdk.XunitException($"The window closed before step {_next + 1} ({_steps[_next].Name}).");
        }
    }

    private void OnIteration(object? sender, EventArgs e)
    {
        if (_stopping)
        {
            // Close whatever is open (dialogs first, then the main window).
            App.RequestStop();
            return;
        }

        if (_next >= _steps.Count)
        {
            return;
        }

        if (_startedIndex != _next)
        {
            _startedIndex = _next;
            _stepStartedMs = _clock.ElapsedMilliseconds;
        }
        else if (_clock.ElapsedMilliseconds - _stepStartedMs > StepTimeout.TotalMilliseconds)
        {
            Fail(new TimeoutException($"Step {_next + 1} timed out: {_steps[_next].Name}"));
            return;
        }

        int index = _next;
        (string name, Func<bool> run) = _steps[index];

        // Advance before running: a step that opens a modal dialog only returns when the dialog
        // closes, and meanwhile the following steps run from the dialog's own loop.
        _next++;
        bool done;
        try
        {
            done = run();
        }
        catch (Exception ex)
        {
            Fail(new InvalidOperationException($"Step {index + 1} ({name}) failed: {ex.Message}", ex));
            return;
        }

        if (!done)
        {
            // Not there yet: try again on the next iteration.
            _next = index;
            _startedIndex = index;
        }
    }

    private void Fail(Exception ex)
    {
        _failure ??= new Exception(ex.Message + "\n--- screen ---\n" + Screen, ex);
        _stopping = true;
    }

    public void Dispose()
    {
        try
        {
            Directory.Delete(Root, recursive: true);
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }
}
