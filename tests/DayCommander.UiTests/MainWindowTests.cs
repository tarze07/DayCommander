using DayCommander.Core;
using Terminal.Gui.Input;

namespace DayCommander.UiTests;

/// <summary>End-to-end tests: keys go in, the screen and the file system are checked.</summary>
public sealed class MainWindowTests
{
    [Fact]
    public void Startup_shows_both_panels_and_the_key_bar_and_F10_quits()
    {
        using UiScript ui = new();
        File.WriteAllText(ui.Left("left-file.txt"), "x");
        File.WriteAllText(ui.Right("right-file.txt"), "y");

        bool sawEverything = false;
        ui.WaitForText("left-file.txt")
          .Do("check screen", () =>
          {
              string screen = ui.Screen;
              sawEverything = screen.Contains("right-file.txt")
                  && screen.Contains("PullDn")
                  && screen.Contains("Quit")
                  && screen.Contains("Name");
              Assert.True(sawEverything, "Screen:\n" + screen);
          })
          .Quit();

        ui.Run();
        Assert.True(sawEverything);

        // Auto-save remembered both directories.
        string saved = File.ReadAllText(ui.SettingsPath);
        Assert.Contains("left", saved);
        Assert.Contains("right", saved);
    }

    [Fact]
    public void F7_creates_a_directory_and_moves_the_cursor_to_it()
    {
        using UiScript ui = new();

        ui.WaitForText("Name")
          .Press(Key.F7)
          .WaitForText("Make directory")
          .Type("New Folder")
          .Press(Key.Enter)
          .WaitUntil("directory exists", () => Directory.Exists(ui.Left("New Folder")))
          .WaitForNoText("Make directory")
          .Do("cursor on new dir", () => Assert.Equal("New Folder", ui.Window.LeftState.Current?.Name))
          .Quit();

        ui.Run();
    }

    [Fact]
    public void F5_copies_a_file_to_the_other_panel()
    {
        using UiScript ui = new();
        File.WriteAllText(ui.Left("a.txt"), "content");

        ui.WaitForText("a.txt")
          .Press(Key.CursorDown) // from ".." to a.txt
          .Press(Key.F5)
          .WaitForText("Copy \"a.txt\" to:")
          .Press(Key.Enter)
          .WaitUntil("copied", () => File.Exists(ui.Right("a.txt")))
          .Quit();

        ui.Run();
        Assert.Equal("content", File.ReadAllText(ui.Right("a.txt")));
    }

    [Theory]
    [InlineData("enter", "old")] // Enter = No: the existing file stays
    [InlineData("y", "new")]
    [InlineData("esc", "old")] // Esc = Abort
    public void F5_asks_before_overwriting(string answer, string expected)
    {
        using UiScript ui = new();
        File.WriteAllText(ui.Left("a.txt"), "new");
        File.WriteAllText(ui.Right("a.txt"), "old");
        File.SetLastWriteTimeUtc(ui.Right("a.txt"), DateTime.UtcNow.AddDays(-1));

        Key key = answer switch { "enter" => Key.Enter, "esc" => Key.Esc, _ => new Key(answer[0]) };
        ui.WaitForText("a.txt")
          .Press(Key.CursorDown)
          .Press(Key.F5)
          .WaitForText("Copy \"a.txt\" to:")
          .Press(Key.Enter)
          .WaitForText("File exists")
          .WaitForText("already exists!")
          .Press(key)
          .WaitForNoText("File exists")
          .WaitUntil("'Stopped' message after Abort", () => answer != "esc" || ui.Screen.Contains("Stopped. 0 of 1 file(s) were done."))
          .Do("close it", () =>
          {
              if (answer == "esc")
              {
                  ui.App.Keyboard.RaiseKeyDownEvent(Key.Enter);
              }
          })
          .Quit();

        ui.Run();
        Assert.Equal(expected, File.ReadAllText(ui.Right("a.txt")));
        Assert.Empty(Directory.GetFiles(ui.RightPath, "*.dctmp", SearchOption.AllDirectories));
    }

    [Fact]
    public void F6_moves_selected_files()
    {
        using UiScript ui = new();
        File.WriteAllText(ui.Left("one.log"), "1");
        File.WriteAllText(ui.Left("two.log"), "2");
        File.WriteAllText(ui.Left("keep.txt"), "3");

        ui.WaitForText("one.log")
          .Press(new Key('+'))
          .WaitForText("Select files matching:")
          .Press(Key.End)
          .Press(Key.Backspace)
          .Type("*.log")
          .Press(Key.Enter)
          .WaitUntil("two selected", () => ui.Window.LeftState.GetOperationTargets().Count == 2)
          .Press(Key.F6)
          .WaitForText("Move/rename 2 files/directories to:")
          .Press(Key.Enter)
          .WaitUntil("moved", () => File.Exists(ui.Right("one.log")) && File.Exists(ui.Right("two.log")))
          .WaitUntil("sources gone", () => !File.Exists(ui.Left("one.log")) && !File.Exists(ui.Left("two.log")))
          .Quit();

        ui.Run();
        Assert.True(File.Exists(ui.Left("keep.txt")));
    }

