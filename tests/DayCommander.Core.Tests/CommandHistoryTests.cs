namespace DayCommander.Core.Tests;

public class CommandHistoryTests
{
    [Fact]
    public void Browsing_goes_back_and_returns_to_the_draft()
    {
        var h = new CommandHistory(["one", "two"]);
        Assert.Equal("two", h.Older("typed"));
        Assert.Equal("one", h.Older("two"));
        Assert.Null(h.Older("one"));
        Assert.Equal("two", h.Newer());
        Assert.Equal("typed", h.Newer());
        Assert.Null(h.Newer());
    }

    [Fact]
    public void A_repeat_moves_to_the_end_and_the_limit_is_kept()
    {
        var h = new CommandHistory(["a", "b", "c"]);
        h.Push(" a ");
        Assert.Equal(["b", "c", "a"], h.Items);
        h.Push("   ");
        Assert.Equal(3, h.Items.Count);

        for (int i = 0; i < CommandHistory.Limit + 10; i++)
        {
            h.Push($"cmd {i}");
        }

        Assert.Equal(CommandHistory.Limit, h.Items.Count);
        Assert.Equal($"cmd {CommandHistory.Limit + 9}", h.Items[^1]);
    }

    [Fact]
    public void Pushing_saves_the_file_and_load_reads_it_back()
    {
        using var t = new TempDir();
        string file = Path.Combine(t.Path, "cfg", "history.txt");
        Assert.Empty(CommandHistory.Load(file).Items);

        var h = CommandHistory.Load(file);
        Assert.Null(h.Push("echo one"));
        Assert.Null(h.Push("cd sub"));

        Assert.Equal(["echo one", "cd sub"], CommandHistory.Load(file).Items);
        Assert.False(File.Exists(file + ".tmp"));
    }

    [Fact]
    public void Pushing_stops_browsing()
    {
        var h = new CommandHistory(["one"]);
        Assert.Equal("one", h.Older(string.Empty));
        h.Push("two");
        Assert.Equal("two", h.Older(string.Empty));
    }
}

public class ShellCommandTests
{
    [Fact]
    public void Cd_forms_give_the_target_directory()
    {
        using var t = new TempDir();
        string sub = Path.Combine(t.Path, "sub");
        string home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        string parent = Path.GetDirectoryName(t.Path)!;

        Assert.Equal(sub, ShellCommand.CdTarget("cd sub", t.Path));
        Assert.Equal(sub, ShellCommand.CdTarget("CD \"sub\"", t.Path));
        Assert.Equal(sub, ShellCommand.CdTarget("cd /d sub", t.Path));
        Assert.Equal(parent, ShellCommand.CdTarget("cd ..", t.Path));
        Assert.Equal(parent, ShellCommand.CdTarget("cd..", t.Path));
        Assert.Equal(home, ShellCommand.CdTarget("cd", t.Path));
        Assert.Equal(home, ShellCommand.CdTarget("cd ~", t.Path));
        Assert.Equal(Path.Combine(home, "x"), ShellCommand.CdTarget("cd ~/x", t.Path));
    }

    [Fact]
    public void Other_commands_are_not_cd()
    {
        Assert.Null(ShellCommand.CdTarget("cdrecord x", "/"));
        Assert.Null(ShellCommand.CdTarget("echo cd", "/"));
        Assert.True(ShellCommand.IsExit(" EXIT "));
        Assert.False(ShellCommand.IsExit("exit 1"));
    }

    [Fact]
    public void Drive_letter_alone_switches_drive_on_windows()
    {
        if (!OperatingSystem.IsWindows())
        {
            Assert.Null(ShellCommand.CdTarget("D:", "/"));
            return;
        }

        Assert.Equal(@"D:\", ShellCommand.CdTarget("d:", @"C:\"));
        Assert.Equal(@"C:\", ShellCommand.CdTarget(@"cd \", @"C:\Windows"));
    }
}
