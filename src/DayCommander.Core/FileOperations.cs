namespace DayCommander.Core;

public sealed record OperationProgress(string CurrentItem, int ItemsDone, int ItemsTotal);

public sealed class OperationResult
{
    public int Succeeded { get; set; }

    public List<string> Errors { get; } = [];

    public bool HasErrors => Errors.Count > 0;
}

/// <summary>Copy / move / delete / mkdir operations working on whole directory trees.</summary>
public static class FileOperations
{
    public static OperationResult Copy(
        IEnumerable<FileEntry> sources,
        string destinationDirectory,
        bool overwrite = false,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default)
        => Transfer(sources, destinationDirectory, move: false, overwrite, progress, cancellationToken);

    public static OperationResult Move(
        IEnumerable<FileEntry> sources,
        string destinationDirectory,
        bool overwrite = false,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default)
        => Transfer(sources, destinationDirectory, move: true, overwrite, progress, cancellationToken);

    public static OperationResult Delete(
        IEnumerable<FileEntry> targets,
        IProgress<OperationProgress>? progress = null,
        CancellationToken cancellationToken = default)
    {
        var result = new OperationResult();
        var list = targets.Where(t => !t.IsParentLink).ToList();

        for (int i = 0; i < list.Count; i++)
        {
            cancellationToken.ThrowIfCancellationRequested();
            FileEntry t = list[i];
            progress?.Report(new OperationProgress(t.Name, i, list.Count));

            try
            {
                if (t.IsDirectory)
                {
                    ClearReadOnly(t.FullPath);
                    Directory.Delete(t.FullPath, recursive: true);
                }
                else
                {
                    File.SetAttributes(t.FullPath, FileAttributes.Normal);
                    File.Delete(t.FullPath);
                }

                result.Succeeded++;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                result.Errors.Add($"{t.Name}: {ex.Message}");
            }
        }

        return result;
    }

    public static string CreateDirectory(string parent, string name)
    {
        if (string.IsNullOrWhiteSpace(name))
        {
            throw new ArgumentException("Directory name cannot be empty.", nameof(name));
        }

        string path = Path.GetFullPath(Path.Combine(parent, name.Trim()));
        Directory.CreateDirectory(path);
        return path;
    }

    public static void Rename(FileEntry entry, string newName)
    {
        string parent = Path.GetDirectoryName(entry.FullPath)!;
        string target = Path.Combine(parent, newName);

        if (entry.IsDirectory)
        {
            Directory.Move(entry.FullPath, target);
        }
        else
        {
            File.Move(entry.FullPath, target);
        }
    }

    private static OperationResult Transfer(
        IEnumerable<FileEntry> sources,
        string destinationDirectory,
        bool move,
        bool overwrite,
        IProgress<OperationProgress>? progress,
        CancellationToken cancellationToken)
    {
        var result = new OperationResult();
        var list = sources.Where(s => !s.IsParentLink).ToList();
        string destRoot = Path.GetFullPath(destinationDirectory);

        for (int i = 0; i < list.Count; i++)
        {
            cancellationToken.ThrowIfCancellationRequested();
            FileEntry src = list[i];
            progress?.Report(new OperationProgress(src.Name, i, list.Count));
            string target = Path.Combine(destRoot, src.Name);

            try
            {
                if (PathsEqual(src.FullPath, target))
                {
                    throw new IOException("Source and destination are the same.");
                }

                if (src.IsDirectory && IsSubPathOf(target, src.FullPath))
                {
                    throw new IOException("Cannot copy or move a directory into itself.");
                }

                if (src.IsDirectory)
                {
                    if (move && !Directory.Exists(target) && SameVolume(src.FullPath, destRoot))
                    {
                        Directory.Move(src.FullPath, target);
                    }
                    else
                    {
                        CopyDirectory(src.FullPath, target, overwrite, cancellationToken);
                        if (move)
                        {
                            ClearReadOnly(src.FullPath);
                            Directory.Delete(src.FullPath, recursive: true);
                        }
                    }
                }
                else if (move)
                {
                    File.Move(src.FullPath, target, overwrite);
                }
                else
                {
                    File.Copy(src.FullPath, target, overwrite);
                }

                result.Succeeded++;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                result.Errors.Add($"{src.Name}: {ex.Message}");
            }
        }

        return result;
    }

    private static void CopyDirectory(string source, string target, bool overwrite, CancellationToken ct)
    {
        Directory.CreateDirectory(target);

        foreach (string file in Directory.EnumerateFiles(source))
        {
            ct.ThrowIfCancellationRequested();
            File.Copy(file, Path.Combine(target, Path.GetFileName(file)), overwrite);
        }

        foreach (string dir in Directory.EnumerateDirectories(source))
        {
            CopyDirectory(dir, Path.Combine(target, Path.GetFileName(dir)), overwrite, ct);
        }
    }

    private static void ClearReadOnly(string directory)
    {
        foreach (string file in Directory.EnumerateFiles(directory, "*", SearchOption.AllDirectories))
        {
            FileAttributes attrs = File.GetAttributes(file);
            if ((attrs & FileAttributes.ReadOnly) != 0)
            {
                File.SetAttributes(file, attrs & ~FileAttributes.ReadOnly);
            }
        }
    }

    private static StringComparison PathComparison =>
        OperatingSystem.IsWindows() || OperatingSystem.IsMacOS() ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal;

    private static bool PathsEqual(string a, string b) =>
        string.Equals(Path.GetFullPath(a).TrimEnd(Path.DirectorySeparatorChar), Path.GetFullPath(b).TrimEnd(Path.DirectorySeparatorChar), PathComparison);

    private static bool IsSubPathOf(string candidate, string parent)
    {
        string p = Path.GetFullPath(parent).TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
        return Path.GetFullPath(candidate).StartsWith(p, PathComparison);
    }

    private static bool SameVolume(string a, string b) =>
        string.Equals(Path.GetPathRoot(Path.GetFullPath(a)), Path.GetPathRoot(Path.GetFullPath(b)), PathComparison);
}
