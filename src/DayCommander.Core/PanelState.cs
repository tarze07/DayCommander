namespace DayCommander.Core;

public enum SortMode
{
    Name,
    Extension,
    Size,
    Time,
}

/// <summary>
/// UI-independent state of one file panel: current directory, listing, cursor and selection.
/// </summary>
public sealed class PanelState
{
    private readonly HashSet<string> _selected = new(StringComparer.OrdinalIgnoreCase);
    private List<FileEntry> _entries = [];

    public PanelState(string path)
    {
        CurrentPath = Path.GetFullPath(path);
    }

    public string CurrentPath { get; private set; }

    public IReadOnlyList<FileEntry> Entries => _entries;

    public int CursorIndex { get; private set; }

    public SortMode SortMode { get; set; } = SortMode.Name;

    public bool SortDescending { get; set; }

    public bool ShowHidden { get; set; } = true;

    /// <summary>Wildcard mask for files (e.g. "*.cs"); directories are always listed. Null or "*" shows all.</summary>
    public string? Filter { get; set; }

    /// <summary>Error from the last refresh (e.g. access denied), or null.</summary>
    public string? LastError { get; private set; }

    public FileEntry? Current => CursorIndex >= 0 && CursorIndex < _entries.Count ? _entries[CursorIndex] : null;

    public IReadOnlyCollection<string> SelectedNames => _selected;

    public bool IsSelected(FileEntry entry) => _selected.Contains(entry.Name);

    /// <summary>Entries an operation should act on: the selection, or the entry under the cursor.</summary>
    public IReadOnlyList<FileEntry> GetOperationTargets()
    {
        if (_selected.Count > 0)
        {
            return _entries.Where(e => _selected.Contains(e.Name)).ToList();
        }

        return Current is { IsParentLink: false } current ? [current] : [];
    }

    public void Refresh(string? keepCursorOn = null)
    {
        string? target = keepCursorOn ?? Current?.Name;
        LastError = null;
        var list = new List<FileEntry>();

        try
        {
            var dir = new DirectoryInfo(CurrentPath);
            var children = dir.EnumerateFileSystemInfos("*", new EnumerationOptions
            {
                IgnoreInaccessible = true,
                AttributesToSkip = ShowHidden ? 0 : FileAttributes.Hidden | FileAttributes.System,
            }).Select(FileEntry.FromInfo)
              .Where(e => e.IsDirectory || string.IsNullOrEmpty(Filter) || Wildcard.IsMatch(e.Name, Filter));

            list.AddRange(Sort(children));
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or IOException or System.Security.SecurityException)
        {
            LastError = ex.Message;
        }

        string? parent = Path.GetDirectoryName(CurrentPath);
        if (parent is not null)
        {
            list.Insert(0, FileEntry.ParentLink(parent));
        }

        _entries = list;
        _selected.RemoveWhere(name => !_entries.Any(e => string.Equals(e.Name, name, StringComparison.OrdinalIgnoreCase)));

        int idx = target is null ? -1 : _entries.FindIndex(e => string.Equals(e.Name, target, StringComparison.OrdinalIgnoreCase));
        SetCursor(idx >= 0 ? idx : Math.Min(CursorIndex, _entries.Count - 1));
    }

    private IEnumerable<FileEntry> Sort(IEnumerable<FileEntry> entries)
    {
        IComparer<string> names = StringComparer.OrdinalIgnoreCase;
        IOrderedEnumerable<FileEntry> dirsFirst = entries.OrderByDescending(e => e.IsDirectory);

        IOrderedEnumerable<FileEntry> sorted = (SortMode, SortDescending) switch
        {
            (SortMode.Extension, false) => dirsFirst.ThenBy(e => e.Extension, names).ThenBy(e => e.Name, names),
            (SortMode.Extension, true) => dirsFirst.ThenByDescending(e => e.Extension, names).ThenBy(e => e.Name, names),
            (SortMode.Size, false) => dirsFirst.ThenBy(e => e.Size).ThenBy(e => e.Name, names),
            (SortMode.Size, true) => dirsFirst.ThenByDescending(e => e.Size).ThenBy(e => e.Name, names),
            (SortMode.Time, false) => dirsFirst.ThenBy(e => e.LastWriteTime).ThenBy(e => e.Name, names),
            (SortMode.Time, true) => dirsFirst.ThenByDescending(e => e.LastWriteTime).ThenBy(e => e.Name, names),
            (_, true) => dirsFirst.ThenByDescending(e => e.Name, names),
            _ => dirsFirst.ThenBy(e => e.Name, names),
        };

        return sorted;
    }

