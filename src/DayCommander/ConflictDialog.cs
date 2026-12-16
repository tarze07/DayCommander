using System.Globalization;
using DayCommander.Core;
using Terminal.Gui.App;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>
/// The "File exists" question asked during copy/move, with mc's answers:
/// Yes, No, All, Older, None, Abort. Esc aborts.
/// </summary>
internal sealed class ConflictDialog : Dialog
{
    // Button order = index in Result. "No" is the default, so Enter never overwrites by accident.
    private static readonly (string Title, ConflictChoice Choice)[] Choices =
    [
        ("_Yes", ConflictChoice.Overwrite),
        ("_All", ConflictChoice.OverwriteAll),
        ("_Older", ConflictChoice.OverwriteOlder),
        ("Non_e", ConflictChoice.SkipAll),
        ("A_bort", ConflictChoice.Abort),
        ("_No", ConflictChoice.Skip),
    ];

    private ConflictDialog(FileConflict conflict)
    {
        Title = "File exists";
        Width = 72;

        string name = Path.GetFileName(conflict.TargetPath);
        string verdict = conflict.TargetTime < conflict.SourceTime ? "existing file is older"
            : conflict.TargetTime > conflict.SourceTime ? "existing file is NEWER"
            : "same date";

        Add(
            new Label { X = 1, Y = 0, Width = Dim.Fill(1), Text = $"Target file \"{Formatting.Fit(name, 50).TrimEnd()}\" already exists!" },
            new Label { X = 1, Y = 2, Text = $"New:       {Describe(conflict.SourceSize, conflict.SourceTime)}" },
            new Label { X = 1, Y = 3, Text = $"Existing:  {Describe(conflict.TargetSize, conflict.TargetTime)}" },
            new Label { X = 1, Y = 4, Text = $"           ({verdict})" },
            new Label { X = 1, Y = 6, Text = conflict.IsMove ? "Overwrite it with the moved file?" : "Overwrite it?" });

        Button? safe = null;
        foreach ((string title, ConflictChoice choice) in Choices)
        {
            Button button = new() { Title = title };
            AddButton(button);
            if (choice == ConflictChoice.Skip)
            {
                safe = button;
            }
        }

        // Enter presses the *focused* button, not the default one, so focus "No" explicitly:
        // pressing Enter must never overwrite a file.
        _safeButton = safe!;
    }

    private readonly Button _safeButton;

    protected override void OnIsRunningChanged(bool newIsRunning)
    {
        base.OnIsRunningChanged(newIsRunning);
        if (newIsRunning)
        {
            _safeButton.SetFocus();
        }
    }

    /// <summary>Shows the question; must run on the UI thread.</summary>
    public static ConflictChoice Ask(IApplication app, FileConflict conflict)
    {
        using ConflictDialog dialog = new(conflict);
        app.Run(dialog);

        // Esc (or closing the dialog any other way) means Abort, like in mc.
        return dialog.Result is int i && i >= 0 && i < Choices.Length ? Choices[i].Choice : ConflictChoice.Abort;
    }

    /// <summary>
    /// Asks from a worker thread: the question is shown on the UI thread and the worker waits
    /// for the answer. Any failure to ask counts as Abort, so nothing is overwritten by mistake.
    /// </summary>
    public static ConflictChoice AskFromWorker(IApplication app, FileConflict conflict)
    {
        var answer = new TaskCompletionSource<ConflictChoice>(TaskCreationOptions.RunContinuationsAsynchronously);
        app.Invoke(() =>
        {
            try
            {
                answer.SetResult(Ask(app, conflict));
            }
            catch (Exception)
            {
                answer.TrySetResult(ConflictChoice.Abort);
            }
        });

        return answer.Task.GetAwaiter().GetResult();
    }

    protected override bool OnKeyDown(Key key)
    {
        if (key == Key.Esc)
        {
            Result = null;
            App?.RequestStop(this);
            return true;
        }

        return base.OnKeyDown(key);
    }

    private static string Describe(long size, DateTime time) =>
        $"{size.ToString("N0", CultureInfo.CurrentCulture),15} B   {time:yyyy-MM-dd HH:mm:ss}";
}
