using System.Collections.ObjectModel;
using Terminal.Gui.App;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>
/// Options > Skin: a list of skins. Moving through the list previews the skin on the whole
/// screen; OK keeps it, Cancel / Esc goes back to the previous one.
/// </summary>
internal static class SkinDialog
{
    /// <summary>Returns the chosen skin (already applied), or null when cancelled.</summary>
    public static Skin? Choose(IApplication app, string skinsDirectory, Skin current)
    {
        List<string> errors = [];
        IReadOnlyList<Skin> skins = Skins.All(skinsDirectory, errors);

        int width = Math.Min(app.Screen.Width - 4, Math.Max(50, skinsDirectory.Length + 4));
        int listHeight = Math.Min(skins.Count, Math.Max(3, app.Screen.Height - 14));

        using Dialog dialog = new() { Title = "Skin", Width = width };
        ListView list = new() { X = 1, Y = 0, Width = Dim.Fill(1), Height = listHeight };
        list.SetSource(new ObservableCollection<string>(skins.Select(s => s.Name)));

        int start = Math.Max(0, skins.ToList().FindIndex(s => s.Id.Equals(current.Id, StringComparison.OrdinalIgnoreCase)));
        list.SelectedItem = start;
        list.ValueChanged += (_, e) =>
        {
            if (e.NewValue is int i && i >= 0 && i < skins.Count)
            {
                Theme.Apply(skins[i], app);
            }
        };

        string info = "Your own skins: *.json in\n" + skinsDirectory;
        if (errors.Count > 0)
        {
            info += "\n\nSkipped:\n" + string.Join("\n", errors.Take(3));
        }

        dialog.Add(list, new Label { X = 1, Y = listHeight + 1, Width = Dim.Fill(1), Text = info });
        dialog.AddButton(new Button { Title = "_Cancel" });
        dialog.AddButton(new Button { Title = "_OK" });
        list.SetFocus();

        app.Run(dialog);

        if (dialog.Result == 1 && list.SelectedItem is int chosen)
        {
            Theme.Apply(skins[chosen], app);
            return skins[chosen];
        }

        Theme.Apply(current, app);
        return null;
    }
}
