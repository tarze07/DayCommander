using System.Globalization;
using DayCommander.Core;
using Terminal.Gui.App;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>
/// Runs a file operation on a worker thread and shows its progress: current file, a bar for
/// the file and one for the whole job, speed and time left. Esc or Cancel stops it.
/// The dialog closes by itself when the operation ends.
/// </summary>
internal sealed class ProgressDialog : Dialog
{
    private static readonly TimeSpan RefreshInterval = TimeSpan.FromMilliseconds(100);

    private readonly OperationProgress _progress = new();
    private readonly CancellationTokenSource _cts = new();
    private readonly Func<OperationProgress, CancellationToken, OperationResult> _work;
    private readonly bool _showBytes;
    private readonly Label _file;
    private readonly ProgressBar _fileBar;
    private readonly ProgressBar _totalBar;
    private readonly Label _counts;
    private readonly Label _speed;
    private readonly Button _cancel;
    private volatile bool _finished;
    private object? _timer;

    private ProgressDialog(string title, bool showBytes, Func<OperationProgress, CancellationToken, OperationResult> work)
    {
        Title = title;
        Width = 64;
        _work = work;
        _showBytes = showBytes;

        _file = new Label { X = 1, Y = 0, Width = Dim.Fill(1), Text = "Preparing..." };
        _fileBar = new ProgressBar { X = 1, Y = 1, Width = Dim.Fill(1), Visible = showBytes };
        _totalBar = new ProgressBar { X = 1, Y = 3, Width = Dim.Fill(1) };
        _counts = new Label { X = 1, Y = 4, Width = Dim.Fill(1) };
        _speed = new Label { X = 1, Y = 5, Width = Dim.Fill(1) };
        Add(_file, _fileBar, new Label { X = 1, Y = 2, Text = "Total:" }, _totalBar, _counts, _speed);

        _cancel = new Button { Title = "_Cancel" };
        _cancel.Accepting += (_, e) =>
        {
            e.Handled = true; // keep the dialog open until the worker has really stopped
            RequestCancel();
        };
        AddButton(_cancel);
    }

    public OperationResult Outcome { get; private set; } = new();

    /// <summary>Shows the dialog, runs the operation and returns its result once it has ended.</summary>
    public static OperationResult Run(
        IApplication app,
        string title,
        bool showBytes,
        Func<OperationProgress, CancellationToken, OperationResult> work)
    {
        using ProgressDialog dialog = new(title, showBytes, work);
        dialog.Start(app);
        app.Run(dialog);
        dialog._cts.Dispose();
        return dialog.Outcome;
    }

    protected override bool OnKeyDown(Key key)
    {
        // Esc must not close the dialog under a running worker: turn it into Cancel.
        if (key == Key.Esc)
        {
            RequestCancel();
            return true;
        }

        return base.OnKeyDown(key);
    }

    private void Start(IApplication app)
    {
        Task.Run(() =>
        {
            try
            {
                Outcome = _work(_progress, _cts.Token);
            }
            catch (Exception ex)
            {
                // Unexpected failure: report it instead of losing it on the worker thread.
                Outcome = new OperationResult();
                Outcome.Errors.Add(ex.Message);
            }
            finally
            {
                _finished = true;
            }
        });

        // Poll the counters from the UI thread; also closes the dialog when the worker is done.
        _timer = app.AddTimeout(RefreshInterval, () =>
        {
            UpdateView();
            if (_finished)
            {
                app.RequestStop(this);
                return false;
            }

            return true;
        });
    }

    private void RequestCancel()
    {
        if (_finished || _cts.IsCancellationRequested)
        {
            return;
        }

        _cts.Cancel();
        _cancel.Title = "Stopping...";
        _cancel.Enabled = false;
    }

    private void UpdateView()
    {
        ProgressSnapshot s = _progress.Snapshot();

        _file.Text = Formatting.Fit(s.CurrentItem.Length > 0 ? s.CurrentItem : "Preparing...", Math.Max(10, Viewport.Width - 2)).TrimEnd();
        _fileBar.Fraction = (float)s.CurrentFileFraction;
        _totalBar.Fraction = (float)s.TotalFraction;

        _counts.Text = _showBytes
            ? $"Files {s.FilesDone}/{s.FilesTotal}   {Formatting.FormatBytes(s.BytesDone)} of {Formatting.FormatBytes(s.BytesTotal)}   {s.TotalFraction:P0}"
            : $"Files {s.FilesDone}/{s.FilesTotal}   {s.TotalFraction:P0}";

        if (_showBytes && s.BytesPerSecond > 0)
        {
            string eta = s.Remaining is { } r ? FormatDuration(r) : "--:--";
            _speed.Text = $"{Formatting.FormatBytes((long)s.BytesPerSecond)}/s   elapsed {FormatDuration(s.Elapsed)}   left {eta}";
        }
        else
        {
            _speed.Text = $"elapsed {FormatDuration(s.Elapsed)}";
        }
    }

    private static string FormatDuration(TimeSpan t) =>
        t.TotalHours >= 1
            ? t.ToString(@"h\:mm\:ss", CultureInfo.InvariantCulture)
            : t.ToString(@"mm\:ss", CultureInfo.InvariantCulture);

    protected override void Dispose(bool disposing)
    {
        if (disposing && _timer is not null)
        {
            App?.RemoveTimeout(_timer);
            _timer = null;
        }

        base.Dispose(disposing);
    }
}
