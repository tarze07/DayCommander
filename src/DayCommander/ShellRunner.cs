using System.Diagnostics;
using System.Text;

namespace DayCommander;

/// <summary>Runs command-line input and opens files with their associated programs.</summary>
internal static class ShellRunner
{
    private static readonly TimeSpan CommandTimeout = TimeSpan.FromMinutes(5);

    /// <summary>
    /// Runs a command through cmd.exe (Windows) or /bin/sh and captures its output.
    /// Interactive console programs are not supported yet.
    /// </summary>
    public static string RunCaptured(string command, string workingDirectory)
    {
        ProcessStartInfo psi = OperatingSystem.IsWindows()
            ? new ProcessStartInfo("cmd.exe") { ArgumentList = { "/d", "/c", command } }
            : new ProcessStartInfo("/bin/sh") { ArgumentList = { "-c", command } };

        psi.WorkingDirectory = workingDirectory;
        psi.RedirectStandardOutput = true;
        psi.RedirectStandardError = true;
        psi.RedirectStandardInput = true;
        psi.UseShellExecute = false;
        psi.CreateNoWindow = true;

        var output = new StringBuilder();
        using var process = new Process { StartInfo = psi };
        process.OutputDataReceived += (_, e) => Append(e.Data);
        process.ErrorDataReceived += (_, e) => Append(e.Data);

        process.Start();
        process.StandardInput.Close();
        process.BeginOutputReadLine();
        process.BeginErrorReadLine();

        if (!process.WaitForExit(CommandTimeout))
        {
            process.Kill(entireProcessTree: true);
            Append($"[DayCommander] command killed after {CommandTimeout.TotalMinutes:0} minutes");
        }

        process.WaitForExit();
        Append(string.Empty);
        Append($"[exit code {process.ExitCode}]");
        return output.ToString();

        void Append(string? line)
        {
            if (line is null)
            {
                return;
            }

            lock (output)
            {
                output.AppendLine(line);
            }
        }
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