    [Fact]
    public void F8_deletes_after_confirmation()
    {
        using UiScript ui = new();
        Directory.CreateDirectory(ui.Left("gone"));
        File.WriteAllText(Path.Combine(ui.Left("gone"), "inner.txt"), "x");

        ui.WaitForText("gone")
          .Press(Key.CursorDown)
          .Press(Key.F8)
          .WaitForText("Delete \"gone\"?")
          .Press(new Key('y'))
          .WaitUntil("deleted", () => !Directory.Exists(ui.Left("gone")))
          .Quit();

        ui.Run();
    }

    [Fact]
    public void F8_cancelled_with_Esc_keeps_the_file()
    {
        using UiScript ui = new();
        File.WriteAllText(ui.Left("stay.txt"), "x");

        ui.WaitForText("stay.txt")
          .Press(Key.CursorDown)
          .Press(Key.F8)
          .WaitForText("Delete \"stay.txt\"?")
          .Press(Key.Esc)
          .WaitForNoText("Delete \"stay.txt\"?")
          .Quit();

        ui.Run();
        Assert.True(File.Exists(ui.Left("stay.txt")));
    }

    [Fact]
    public void F3_views_a_file_and_Esc_returns()
    {
        using UiScript ui = new();
        File.WriteAllText(ui.Left("readme.txt"), "first line\r\nsecond line with zażółć\r\n");

        ui.WaitForText("readme.txt")
          .Press(Key.CursorDown)
          .Press(Key.F3)
          .WaitForText("second line with zażółć")
          .Press(Key.Esc)
          .WaitForNoText("second line with")
          .WaitForText("PullDn")
          .Quit();

        ui.Run();
    }

