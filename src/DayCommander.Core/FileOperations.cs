namespace DayCommander.Core;

public sealed class OperationResult
{
    public int Succeeded { get; set; }

    public List<string> Errors { get; } = [];

    public bool HasErrors => Errors.Count > 0;

    /// <summary>True when the operation was stopped by the user before it finished.</summary>
    public bool Cancelled { get; set; }

    /// <summary>Files finished (copied, moved, deleted, or failed) out of <see cref="FilesTotal"/>.</summary>
    public int FilesProcessed { get; set; }

    public int FilesTotal { get; set; }
}

/// <summary>One item to copy or move and the full path it should end up at.</summary>
public sealed record TransferItem(FileEntry Source, string TargetPath);

/// <summary>
/// Copy / move / delete / mkdir operations on whole directory trees, with byte-level
/// progress reporting and cancellation. Safe to run on a worker thread.
/// </summary>
public static class FileOperations
{
    private const int BufferSize = 1024 * 1024;

    public static OperationResult Copy(
        IEnumerable<FileEntry> sources,
        string destinationDirectory,
        bool overwrite = false,
        OperationProgress? progress = null,
        CancellationToken cancellationToken = default)
        => Transfer(IntoDirectory(sources, destinationDirectory), move: false, overwrite, progress, cancellationToken);

    public static OperationResult Move(
        IEnumerable<FileEntry> sources,
        string destinationDirectory,
        bool overwrite = false,
        OperationProgress? progress = null,
        CancellationToken cancellationToken = default)
        => Transfer(IntoDirectory(sources, destinationDirectory), move: true, overwrite, progress, cancellationToken);

    /// <summary>
    /// Copies or moves each item to its own target path (used for "copy as new name").
    /// </summary>
    public static OperationResult Transfer(
        IReadOnlyList<TransferItem> items,
        bool move,
        bool overwrite = false,
        OperationProgress? progress = null,
        CancellationToken cancellationToken = default)
    {
        var result = new OperationResult();
        progress ??= new OperationProgress();

        (int files, long bytes) = Measure(items.Select(i => i.Source));
        progress.SetTotals(files, bytes);

        try
        {
            foreach (TransferItem item in items)
            {
                cancellationToken.ThrowIfCancellationRequested();
                FileEntry src = item.Source;
                string target = Path.GetFullPath(item.TargetPath);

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

                    int errorsBefore = result.Errors.Count;
                    if (src.IsDirectory)
                    {
                        TransferDirectory(src, target, move, overwrite, progress, result, cancellationToken);
                    }
                    else
                    {
                        TransferFile(src.FullPath, target, src.Size, move, overwrite, progress, cancellationToken);
                    }

                    if (result.Errors.Count == errorsBefore)
                    {
                        result.Succeeded++;
                    }
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                {
                    result.Errors.Add($"{src.Name}: {ex.Message}");
                    if (!src.IsDirectory)
                    {
                        progress.SkipFile(src.Size);
                    }
                }
            }
        }
        catch (OperationCanceledException)
        {
            result.Cancelled = true;
        }

        ProgressSnapshot final = progress.Snapshot();
        result.FilesProcessed = final.FilesDone;
        result.FilesTotal = final.FilesTotal;
        return result;
    }

