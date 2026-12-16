namespace DayCommander.Core;

/// <summary>What the user answered when a target file already exists (the choices of mc's "File exists" dialog).</summary>
public enum ConflictChoice
{
    /// <summary>Overwrite this file.</summary>
    Overwrite,

    /// <summary>Keep the existing file and skip this one.</summary>
    Skip,

    /// <summary>Overwrite this and every later conflict without asking.</summary>
    OverwriteAll,

    /// <summary>Overwrite this and later conflicts only where the existing file is older.</summary>
    OverwriteOlder,

    /// <summary>Skip this and every later conflict without asking.</summary>
    SkipAll,

    /// <summary>Stop the whole operation.</summary>
    Abort,
}

/// <summary>A file that is about to replace an existing one.</summary>
public sealed record FileConflict(
    string SourcePath,
    string TargetPath,
    long SourceSize,
    DateTime SourceTime,
    long TargetSize,
    DateTime TargetTime,
    bool IsMove);

/// <summary>
/// Decides what happens when a copied or moved file would replace an existing one.
/// "All", "Older" and "None" answers are remembered for the rest of the operation.
/// One instance belongs to one operation; it is used from the operation's worker thread only.
/// </summary>
public sealed class ConflictResolver
{
    private readonly Func<FileConflict, ConflictChoice>? _ask;
    private ConflictChoice? _sticky;

    private ConflictResolver(Func<FileConflict, ConflictChoice>? ask, ConflictChoice? sticky)
    {
        _ask = ask;
        _sticky = sticky;
    }

    /// <summary>Asks <paramref name="ask"/> for each conflict until it answers All, Older or None.</summary>
    public static ConflictResolver Ask(Func<FileConflict, ConflictChoice> ask) => new(ask, null);

    public static ConflictResolver OverwriteAll() => new(null, ConflictChoice.OverwriteAll);

    public static ConflictResolver SkipAll() => new(null, ConflictChoice.SkipAll);

    public static ConflictResolver OverwriteOlder() => new(null, ConflictChoice.OverwriteOlder);

    /// <summary>No resolver: a conflict is reported as an error, nothing is overwritten.</summary>
    public static ConflictResolver Fail() => new(null, null);

    /// <summary>
    /// Returns true to overwrite, false to skip. Throws <see cref="OperationCanceledException"/>
    /// on Abort and <see cref="IOException"/> when there is nobody to ask.
    /// </summary>
    public bool ShouldOverwrite(FileConflict conflict)
    {
        ConflictChoice choice = _sticky
            ?? _ask?.Invoke(conflict)
            ?? throw new IOException($"The file '{conflict.TargetPath}' already exists.");

        switch (choice)
        {
            case ConflictChoice.OverwriteAll:
            case ConflictChoice.SkipAll:
            case ConflictChoice.OverwriteOlder:
                _sticky = choice;
                break;
            case ConflictChoice.Abort:
                throw new OperationCanceledException("Aborted by the user.");
        }

        return choice switch
        {
            ConflictChoice.Overwrite or ConflictChoice.OverwriteAll => true,
            ConflictChoice.OverwriteOlder => conflict.TargetTime < conflict.SourceTime,
            _ => false,
        };
    }
}