    public void SetCursor(int index)
    {
        CursorIndex = _entries.Count == 0 ? 0 : Math.Clamp(index, 0, _entries.Count - 1);
    }

    public void MoveCursor(int delta) => SetCursor(CursorIndex + delta);

    /// <summary>Puts the cursor on the entry with this name. Returns false if it is not listed.</summary>
    public bool FocusEntry(string name)
    {
        int i = _entries.FindIndex(e => string.Equals(e.Name, name, StringComparison.OrdinalIgnoreCase));
        if (i < 0)
        {
            return false;
        }

        SetCursor(i);
        return true;
    }

    /// <summary>Changes directory. Returns false (and keeps the old directory) if it cannot be listed.</summary>
    /// <summary>Raised after <see cref="CurrentPath"/> has changed.</summary>
    public event EventHandler? DirectoryChanged;

    public bool ChangeDirectory(string path)
    {
        string full = Path.GetFullPath(path);
        if (!Directory.Exists(full))
        {
            LastError = $"Directory not found: {full}";
            return false;
        }

        string previous = CurrentPath;
        bool goingUp = previous.StartsWith(full, StringComparison.OrdinalIgnoreCase) && previous.Length > full.Length;

        CurrentPath = full;
        _selected.Clear();
        CursorIndex = 0;

        // When going up, put the cursor on the directory we came from (like mc / Norton Commander).
        Refresh(goingUp ? Path.GetFileName(previous.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar)) : null);

        if (!goingUp && _entries.Count > 0)
        {
            SetCursor(0);
        }

        if (!string.Equals(previous, full, StringComparison.Ordinal))
        {
            DirectoryChanged?.Invoke(this, EventArgs.Empty);
        }

        return true;
    }

    /// <summary>Enters the directory under the cursor. Returns true if the cursor was on a directory.</summary>
    public bool EnterCurrent()
    {
        if (Current is not { IsDirectory: true } entry)
        {
            return false;
        }

        ChangeDirectory(entry.FullPath);
        return true;
    }

    public void GoToParent()
    {
        string? parent = Path.GetDirectoryName(CurrentPath);
        if (parent is not null)
        {
            ChangeDirectory(parent);
        }
    }

    public void ToggleSelection(FileEntry entry)
    {
        if (entry.IsParentLink)
        {
            return;
        }

        if (!_selected.Remove(entry.Name))
        {
            _selected.Add(entry.Name);
        }
    }

    /// <summary>Selects (or deselects) files matching a wildcard pattern such as "*.txt".</summary>
    public int SelectByPattern(string pattern, bool select = true)
    {
        int count = 0;
        foreach (FileEntry e in _entries.Where(e => !e.IsParentLink && Wildcard.IsMatch(e.Name, pattern)))
        {
            bool changed = select ? _selected.Add(e.Name) : _selected.Remove(e.Name);
            if (changed)
            {
                count++;
            }
        }

        return count;
    }

    public void InvertSelection()
    {
        foreach (FileEntry e in _entries.Where(e => !e.IsParentLink && !e.IsDirectory))
        {
            ToggleSelection(e);
        }
    }

    public void ClearSelection() => _selected.Clear();

    /// <summary>Selects the given entry names (used by directory comparison).</summary>
    public void Select(IEnumerable<string> names)
    {
        foreach (string name in names)
        {
            if (_entries.Any(e => !e.IsParentLink && string.Equals(e.Name, name, StringComparison.OrdinalIgnoreCase)))
            {
                _selected.Add(name);
            }
        }
    }

    /// <summary>Shows a calculated total size for a directory entry (until the next refresh).</summary>
    public void SetDirectorySize(string name, long size)
    {
        int i = _entries.FindIndex(e => e.IsDirectory && !e.IsParentLink && string.Equals(e.Name, name, StringComparison.OrdinalIgnoreCase));
        if (i >= 0)
        {
            _entries[i] = _entries[i] with { Size = size, SizeCalculated = true };
        }
    }

    public long SelectedBytes => _entries.Where(IsSelected).Sum(e => e.Size);
}