    public static OperationResult Delete(
        IEnumerable<FileEntry> targets,
        OperationProgress? progress = null,
        CancellationToken cancellationToken = default)
    {
        var result = new OperationResult();
        var list = targets.Where(t => !t.IsParentLink).ToList();
        progress ??= new OperationProgress();
        (int files, _) = Measure(list);
        progress.SetTotals(files, 0);

        try
        {
            foreach (FileEntry t in list)
            {
                cancellationToken.ThrowIfCancellationRequested();

                try
                {
                    if (t.IsDirectory)
                    {
                        DeleteDirectory(t.FullPath, progress, cancellationToken);
                    }
                    else
                    {
                        DeleteFile(t.FullPath, progress);
                    }

                    result.Succeeded++;
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                {
                    result.Errors.Add($"{t.Name}: {ex.Message}");
                }
            }
        }
        catch (OperationCanceledException)
        {
            result.Cancelled = true;
        }

        ProgressSnapshot final = progress.Snapshot();
        result.FilesProcessed = final.FilesDone;
        result.FilesTotal = final.FilesTotal;
        return result;
    }

    /// <summary>Counts files and bytes under the given entries (directories recursively).</summary>
    public static (int Files, long Bytes) Measure(IEnumerable<FileEntry> entries)
    {
        int files = 0;
        long bytes = 0;

        foreach (FileEntry e in entries.Where(e => !e.IsParentLink))
        {
            if (!e.IsDirectory)
            {
                files++;
                bytes += e.Size;
                continue;
            }

            try
            {
                foreach (FileInfo f in new DirectoryInfo(e.FullPath).EnumerateFiles("*", new EnumerationOptions
                         {
                             RecurseSubdirectories = true,
                             IgnoreInaccessible = true,
                             AttributesToSkip = 0,
                         }))
                {
                    files++;
                    bytes += f.Length;
                }
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // Unreadable directory: the operation itself will report the error.
            }
        }

        return (files, bytes);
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

    private static List<TransferItem> IntoDirectory(IEnumerable<FileEntry> sources, string destinationDirectory)
    {
        string root = Path.GetFullPath(destinationDirectory);
        return sources.Where(s => !s.IsParentLink).Select(s => new TransferItem(s, Path.Combine(root, s.Name))).ToList();
    }

    private static void TransferDirectory(
        FileEntry src,
        string target,
        bool move,
        bool overwrite,
        OperationProgress progress,
        OperationResult result,
        CancellationToken ct)
    {
        // Fast path: rename within one volume, nothing to copy.
        if (move && !Directory.Exists(target) && SameVolume(src.FullPath, target) && TryMoveDirectory(src, target, progress))
        {
            return;
        }

        int errorsBefore = result.Errors.Count;
        CopyTree(src.FullPath, target, move, overwrite, progress, result, ct);

        // A cross-volume move deletes the source only if every file arrived.
        if (move && result.Errors.Count == errorsBefore)
        {
            ClearReadOnly(src.FullPath);
            Directory.Delete(src.FullPath, recursive: true);
        }
    }

    /// <summary>
    /// Renames a directory in place. Returns false when the OS refuses because source and target
    /// are on different devices (possible on Linux/macOS mounts), so the caller falls back to copying.
    /// </summary>
    private static bool TryMoveDirectory(FileEntry src, string target, OperationProgress progress)
    {
        (int files, long bytes) = Measure([src]);
        progress.StartFile(src.Name, bytes);

        try
        {
            Directory.Move(src.FullPath, target);
        }
        catch (IOException) when (!OperatingSystem.IsWindows() && Directory.Exists(src.FullPath) && !Directory.Exists(target))
        {
            progress.StartFile(src.Name, 0);
            return false;
        }

        progress.CompleteFile();
        for (int i = 1; i < files; i++)
        {
            progress.SkipFile(0);
        }

        return true;
    }

    private static void CopyTree(
        string source,
        string target,
        bool move,
        bool overwrite,
        OperationProgress progress,
        OperationResult result,
        CancellationToken ct)
    {
        Directory.CreateDirectory(target);

        foreach (string file in Directory.EnumerateFiles(source))
        {
            ct.ThrowIfCancellationRequested();
            long size = new FileInfo(file).Length;
            string dest = Path.Combine(target, Path.GetFileName(file));

            try
            {
                // Within a tree that is being moved, files are copied; the tree is deleted at the end.
                TransferFile(file, dest, size, move: false, overwrite, progress, ct);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                result.Errors.Add($"{file}: {ex.Message}");
                progress.SkipFile(size);
            }
        }

        foreach (string dir in Directory.EnumerateDirectories(source))
        {
            CopyTree(dir, Path.Combine(target, Path.GetFileName(dir)), move, overwrite, progress, result, ct);
        }
    }

    private static void TransferFile(
        string source,
        string target,
        long size,
        bool move,
        bool overwrite,
        OperationProgress progress,
        CancellationToken ct)
    {
        progress.StartFile(Path.GetFileName(source), size);

        if (move && SameVolume(source, target))
        {
            File.Move(source, target, overwrite);
            progress.CompleteFile();
            return;
        }

        CopyFileWithProgress(source, target, overwrite, progress, ct);

        if (move)
        {
            File.SetAttributes(source, FileAttributes.Normal);
            File.Delete(source);
        }

        progress.CompleteFile();
    }

    private static void CopyFileWithProgress(string source, string target, bool overwrite, OperationProgress progress, CancellationToken ct)
    {
        if (!overwrite && File.Exists(target))
        {
            throw new IOException($"The file '{target}' already exists.");
        }

        if (overwrite && File.Exists(target))
        {
            File.SetAttributes(target, FileAttributes.Normal);
        }

        bool completed = false;
        try
        {
            using (var input = new FileStream(source, FileMode.Open, FileAccess.Read, FileShare.Read, BufferSize, FileOptions.SequentialScan))
            using (var output = new FileStream(target, FileMode.Create, FileAccess.Write, FileShare.None, BufferSize))
            {
                output.SetLength(input.Length);
                byte[] buffer = new byte[BufferSize];
                int read;
                while ((read = input.Read(buffer, 0, buffer.Length)) > 0)
                {
                    ct.ThrowIfCancellationRequested();
                    output.Write(buffer, 0, read);
                    progress.AddBytes(read);
                }

                output.SetLength(output.Position);
            }

            // Keep the metadata File.Copy would keep.
            File.SetLastWriteTimeUtc(target, File.GetLastWriteTimeUtc(source));
            File.SetAttributes(target, File.GetAttributes(source));
            completed = true;
        }
        finally
        {
            if (!completed)
            {
                TryDelete(target); // never leave a half-written file behind
            }
        }
    }

    private static void DeleteDirectory(string path, OperationProgress progress, CancellationToken ct)
    {
        foreach (string file in Directory.EnumerateFiles(path))
        {
            ct.ThrowIfCancellationRequested();
            DeleteFile(file, progress);
        }

        foreach (string dir in Directory.EnumerateDirectories(path))
        {
            DeleteDirectory(dir, progress, ct);
        }

        Directory.Delete(path);
    }

    private static void DeleteFile(string path, OperationProgress progress)
    {
        progress.StartFile(Path.GetFileName(path), 0);
        File.SetAttributes(path, FileAttributes.Normal);
        File.Delete(path);
        progress.CompleteFile();
    }

    private static void TryDelete(string path)
    {
        try
        {
            if (File.Exists(path))
            {
                File.SetAttributes(path, FileAttributes.Normal);
                File.Delete(path);
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // Best effort.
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
