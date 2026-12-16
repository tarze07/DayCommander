using System.Text;
using System.Text.RegularExpressions;

namespace DayCommander.Core;

/// <summary>What to look for ("Find file" dialog).</summary>
public sealed record SearchOptions
{
    public required string StartDirectory { get; init; }

    /// <summary>File name masks separated by ';' or ',' (e.g. "*.cs;*.txt"). Empty means all files.</summary>
    public string NameMask { get; init; } = "*";

    /// <summary>Text to find inside files. Empty means name search only.</summary>
    public string ContentText { get; init; } = string.Empty;

    public bool CaseSensitive { get; init; }

    /// <summary>Treat <see cref="ContentText"/> as a .NET regular expression.</summary>
    public bool RegularExpression { get; init; }

    public bool Recursive { get; init; } = true;

    public bool SkipHidden { get; init; }

    public bool SearchesContent => !string.IsNullOrEmpty(ContentText);
}

/// <summary>One result: a matching file or directory, with the first matching line for content searches.</summary>
public sealed record SearchHit(string FullPath, bool IsDirectory, int LineNumber = 0, string? LineText = null)
{
    public string Name => Path.GetFileName(FullPath);

    public string Directory => Path.GetDirectoryName(FullPath) ?? FullPath;
}

/// <summary>"Find file": walks a directory tree and reports matches as they are found.</summary>
public static class FileSearch
{
    private const int MaxLineLength = 200;
    private const int BlockSize = 64 * 1024;
    private const int MaxSegment = 64 * 1024;
    private const int SegmentOverlap = 1024;

    /// <summary>
    /// Searches <see cref="SearchOptions.StartDirectory"/>. <paramref name="onHit"/> and
    /// <paramref name="onDirectory"/> are called on the calling (worker) thread.
    /// Returns the number of hits; stops early, without throwing, when cancelled.
    /// </summary>
    public static int Search(
        SearchOptions options,
        Action<SearchHit> onHit,
        Action<string>? onDirectory = null,
        CancellationToken cancellationToken = default)
    {
        string[] masks = ParseMasks(options.NameMask);
        Regex? content = options.SearchesContent ? BuildContentRegex(options) : null;
        int hits = 0;

        string root = Path.GetFullPath(options.StartDirectory);
        var pending = new Stack<string>();
        pending.Push(root);

        var enumeration = new EnumerationOptions
        {
            IgnoreInaccessible = true,
            RecurseSubdirectories = false,
            AttributesToSkip = options.SkipHidden ? FileAttributes.Hidden | FileAttributes.System : 0,
        };

        while (pending.Count > 0)
        {
            if (cancellationToken.IsCancellationRequested)
            {
                break;
            }

            string dir = pending.Pop();
            onDirectory?.Invoke(dir);

            List<FileSystemInfo> children;
            try
            {
                children = new DirectoryInfo(dir).EnumerateFileSystemInfos("*", enumeration)
                    .OrderBy(i => i.Name, StringComparer.OrdinalIgnoreCase)
                    .ToList();
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Security.SecurityException)
            {
                continue; // unreadable directory: skip it, like mc
            }

            var subdirectories = new List<string>();
            foreach (FileSystemInfo info in children)
            {
                if (cancellationToken.IsCancellationRequested)
                {
                    break;
                }

                bool isDirectory = info is DirectoryInfo;
                bool nameMatches = masks.Any(m => Wildcard.IsMatch(info.Name, m));

                if (isDirectory)
                {
                    // Do not follow junctions/symlinks: they can loop (e.g. "Application Data" on Windows).
                    if (options.Recursive && info.LinkTarget is null && !IsPseudoFileSystem(info.FullName, root))
                    {
                        subdirectories.Add(info.FullName);
                    }

                    if (nameMatches && content is null)
                    {
                        hits++;
                        onHit(new SearchHit(info.FullName, IsDirectory: true));
                    }

                    continue;
                }

                if (!nameMatches)
                {
                    continue;
                }

                if (content is null)
                {
                    hits++;
                    onHit(new SearchHit(info.FullName, IsDirectory: false));
                }
                else if (((FileInfo)info).Length > 0 // also skips /dev, /proc and FIFOs on Linux, which report 0 and may never end
                         && FindInFile(info.FullName, content, cancellationToken) is { } match)
                {
                    hits++;
                    onHit(new SearchHit(info.FullName, IsDirectory: false, match.Line, match.Text));
                }
            }

            // Push in reverse so directories are visited in alphabetical order.
            for (int i = subdirectories.Count - 1; i >= 0; i--)
            {
                pending.Push(subdirectories[i]);
            }
        }

        return hits;
    }

