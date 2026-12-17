namespace DayCommander.Core;

/// <summary>
/// Command history, like mc's: the panel command line (Alt+P / Alt+N / Alt+H) and the Ctrl+O
/// console (Up / Down) share it, and it is kept in a file between sessions.
/// </summary>
public sealed class CommandHistory
{
    /// <summary>How many commands are kept.</summary>
    public const int Limit = 200;

    private readonly List<string> _items;
    private readonly string? _file;

    // While browsing: the index shown now (Items.Count = the line being typed).
    private int? _pos;

    // What was typed before browsing started, given back after the newest entry.
    private string _draft = string.Empty;

    public CommandHistory(IEnumerable<string>? items = null, string? file = null)
    {
        _items = items?.ToList() ?? [];
        _file = file;
        Trim();
    }

    /// <summary>Loads the history from <paramref name="file"/> (one command per line); a missing or unreadable file is an empty history.</summary>
    public static CommandHistory Load(string file)
    {
        List<string> items = [];
        try
        {
            if (File.Exists(file))
            {
                items = File.ReadAllLines(file).Select(l => l.TrimEnd()).Where(l => l.Length > 0).ToList();
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // An unreadable history is not worth stopping for.
        }

        return new CommandHistory(items, file);
    }

    public IReadOnlyList<string> Items => _items;

    /// <summary>
    /// Adds a command that was run. A repeat moves to the end instead of being stored twice.
    /// Saves the file at once, so a crash does not lose it. Returns a save error, if any.
    /// </summary>
    public string? Push(string command)
    {
        Reset();
        command = command.Trim();
        if (command.Length == 0)
        {
            return null;
        }

        _items.Remove(command);
        _items.Add(command);
        Trim();
        return Save();
    }

    /// <summary>Stops browsing (after a command ran or the line was cleared).</summary>
    public void Reset()
    {
        _pos = null;
        _draft = string.Empty;
    }

    /// <summary>The older entry, starting from the line being typed (<paramref name="current"/>); null when there is none.</summary>
    public string? Older(string current)
    {
        int pos;
        if (_pos is { } p)
        {
            pos = p;
        }
        else
        {
            _draft = current;
            pos = _items.Count;
        }

        if (pos == 0)
        {
            return null;
        }

        _pos = pos - 1;
        return _items[pos - 1];
    }

    /// <summary>The newer entry; after the newest one, the line typed before browsing. Null when not browsing.</summary>
    public string? Newer()
    {
        if (_pos is not { } pos)
        {
            return null;
        }

        if (pos + 1 < _items.Count)
        {
            _pos = pos + 1;
            return _items[pos + 1];
        }

        string draft = _draft;
        Reset();
        return draft;
    }

    private void Trim()
    {
        if (_items.Count > Limit)
        {
            _items.RemoveRange(0, _items.Count - Limit);
        }
    }

    private string? Save()
    {
        if (_file is null)
        {
            return null;
        }

        try
        {
            if (Path.GetDirectoryName(_file) is { Length: > 0 } dir)
            {
                Directory.CreateDirectory(dir);
            }

            string temp = _file + ".tmp";
            File.WriteAllText(temp, string.Join('\n', _items) + "\n");
            File.Move(temp, _file, overwrite: true);
            return null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return ex.Message;
        }
    }
}
