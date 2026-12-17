using DayCommander.Core;
using Terminal.Gui.App;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>Small helpers around Terminal.Gui dialogs.</summary>
internal static class Dialogs
{
    /// <summary>Shows a single-line input dialog. Returns null when cancelled.</summary>
    public static string? Input(IApplication app, string title, string prompt, string initial)
    {
        int width = Math.Clamp(Math.Max(prompt.Length, initial.Length) + 8, 40, Math.Max(40, app.Screen.Width - 10));

        using Dialog dialog = new() { Title = title, Width = width };

        Label label = new() { Text = prompt, X = 1, Y = 0 };
        TextField field = new() { Text = initial, X = 1, Y = 1, Width = Dim.Fill(1) };

        dialog.Add(label, field);
        dialog.AddButton(new Button { Title = "_Cancel" });
        dialog.AddButton(new Button { Title = "_OK" });
        field.SetFocus();

        app.Run(dialog);
        return dialog.Result == 1 ? field.Text : null;
    }

    public static bool Confirm(IApplication app, string title, string message)
    {
        int? choice = MessageBox.Query(app, title, message, "_No", "_Yes");
        return choice == 1;
    }

    public static void Error(IApplication app, string title, string message) =>
        MessageBox.ErrorQuery(app, title, message, "_OK");

    public static void Info(IApplication app, string title, string message) =>
        MessageBox.Query(app, title, message, "_OK");

    /// <summary>Shows a list of choices; returns the chosen index or null.</summary>
    public static int? Choose(IApplication app, string title, IReadOnlyList<string> items, int selected = 0)
    {
        if (items.Count == 0)
        {
            return null;
        }

        int width = Math.Min(app.Screen.Width - 4, Math.Max(30, items.Max(i => i.Length) + 6));
        int height = Math.Min(app.Screen.Height - 4, items.Count + 4);

        using Dialog dialog = new() { Title = title, Width = width, Height = height + 2 };
        ListView list = new() { X = 0, Y = 0, Width = Dim.Fill(), Height = Dim.Fill() };
        list.SetSource(new System.Collections.ObjectModel.ObservableCollection<string>(items));
        list.SelectedItem = Math.Clamp(selected, 0, items.Count - 1); // a new ListView starts with no row selected

        dialog.Add(list);
        dialog.AddButton(new Button { Title = "_Cancel" });
        dialog.AddButton(new Button { Title = "_OK" });
        list.SetFocus();

        // Enter on a row accepts the dialog like the default (last) button, so both end with Result == 1.
        app.Run(dialog);
        return dialog.Result == 1 ? list.SelectedItem : null;
    }

    /// <summary>A dialog of check boxes. Returns the new values, or null when cancelled.</summary>
    public static bool[]? Checkboxes(IApplication app, string title, IReadOnlyList<(string Label, bool Value)> items)
    {
        int width = Math.Min(app.Screen.Width - 4, Math.Max(36, items.Max(i => i.Label.Length) + 10));
        using Dialog dialog = new() { Title = title, Width = width };

        var boxes = new List<CheckBox>();
        for (int i = 0; i < items.Count; i++)
        {
            CheckBox box = new()
            {
                X = 1,
                Y = i,
                Text = items[i].Label,
                Value = items[i].Value ? CheckState.Checked : CheckState.UnChecked,
            };
            boxes.Add(box);
            dialog.Add(box);
        }

        dialog.AddButton(new Button { Title = "_Cancel" });
        dialog.AddButton(new Button { Title = "_OK" });
        boxes[0].SetFocus();

        app.Run(dialog);
        return dialog.Result == 1 ? boxes.Select(b => b.Value == CheckState.Checked).ToArray() : null;
    }

    public static void ShowResult(IApplication app, string operation, OperationResult result)
    {
        if (result.Cancelled && !result.HasErrors)
        {
            string skipped = result.Skipped > 0 ? $" ({result.Skipped} skipped)" : string.Empty;
            Info(app, operation, $"Stopped. {result.FilesProcessed} of {result.FilesTotal} file(s) were done{skipped}.\nNo partly copied file is left behind.");
            return;
        }

        if (!result.HasErrors)
        {
            return;
        }

        string details = string.Join("\n", result.Errors.Take(10));
        if (result.Errors.Count > 10)
        {
            details += $"\n... and {result.Errors.Count - 10} more";
        }

        string cancelled = result.Cancelled ? " (cancelled)" : string.Empty;
        string skippedNote = result.Skipped > 0 ? $", {result.Skipped} skipped" : string.Empty;
        Error(app, operation, $"{result.Succeeded} OK, {result.Errors.Count} failed{skippedNote}{cancelled}:\n\n{details}");
    }
}
