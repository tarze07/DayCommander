using System.Collections.Concurrent;
using System.Collections.ObjectModel;
using DayCommander.Core;
using Terminal.Gui.App;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>The "Find file" form: where, which names, what content, options.</summary>
internal static class FindForm
{
    /// <summary>Shows the form, prefilled with <paramref name="previous"/>. Returns null when cancelled.</summary>
    public static SearchOptions? Ask(IApplication app, SearchOptions previous)
    {
        using Dialog dialog = new() { Title = "Find file", Width = Math.Min(app.Screen.Width - 4, 70) };

        TextField start = Field(dialog, 0, "Start at:", previous.StartDirectory);
        TextField mask = Field(dialog, 2, "File name (e.g. *.txt;*.cs):", previous.NameMask);
        TextField content = Field(dialog, 4, "Content (empty = names only):", previous.ContentText);

        CheckBox recursive = Check(dialog, 6, 1, "_Subdirectories", previous.Recursive);
        CheckBox skipHidden = Check(dialog, 7, 1, "Skip _hidden", previous.SkipHidden);
        CheckBox caseSensitive = Check(dialog, 6, 30, "Case sens_itive", previous.CaseSensitive);
        CheckBox regex = Check(dialog, 7, 30, "_Regular expression", previous.RegularExpression);

        dialog.AddButton(new Button { Title = "_Cancel" });
        dialog.AddButton(new Button { Title = "_OK" });
        mask.SetFocus();

        while (true)
        {
            app.Run(dialog);
            if (dialog.Result != 1)
            {
                return null;
            }

            var options = new SearchOptions
            {
                StartDirectory = start.Text.Trim(),
                NameMask = string.IsNullOrWhiteSpace(mask.Text) ? "*" : mask.Text.Trim(),
                ContentText = content.Text,
                Recursive = recursive.Value == CheckState.Checked,
                SkipHidden = skipHidden.Value == CheckState.Checked,
                CaseSensitive = caseSensitive.Value == CheckState.Checked,
                RegularExpression = regex.Value == CheckState.Checked,
            };

            string? error = Validate(options);
            if (error is null)
            {
                return options;
            }

            // Show what is wrong and let the user fix it in the same form.
            Dialogs.Error(app, "Find file", error);
        }
    }

    private static string? Validate(SearchOptions options)
    {
        if (!Directory.Exists(options.StartDirectory))
        {
            return $"Directory not found:\n{options.StartDirectory}";
        }

        if (options.SearchesContent)
        {
            try
            {
                FileSearch.BuildContentRegex(options);
            }
            catch (ArgumentException ex)
            {
                return $"Invalid regular expression:\n{ex.Message}";
            }
        }

        return null;
    }

    private static TextField Field(Dialog dialog, int y, string label, string value)
    {
        TextField field = new() { X = 1, Y = y + 1, Width = Dim.Fill(1), Text = value };
        dialog.Add(new Label { X = 1, Y = y, Text = label }, field);
        return field;
    }

    private static CheckBox Check(Dialog dialog, int y, int x, string label, bool value)
    {
        CheckBox box = new() { X = x, Y = y, Text = label, Value = value ? CheckState.Checked : CheckState.UnChecked };
        dialog.Add(box);
        return box;
    }
}

/// <summary>What the user wants after looking at the results.</summary>
internal enum FindOutcome
{
    Quit,
    Again,
    GoTo,
}

/// <summary>
/// Runs the search in the background and lists hits as they arrive.
/// Enter / Chdir goes to the selected file, View (F3) shows it, Stop halts the search,
/// Again returns to the form, Quit / Esc closes.
/// </summary>
internal sealed class FindResultsDialog : Dialog
{
    private const int ButtonQuit = 0;
    private const int ButtonAgain = 2;
    private const int ButtonGoTo = 4;

    private readonly SearchOptions _options;
    private readonly ConcurrentQueue<SearchHit> _incoming = new();
    private readonly List<SearchHit> _hits = [];
    private readonly ObservableCollection<string> _rows = [];
    private readonly CancellationTokenSource _cts = new();
    private readonly ListView _list;
    private readonly Label _status;
    private readonly Button _stop;
    private volatile string _currentDirectory = string.Empty;
    private volatile bool _finished;
    private Task? _worker;
    private object? _timer;

