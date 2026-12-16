namespace DayCommander.Core;

public enum CompareMode
{
    /// <summary>Missing in the other panel, or newer than the file there.</summary>
    Quick,

    /// <summary>Missing in the other panel, or a different size.</summary>
    Size,

    /// <summary>Missing in the other panel, or different content (byte by byte).</summary>
    Thorough,
}

/// <summary>"Compare directories" from mc: finds files in each panel that differ from the other panel.</summary>
public static class DirectoryCompare
{
    /// <summary>Returns the file names to select in the left and in the right panel.</summary>
    public static (IReadOnlyList<string> Left, IReadOnlyList<string> Right) Compare(
        IReadOnlyList<FileEntry> left,
        IReadOnlyList<FileEntry> right,
        CompareMode mode)
    {
        Dictionary<string, FileEntry> leftFiles = Files(left);
        Dictionary<string, FileEntry> rightFiles = Files(right);

        return (Differences(leftFiles, rightFiles, mode), Differences(rightFiles, leftFiles, mode));
    }

    private static Dictionary<string, FileEntry> Files(IReadOnlyList<FileEntry> entries) =>
        entries.Where(e => !e.IsDirectory).ToDictionary(e => e.Name, StringComparer.OrdinalIgnoreCase);

    private static List<string> Differences(Dictionary<string, FileEntry> mine, Dictionary<string, FileEntry> other, CompareMode mode)
    {
        var result = new List<string>();
        foreach (FileEntry file in mine.Values)
        {
            if (!other.TryGetValue(file.Name, out FileEntry? counterpart) || Differs(file, counterpart, mode))
            {
                result.Add(file.Name);
            }
        }

        result.Sort(StringComparer.OrdinalIgnoreCase);
        return result;
    }

    private static bool Differs(FileEntry mine, FileEntry other, CompareMode mode) => mode switch
    {
        CompareMode.Quick => mine.LastWriteTime > other.LastWriteTime,
        CompareMode.Size => mine.Size != other.Size,
        _ => mine.Size != other.Size || !SameContent(mine.FullPath, other.FullPath),
    };

    private static bool SameContent(string a, string b)
    {
        try
        {
            using FileStream fa = File.OpenRead(a);
            using FileStream fb = File.OpenRead(b);
            byte[] ba = new byte[81920];
            byte[] bb = new byte[81920];
            while (true)
            {
                int ra = fa.ReadAtLeast(ba, ba.Length, throwOnEndOfStream: false);
                int rb = fb.ReadAtLeast(bb, bb.Length, throwOnEndOfStream: false);
                if (ra != rb || !ba.AsSpan(0, ra).SequenceEqual(bb.AsSpan(0, rb)))
                {
                    return false;
                }

                if (ra == 0)
                {
                    return true;
                }
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return false; // unreadable: report as different so the user looks at it
        }
    }
}
