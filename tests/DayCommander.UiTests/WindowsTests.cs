using Terminal.Gui.Input;

namespace DayCommander.UiTests;

/// <summary>Behaviour that only exists on Windows: drive letters, cmd.exe, backslash paths.</summary>
public sealed class WindowsTests
{
    [Fact]
    public void Alt_F1_lists_drive_C_and_switches_to_it()
    {
        if (!OperatingSystem.IsWindows())
        {
            return;
        }

        string systemRoot = Path.GetPathRoot(Environment.SystemDirectory)!; // usually C:\
        using UiScript ui = new();

        ui.WaitForText("Name")
          .Press(Key.F1.WithAlt)
          .WaitForText("Drive")
          .WaitForText(systemRoot)
          .Press(Key.Esc)
          .WaitForNoText("Cancel")
          .Type("cd " + systemRoot)
          .Press(Key.Enter)
          .WaitUntil("on system root", () => string.Equals(ui.Window.LeftState.CurrentPath, systemRoot, StringComparison.OrdinalIgnoreCase))
          .Do("C:\\Windows is listed", () => Assert.Contains(ui.Window.LeftState.Entries, e => e.Name.Equals("Windows", StringComparison.OrdinalIgnoreCase)))
          .WaitForText(systemRoot + "> ") // the command line prompt follows the panel
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Command_line_uses_cmd_exe()
    {
        if (!OperatingSystem.IsWindows())
        {
            return;
        }

        using UiScript ui = new();
        File.WriteAllText(ui.Left("listed.txt"), "x");

        // "dir /b" and %OS% only work in cmd.exe. The console runs commands the same way, with its own output.
        System.Diagnostics.ProcessStartInfo psi = ShellRunner.StartInfo("dir /b & echo %OS%", ui.LeftPath);
        psi.RedirectStandardOutput = true;
        using var process = System.Diagnostics.Process.Start(psi)!;
        string[] output = process.StandardOutput.ReadToEnd().Split('\n').Select(l => l.TrimEnd()).ToArray();
        process.WaitForExit();

        Assert.Equal("cmd.exe", psi.FileName);
        Assert.Contains("listed.txt", output);
        Assert.Contains("Windows_NT", output);
    }

    [Fact]
    public void Copy_to_a_typed_backslash_path_with_different_case()
    {
        if (!OperatingSystem.IsWindows())
        {
            return;
        }

        using UiScript ui = new();
        File.WriteAllText(ui.Left("case.txt"), "x");
        string target = Directory.CreateDirectory(Path.Combine(ui.RightPath, "Sub")).FullName;

        ui.WaitForText("case.txt")
          .Press(Key.CursorDown)
          .Press(Key.F5)
          .WaitForText("Copy \"case.txt\" to:")
          .Press(Key.Home)
          .Press(Key.K.WithCtrl) // delete to end of line
          .Type(target.ToUpperInvariant() + "\\")
          .Press(Key.Enter)
          .WaitUntil("copied", () => File.Exists(Path.Combine(target, "case.txt")))
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Read_only_target_is_overwritten_after_Yes()
    {
        if (!OperatingSystem.IsWindows())
        {
            return;
        }

        using UiScript ui = new();
        File.WriteAllText(ui.Left("ro.txt"), "new");
        File.WriteAllText(ui.Right("ro.txt"), "old");
        File.SetAttributes(ui.Right("ro.txt"), FileAttributes.ReadOnly);

        ui.WaitForText("ro.txt")
          .Press(Key.CursorDown)
          .Press(Key.F5)
          .WaitForText("Copy \"ro.txt\" to:")
          .Press(Key.Enter)
          .WaitForText("File exists")
          .Press(new Key('y'))
          .WaitForNoText("File exists")
          .Quit();

        ui.Run();
        File.SetAttributes(ui.Right("ro.txt"), FileAttributes.Normal);
        Assert.Equal("new", File.ReadAllText(ui.Right("ro.txt")));
    }
}
