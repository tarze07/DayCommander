using System.Text.Json;
using System.Text.Json.Serialization;

namespace DayCommander.Core;

/// <summary>What one panel remembers between sessions.</summary>
public sealed class PanelSettings
{
    public string? Path { get; set; }

    public SortMode SortMode { get; set; } = SortMode.Name;

    public bool SortDescending { get; set; }

    public bool ShowHidden { get; set; } = true;

    public void CaptureFrom(PanelState state)
    {
        Path = state.CurrentPath;
        SortMode = state.SortMode;
        SortDescending = state.SortDescending;
        ShowHidden = state.ShowHidden;
    }

    public void ApplyTo(PanelState state)
    {
        state.SortMode = SortMode;
        state.SortDescending = SortDescending;
        state.ShowHidden = ShowHidden;
    }
}

/// <summary>User settings, stored as JSON. Unknown or missing values fall back to the defaults.</summary>
public sealed class AppSettings
{
    // Options > Configuration
    /// <summary>Save panels (directories, sorting, hidden files) automatically on exit.</summary>
    public bool AutoSaveSetup { get; set; } = true;

    /// <summary>Start in the directories that were open on exit (when no paths are given on the command line).</summary>
    public bool RememberDirectories { get; set; } = true;

    // Options > Confirmation
    public bool ConfirmDelete { get; set; } = true;

    public bool ConfirmOverwrite { get; set; } = true;

    public bool ConfirmQuit { get; set; } = true;

    // Options > Editor
    /// <summary>Program for F4; empty means %EDITOR% or Notepad.</summary>
    public string? Editor { get; set; }

    // Options > Skin
    /// <summary>Skin id: a built-in one ("classic", "dark", ...) or a file name from the skins directory.</summary>
    public string Skin { get; set; } = "classic";

    public PanelSettings Left { get; set; } = new();

    public PanelSettings Right { get; set; } = new();
}

/// <summary>Loads and saves <see cref="AppSettings"/>. A missing or broken file never stops the program.</summary>
public sealed class SettingsStore
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        Converters = { new JsonStringEnumConverter() },
        ReadCommentHandling = JsonCommentHandling.Skip,
        AllowTrailingCommas = true,
    };

    public SettingsStore(string filePath)
    {
        FilePath = filePath;
    }

    public string FilePath { get; }

    /// <summary>Directory for the user's own skins (*.json), next to the settings file.</summary>
    public string SkinsDirectory => System.IO.Path.Combine(System.IO.Path.GetDirectoryName(FilePath) ?? ".", "skins");

    /// <summary>The command history file, next to the settings.</summary>
    public string HistoryFile => System.IO.Path.Combine(System.IO.Path.GetDirectoryName(FilePath) ?? ".", "history.txt");

    /// <summary>%APPDATA%\DayCommander\settings.json on Windows, ~/.config/DayCommander/settings.json elsewhere.</summary>
    public static SettingsStore Default()
    {
        // DoNotVerify: on Linux the folder (~/.config) may not exist yet, and the default option
        // would then return an empty string. Save() creates the directory.
        string dir = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData, Environment.SpecialFolderOption.DoNotVerify);
        if (string.IsNullOrEmpty(dir))
        {
            dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".config");
        }

        return new SettingsStore(Path.Combine(dir, "DayCommander", "settings.json"));
    }

    /// <summary>Error from the last <see cref="Load"/>, e.g. invalid JSON; the defaults were used then.</summary>
    public string? LoadError { get; private set; }

    public AppSettings Load()
    {
        LoadError = null;
        if (!File.Exists(FilePath))
        {
            return new AppSettings();
        }

        try
        {
            AppSettings? settings = JsonSerializer.Deserialize<AppSettings>(File.ReadAllText(FilePath), JsonOptions);
            if (settings is null)
            {
                return new AppSettings();
            }

            settings.Left ??= new PanelSettings();
            settings.Right ??= new PanelSettings();
            return settings;
        }
        catch (Exception ex) when (ex is JsonException or IOException or UnauthorizedAccessException or NotSupportedException)
        {
            // Keep the broken file: the next save would otherwise replace hand edits with defaults.
            string backup = FilePath + ".bak";
            try
            {
                File.Copy(FilePath, backup, overwrite: true);
                LoadError = $"Cannot read {FilePath}: {ex.Message}\nA copy was kept as {backup}.";
            }
            catch (Exception copyError) when (copyError is IOException or UnauthorizedAccessException)
            {
                LoadError = $"Cannot read {FilePath}: {ex.Message}";
            }

            return new AppSettings();
        }
    }

    /// <summary>Writes the settings atomically (temporary file, then replace).</summary>
    public void Save(AppSettings settings)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(FilePath)!);
        string temp = FilePath + ".tmp";
        File.WriteAllText(temp, JsonSerializer.Serialize(settings, JsonOptions));
        File.Move(temp, FilePath, overwrite: true);
    }
}