    public static string[] ParseMasks(string? mask)
    {
        string[] parts = (mask ?? string.Empty)
            .Split([';', ','], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        return parts.Length == 0 ? ["*"] : parts;
    }

    /// <summary>Builds the content matcher; throws <see cref="ArgumentException"/> for an invalid regular expression.</summary>
    public static Regex BuildContentRegex(SearchOptions options)
    {
        string pattern = options.RegularExpression ? options.ContentText : Regex.Escape(options.ContentText);
        RegexOptions flags = RegexOptions.CultureInvariant | (options.CaseSensitive ? RegexOptions.None : RegexOptions.IgnoreCase);
        return new Regex(pattern, flags, TimeSpan.FromSeconds(2));
    }

    /// <summary>
    /// Returns the first matching line (1-based) of a file, or null. The file is read in blocks:
    /// a "line" longer than <see cref="MaxSegment"/> characters (typical for binary files) is cut
    /// into overlapping segments, so memory stays small and cancellation is checked often.
    /// </summary>
    private static (int Line, string Text)? FindInFile(string path, Regex content, CancellationToken ct)
    {
        try
        {
            using var reader = new StreamReader(path, Encoding.UTF8, detectEncodingFromByteOrderMarks: true, bufferSize: BlockSize);
            char[] block = new char[BlockSize];
            var line = new StringBuilder();
            int lineNumber = 1;
            int read;

            while ((read = reader.Read(block, 0, block.Length)) > 0)
            {
                if (ct.IsCancellationRequested)
                {
                    return null;
                }

                for (int i = 0; i < read; i++)
                {
                    char c = block[i];
                    if (c == '\n')
                    {
                        if (Matches(line, content))
                        {
                            return (lineNumber, Clean(line.ToString()));
                        }

                        line.Clear();
                        lineNumber++;
                    }
                    else
                    {
                        line.Append(c);
                        if (line.Length >= MaxSegment)
                        {
                            if (Matches(line, content))
                            {
                                return (lineNumber, Clean(line.ToString()));
                            }

                            // Keep a tail so a match spanning the cut is still found.
                            line.Remove(0, line.Length - SegmentOverlap);
                        }
                    }
                }
            }

            if (line.Length > 0 && Matches(line, content))
            {
                return (lineNumber, Clean(line.ToString()));
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or RegexMatchTimeoutException)
        {
            // Locked, unreadable or pathological file: not a match.
        }

        return null;
    }

    private static bool Matches(StringBuilder line, Regex content)
    {
        int length = line.Length > 0 && line[^1] == '\r' ? line.Length - 1 : line.Length;
        return content.IsMatch(line.ToString(0, length));
    }

    /// <summary>
    /// Kernel pseudo file systems on Linux: endless or huge "files" and device nodes.
    /// They are skipped unless the search starts inside them.
    /// </summary>
    private static bool IsPseudoFileSystem(string directory, string start) =>
        !OperatingSystem.IsWindows()
        && directory is "/proc" or "/sys" or "/dev"
        && !start.StartsWith(directory, StringComparison.Ordinal);

    /// <summary>Makes a matched line safe and short enough to show in a list.</summary>
    private static string Clean(string line)
    {
        var sb = new StringBuilder(Math.Min(line.Length, MaxLineLength));
        foreach (char c in line.Trim())
        {
            if (sb.Length >= MaxLineLength)
            {
                break;
            }

            sb.Append(c == '\t' ? ' ' : char.IsControl(c) ? '.' : c);
        }

        return sb.ToString();
    }
}
