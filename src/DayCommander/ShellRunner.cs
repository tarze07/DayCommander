using System.Diagnostics;

namespace DayCommander;

/// <summary>Runs command-line input and opens files with their associated programs.</summary>
internal static class ShellRunner
{
    /// <summary>A command for cmd.exe (Windows) or /bin/sh, run in <paramref name="workingDirectory"/>.</summary>
    public static ProcessStartInfo StartInfo(string command, string workingDirectory)
    {
        ProcessStartInfo psi = OperatingSystem.IsWindows()
            ? new ProcessStartInfo("cmd.exe") { ArgumentList = { "/d", "/c", command } }
            : new ProcessStartInfo("/bin/sh") { ArgumentList = { "-c", command } };
        psi.WorkingDirectory = workingDirectory;
        psi.UseShellExecute = false;
        return psi;
    }

    /// <summary>Opens a file with the program associated with it (Explorer-style).</summary>
    public static void OpenWithAssociation(string path, string workingDirectory)
    {
        if (OperatingSystem.IsWindows())
        {
            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true, WorkingDirectory = workingDirectory });
        }
        else
        {
            string opener = OperatingSystem.IsMacOS() ? "open" : "xdg-open";
            Process.Start(new ProcessStartInfo(opener) { ArgumentList = { path }, UseShellExecute = false, WorkingDirectory = workingDirectory });
        }
    }

    /// <summary>
    /// Starts an external editor for F4: the configured one, else %DAYCOMMANDER_EDITOR%, %EDITOR%,
    /// or Notepad on Windows.
    /// </summary>
    public static void Edit(string path, string? configuredEditor)
    {
        string? editor = string.IsNullOrWhiteSpace(configuredEditor) ? null : configuredEditor.Trim();
        editor ??= Environment.GetEnvironmentVariable("DAYCOMMANDER_EDITOR")
                   ?? Environment.GetEnvironmentVariable("EDITOR");

        editor ??= OperatingSystem.IsWindows() ? "notepad.exe" : "xdg-open";
        Process.Start(new ProcessStartInfo(editor) { ArgumentList = { path }, UseShellExecute = false });
    }
}
