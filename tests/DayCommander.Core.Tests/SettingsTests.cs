namespace DayCommander.Core.Tests;

public class SettingsTests
{
    [Fact]
    public void Missing_file_gives_defaults()
    {
        using var t = new TempDir();
        var store = new SettingsStore(Path.Combine(t.Path, "none", "settings.json"));

        AppSettings s = store.Load();

        Assert.True(s.ConfirmDelete);
        Assert.True(s.AutoSaveSetup);
        Assert.Null(store.LoadError);
    }

    [Fact]
    public void Round_trips_all_values()
    {
        using var t = new TempDir();
        var store = new SettingsStore(Path.Combine(t.Path, "cfg", "settings.json"));
        var s = new AppSettings
        {
            AutoSaveSetup = false,
            RememberDirectories = false,
            ConfirmDelete = false,
            ConfirmOverwrite = false,
            ConfirmQuit = false,
            Editor = @"C:\Program Files\Notepad++\notepad++.exe",
            Skin = "dark",
            Left = { Path = "/left", SortMode = SortMode.Size, SortDescending = true, ShowHidden = false },
            Right = { Path = "/right", SortMode = SortMode.Extension },
        };

        store.Save(s);
        AppSettings loaded = store.Load();

        Assert.False(loaded.AutoSaveSetup);
        Assert.False(loaded.RememberDirectories);
        Assert.False(loaded.ConfirmDelete);
        Assert.False(loaded.ConfirmOverwrite);
        Assert.False(loaded.ConfirmQuit);
        Assert.Equal(s.Editor, loaded.Editor);
        Assert.Equal("dark", loaded.Skin);
        Assert.Equal("/left", loaded.Left.Path);
        Assert.Equal(SortMode.Size, loaded.Left.SortMode);
        Assert.True(loaded.Left.SortDescending);
        Assert.False(loaded.Left.ShowHidden);
        Assert.Equal(SortMode.Extension, loaded.Right.SortMode);
        Assert.Contains("\"Size\"", File.ReadAllText(store.FilePath)); // enums stored as names
        Assert.False(File.Exists(store.FilePath + ".tmp"));
    }

    [Fact]
    public void Broken_file_gives_defaults_and_an_error()
    {
        using var t = new TempDir();
        string path = t.File("settings.json", "{ this is not json");
        var store = new SettingsStore(path);

        AppSettings s = store.Load();

        Assert.True(s.ConfirmQuit);
        Assert.NotNull(store.LoadError);
        Assert.Equal("{ this is not json", File.ReadAllText(path + ".bak"));
    }

    [Fact]
    public void Partial_file_keeps_defaults_for_missing_values()
    {
        using var t = new TempDir();
        string path = t.File("settings.json", """
            {
              // comments and trailing commas are fine
              "ConfirmQuit": false,
              "Left": null,
            }
            """);

        AppSettings s = new SettingsStore(path).Load();

        Assert.False(s.ConfirmQuit);
        Assert.True(s.ConfirmDelete);
        Assert.NotNull(s.Left);
    }

    [Fact]
    public void Panel_settings_capture_and_apply()
    {
        using var t = new TempDir();
        var state = new PanelState(t.Path) { SortMode = SortMode.Time, SortDescending = true, ShowHidden = false };
        var saved = new PanelSettings();

        saved.CaptureFrom(state);
        var restored = new PanelState(t.Path);
        saved.ApplyTo(restored);

        Assert.Equal(Path.GetFullPath(t.Path), saved.Path);
        Assert.Equal(SortMode.Time, restored.SortMode);
        Assert.True(restored.SortDescending);
        Assert.False(restored.ShowHidden);
    }
}
