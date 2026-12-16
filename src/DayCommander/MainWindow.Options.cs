using DayCommander.Core;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>The Options menu and saving of settings.</summary>
internal sealed partial class MainWindow
{
    private MenuBarItem OptionsMenu() => new("_Options",
    [
        Item("_Configuration...", null, ShowConfiguration),
        Item("C_onfirmation...", null, ShowConfirmation),
        Item("_Editor...", null, ChooseEditor),
        Item("S_kin...", null, ChooseSkin),
        new Terminal.Gui.Views.Line(),
        Item("_Save setup", null, () => SaveSetup(showConfirmation: true)),
    ]);

    private void ShowConfiguration()
    {
        bool[]? values = Dialogs.Checkboxes(App!, "Configuration",
        [
            ("_Auto save setup on exit", _settings.AutoSaveSetup),
            ("_Remember directories on exit", _settings.RememberDirectories),
        ]);

        if (values is null)
        {
            return;
        }

        _settings.AutoSaveSetup = values[0];
        _settings.RememberDirectories = values[1];
        SaveSettingsOnly();
    }

    private void ShowConfirmation()
    {
        bool[]? values = Dialogs.Checkboxes(App!, "Confirmation",
        [
            ("Confirm _delete", _settings.ConfirmDelete),
            ("Confirm _overwrite", _settings.ConfirmOverwrite),
            ("Confirm _quit", _settings.ConfirmQuit),
        ]);

        if (values is null)
        {
            return;
        }

        _settings.ConfirmDelete = values[0];
        _settings.ConfirmOverwrite = values[1];
        _settings.ConfirmQuit = values[2];
        SaveSettingsOnly();
    }

    private void ChooseEditor()
    {
        string? editor = Dialogs.Input(
            App!,
            "Editor",
            "Program for F4 (empty = %EDITOR% or Notepad):",
            _settings.Editor ?? string.Empty);

        if (editor is null)
        {
            return;
        }

        _settings.Editor = string.IsNullOrWhiteSpace(editor) ? null : editor.Trim();
        SaveSettingsOnly();
    }

    private void ChooseSkin()
    {
        if (SkinDialog.Choose(App!, _store.SkinsDirectory, Theme.Current) is not { } skin)
        {
            return;
        }

        _settings.Skin = skin.Id;
        SaveSettingsOnly();
    }

    /// <summary>Options > Save setup (and auto save on exit): panels plus all options.</summary>
    private void SaveSetup(bool showConfirmation)
    {
        _settings.Left.CaptureFrom(_left.State);
        _settings.Right.CaptureFrom(_right.State);

        if (TrySave() && showConfirmation)
        {
            Dialogs.Info(App!, "Save setup", $"Setup saved to\n{_store.FilePath}");
        }
    }

    /// <summary>
    /// Saves a changed option right away, without touching the remembered panels
    /// (those are saved by Save setup or on exit).
    /// </summary>
    private void SaveSettingsOnly()
    {
        AppSettings onDisk = _store.Load();
        _settings.Left = onDisk.Left;
        _settings.Right = onDisk.Right;
        TrySave();
    }

    private bool TrySave()
    {
        try
        {
            _store.Save(_settings);
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            Dialogs.Error(App!, "Settings", $"Cannot save {_store.FilePath}:\n{ex.Message}");
            return false;
        }
    }
}