    [Fact]
    public void F9_opens_the_menu_and_Esc_closes_it()
    {
        using UiScript ui = new();

        ui.WaitForText("Name")
          .Press(Key.F9)
          .WaitForText("Sort order...")
          .Press(Key.CursorRight) // File menu
          .WaitForText("Rename/Move")
          .Press(Key.Esc)
          .WaitForNoText("Rename/Move")
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Enter_and_Backspace_navigate_directories()
    {
        using UiScript ui = new();
        Directory.CreateDirectory(Path.Combine(ui.Left("sub"), "deeper"));

        ui.WaitForText("sub")
          .Press(Key.CursorDown)
          .Press(Key.Enter)
          .WaitUntil("in sub", () => ui.Window.LeftState.CurrentPath == ui.Left("sub"))
          .WaitForText("deeper")
          .WaitForText(ui.Left("sub") + "> ") // the prompt follows the directory
          .Press(Key.Backspace)
          .WaitUntil("back up", () => ui.Window.LeftState.CurrentPath == ui.LeftPath)
          .Do("cursor on sub", () => Assert.Equal("sub", ui.Window.LeftState.Current?.Name))
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Tab_switches_the_active_panel()
    {
        using UiScript ui = new();

        ui.WaitForText("Name")
          .Do("left active", () => Assert.Same(ui.Window.LeftState, ui.Window.ActiveState))
          .Press(Key.Tab)
          .WaitUntil("right active", () => ui.Window.ActiveState == ui.Window.RightState)
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Command_line_runs_a_command_in_the_console_and_keeps_it_in_the_history()
    {
        using UiScript ui = new();

        // Enter leaves the panels: the command runs in the console (Program), as in mc.
        ui.WaitForText("Name")
          .Type("echo hello-from-dc")
          .WaitForText("echo hello-from-dc")
          .Press(Key.Enter);

        ui.Run();

        Assert.Equal(new ConsoleRequest(ui.LeftPath, "echo hello-from-dc"), ui.Window.Request);
        Assert.Equal(["echo hello-from-dc"], File.ReadAllLines(ui.HistoryPath));
    }

    [Fact]
    public void Ctrl_O_hides_the_panels_for_the_console_of_the_active_panel()
    {
        using UiScript ui = new();

        ui.WaitForText("Name")
          .Press(Key.Tab)
          .WaitUntil("right panel active", () => ui.Window.RightActive)
          .Press(Key.O.WithCtrl);

        ui.Run();

        Assert.Equal(new ConsoleRequest(ui.RightPath, null), ui.Window.Request);
        Assert.True(ui.Window.RightActive);
    }

    [Fact]
    public void Quitting_asks_for_no_console()
    {
        using UiScript ui = new();
        ui.WaitForText("Name").Quit();
        ui.Run();
        Assert.Null(ui.Window.Request);
    }

    [Fact]
    public void The_window_comes_back_over_the_same_panels_after_the_console()
    {
        using UiScript ui = new();
        Directory.CreateDirectory(ui.Right("deeper"));
        var left = new PanelState(ui.LeftPath);
        var right = new PanelState(ui.Right("deeper"));
        var history = new CommandHistory(["echo before"]);
        ui.CreateWindow = store => new MainWindow(store, ui.Settings, left, right, history, rightActive: true);

        ui.WaitForText(ui.Right("deeper") + "> ")
          .WaitUntil("right panel active", () => ui.Window.RightActive && ReferenceEquals(ui.Window.ActiveState, right))
          .Press(Key.P.WithAlt)
          .WaitForText("> echo before")
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Alt_P_and_Alt_N_browse_the_command_history()
    {
        using UiScript ui = new();
        File.WriteAllLines(ui.HistoryPath, ["echo one", "echo two"]);

        ui.WaitForText("Name")
          .Type("draft")
          .Press(Key.P.WithAlt)
          .WaitForText("> echo two_")
          .Press(Key.P.WithAlt)
          .WaitForText("> echo one_")
          .Press(Key.P.WithAlt) // nothing older
          .WaitForText("> echo one_")
          .Press(Key.N.WithAlt)
          .WaitForText("> echo two_")
          .Press(Key.N.WithAlt)
          .WaitForText("> draft_")
          .Press(Key.Esc)
          .WaitUntil("command line cleared", () => ui.Window.CommandText.Length == 0)
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Alt_H_lists_the_history_and_puts_the_choice_on_the_command_line()
    {
        using UiScript ui = new();
        File.WriteAllLines(ui.HistoryPath, ["echo one", "echo two"]);

        ui.WaitForText("Name")
          .Press(Key.H.WithAlt)
          .WaitForText("Command history")
          .Press(Key.CursorUp) // the newest is selected; one up is the older one
          .Press(Key.Enter)
          .WaitForMainWindow()
          .WaitUntil("choice on the command line", () => ui.Window.CommandText == "echo one")
          .Press(Key.Esc)
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Alt_H_with_no_history_says_so()
    {
        using UiScript ui = new();

        ui.WaitForText("Name")
          .Press(Key.H.WithAlt)
          .WaitForText("No commands yet.")
          .Press(Key.Enter)
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Cd_on_the_command_line_is_kept_in_the_history_too()
    {
        using UiScript ui = new();
        Directory.CreateDirectory(ui.Left("sub"));

        ui.WaitForText("Name")
          .Type("cd sub")
          .Press(Key.Enter)
          .WaitUntil("in sub", () => ui.Window.LeftState.CurrentPath == ui.Left("sub"))
          .Type("cd..")
          .Press(Key.Enter)
          .WaitUntil("back up", () => ui.Window.LeftState.CurrentPath == ui.LeftPath)
          .Quit();

        ui.Run();

        Assert.Equal(["cd sub", "cd.."], File.ReadAllLines(ui.HistoryPath));
    }

    [Fact]
    public void Command_line_cd_changes_the_panel_directory()
    {
        using UiScript ui = new();
        Directory.CreateDirectory(ui.Left("target dir"));

        ui.WaitForText("Name")
          .Type("cd target dir")
          .Press(Key.Enter)
          .WaitUntil("in target dir", () => ui.Window.LeftState.CurrentPath == ui.Left("target dir"))
          .WaitForText(ui.Left("target dir") + "> ")
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Alt_F7_finds_a_file_and_Enter_goes_to_it()
    {
        using UiScript ui = new();
        string deep = Directory.CreateDirectory(Path.Combine(ui.LeftPath, "a", "b")).FullName;
        File.WriteAllText(Path.Combine(deep, "needle.cfg"), "port = 8080");
        File.WriteAllText(ui.Left("other.cfg"), "nothing");

        ui.WaitForText("Name")
          .Press(Key.F7.WithAlt)
          .WaitForText("Find file")
          .Press(Key.End)
          .Press(Key.Backspace)
          .Type("*.cfg")
          .Press(Key.Tab) // to the content field
          .Type("8080")
          .Press(Key.Enter)
          .WaitForText("1 found")
          .WaitForText("Finished")
          .Press(Key.Enter) // Chdir
          .WaitUntil("in the found directory", () => ui.Window.LeftState.CurrentPath == deep)
          .Do("cursor on the file", () => Assert.Equal("needle.cfg", ui.Window.LeftState.Current?.Name))
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Quit_confirmation_No_keeps_running()
    {
        using UiScript ui = new(s => s.ConfirmQuit = true);

        ui.WaitForText("Name")
          .Press(Key.F10)
          .WaitForText("Do you really want to quit?")
          .Press(new Key('n'))
          .WaitForNoText("Do you really want to quit?")
          .Press(Key.F10)
          .WaitForText("Do you really want to quit?")
          .Press(new Key('y'));

        ui.Run();
    }
}
