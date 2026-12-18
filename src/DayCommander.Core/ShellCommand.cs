namespace DayCommander.Core;

/// <summary>What the command line and the Ctrl+O console do themselves instead of passing to the shell.</summary>
public static class ShellCommand
{
    /// <summary>
    /// When <paramref name="command"/> changes directory ("cd", "cd ..", "cd..", "cd\", "cd ~", "cd /d D:\x",
    /// and on Windows a bare "D:"), the directory it goes to, made absolute against <paramref name="cwd"/>.
    /// Null for any other command. The directory is not checked.
    /// </summary>
    public static string? CdTarget(string command, string cwd)
    {
        command = command.Trim();
        if (OperatingSystem.IsWindows() && command.Length == 2 && char.IsAsciiLetter(command[0]) && command[1] == ':')
        {
            return command.ToUpperInvariant() + "\\";
        }

        bool isCd = command.Equals("cd", StringComparison.OrdinalIgnoreCase)
            || (command.Length > 2 && command.StartsWith("cd", StringComparison.OrdinalIgnoreCase) && command[2] is ' ' or '\\' or '.' or '/');
        if (!isCd)
        {
            return null;
        }

        string arg = command[2..].Trim();
        if (arg.StartsWith("/d ", StringComparison.OrdinalIgnoreCase))
        {
            arg = arg[3..].Trim();
        }

        arg = arg.Trim('"');
        string home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        string target;
        if (arg.Length == 0 || arg == "~")
        {
            target = home;
        }
        else if (arg.StartsWith("~/", StringComparison.Ordinal) || arg.StartsWith("~\\", StringComparison.Ordinal))
        {
            target = Path.Combine(home, arg[2..]);
        }
        else
        {
            target = arg;
        }

        // Against cwd, not the process's directory: "\" is the root of cwd's drive.
        string full = Path.GetFullPath(target, cwd);
        string root = Path.GetPathRoot(full) ?? string.Empty;
        return full.Length > root.Length ? full.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) : full;
    }

    /// <summary>True for the words that leave the Ctrl+O console.</summary>
    public static bool IsExit(string command) => command.Trim().Equals("exit", StringComparison.OrdinalIgnoreCase);
}
