namespace DayCommander.Core;

/// <summary>One row in a file panel: a file, a directory, or the ".." link to the parent.</summary>
public sealed record FileEntry(
    string Name,
    string FullPath,
    bool IsDirectory,
    long Size,
    DateTime LastWriteTime,
    FileAttributes Attributes)
{
    public const string ParentName = "..";

    /// <summary>True when <see cref="Size"/> of a directory holds a calculated total.</summary>
    public bool SizeCalculated { get; init; }

    public bool IsParentLink => Name == ParentName;

    public bool IsHidden => (Attributes & FileAttributes.Hidden) != 0;

    public string Extension => IsDirectory ? string.Empty : Path.GetExtension(Name);

    public static FileEntry ParentLink(string parentPath) =>
        new(ParentName, parentPath, true, 0, DateTime.MinValue, FileAttributes.Directory);

    public static FileEntry FromInfo(FileSystemInfo info) => info switch
    {
        DirectoryInfo d => new FileEntry(d.Name, d.FullName, true, 0, d.LastWriteTime, d.Attributes),
        FileInfo f => new FileEntry(f.Name, f.FullName, false, f.Length, f.LastWriteTime, f.Attributes),
        _ => throw new ArgumentException($"Unsupported entry type: {info.GetType()}", nameof(info)),
    };
}