    private FindResultsDialog(IApplication app, SearchOptions options)
    {
        _options = options;
        Title = "Find file";
        Width = Math.Max(40, app.Screen.Width - 6);
        Height = Math.Max(10, app.Screen.Height - 4);

        _list = new ListView { X = 0, Y = 0, Width = Dim.Fill(), Height = Dim.Fill(2) };
        _list.SetSource(_rows);
        _status = new Label { X = 0, Y = Pos.AnchorEnd(1), Width = Dim.Fill() };
        Add(_list, _status);

        AddButton(new Button { Title = "_Quit" });

        _stop = new Button { Title = "_Stop" };
        _stop.Accepting += (_, e) =>
        {
            e.Handled = true;
            _cts.Cancel();
        };
        AddButton(_stop);

        AddButton(new Button { Title = "_Again" });

        Button view = new() { Title = "_View" };
        view.Accepting += (_, e) =>
        {
            e.Handled = true;
            ViewSelected();
        };
        AddButton(view);

        // Last button = default: Enter on a result goes to it.
        AddButton(new Button { Title = "_Chdir" });
        _list.SetFocus();
    }

    public static (FindOutcome Outcome, SearchHit? Hit) Run(IApplication app, SearchOptions options)
    {
        using FindResultsDialog dialog = new(app, options);
        dialog.Start(app);
        app.Run(dialog);
        dialog.StopWorker();

        FindOutcome outcome = dialog.Result switch
        {
            ButtonGoTo when dialog.SelectedHit() is not null => FindOutcome.GoTo,
            ButtonAgain => FindOutcome.Again,
            _ => FindOutcome.Quit,
        };

        return (outcome, outcome == FindOutcome.GoTo ? dialog.SelectedHit() : null);
    }

    protected override bool OnKeyDown(Key key)
    {
        if (key == Key.F3)
        {
            ViewSelected();
            return true;
        }

        if (key == Key.Esc)
        {
            Result = ButtonQuit;
            App?.RequestStop(this);
            return true;
        }

        return base.OnKeyDown(key);
    }

    private void Start(IApplication app)
    {
        _worker = Task.Run(() =>
        {
            try
            {
                FileSearch.Search(_options, _incoming.Enqueue, d => _currentDirectory = d, _cts.Token);
            }
            finally
            {
                _finished = true;
            }
        });

        _timer = app.AddTimeout(TimeSpan.FromMilliseconds(100), () =>
        {
            Drain();
            return !_finished || !_incoming.IsEmpty;
        });
    }

    /// <summary>Moves new hits from the worker into the list (UI thread only).</summary>
    private void Drain()
    {
        bool first = _rows.Count == 0;
        while (_incoming.TryDequeue(out SearchHit? hit))
        {
            _hits.Add(hit);
            _rows.Add(Describe(hit));
        }

        if (first && _rows.Count > 0)
        {
            _list.SelectedItem = 0;
        }

        string state = _finished
            ? _cts.IsCancellationRequested ? "Stopped" : "Finished"
            : "Searching " + Formatting.Fit(_currentDirectory, Math.Max(10, Viewport.Width - 30)).TrimEnd();
        _status.Text = $"{_hits.Count} found. {state}";
        _stop.Enabled = !_finished;
    }

    private string Describe(SearchHit hit)
    {
        string relative = Path.GetRelativePath(_options.StartDirectory, hit.FullPath);
        if (hit.IsDirectory)
        {
            return relative + Path.DirectorySeparatorChar;
        }

        return hit.LineText is null ? relative : $"{relative}:{hit.LineNumber}: {hit.LineText}";
    }

    private SearchHit? SelectedHit() =>
        _list.SelectedItem is int i && i >= 0 && i < _hits.Count ? _hits[i] : null;

    private void ViewSelected()
    {
        if (SelectedHit() is not { IsDirectory: false } hit || App is null)
        {
            return;
        }

        try
        {
            App.Run(ViewerWindow.FromFile(hit.FullPath, Math.Max(1, hit.LineNumber)));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            Dialogs.Error(App, "View", ex.Message);
        }
    }

    private void StopWorker()
    {
        _cts.Cancel();
        try
        {
            _worker?.Wait(TimeSpan.FromSeconds(5));
        }
        catch (AggregateException)
        {
            // The search reports its own problems; nothing to add when closing.
        }
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            if (_timer is not null)
            {
                App?.RemoveTimeout(_timer);
                _timer = null;
            }

            _cts.Dispose();
        }

        base.Dispose(disposing);
    }
}
