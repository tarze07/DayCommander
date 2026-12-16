namespace DayCommander.Core.Tests;

public class PanelStateTests
{
    [Fact]
    public void Lists_parent_link_then_directories_then_files_sorted_by_name()
    {
        using var t = new TempDir();
        t.File("b.txt");
        t.File("a.txt");
        t.Dir("zdir");

        var state = new PanelState(t.Path);
        state.Refresh();

        Assert.Equal(["..", "zdir", "a.txt", "b.txt"], state.Entries.Select(e => e.Name));
    }

    [Fact]
    public void Sort_by_size_descending()
    {
        using var t = new TempDir();
        t.File("small.txt", "1");
        t.File("big.txt", new string('x', 100));

        var state = new PanelState(t.Path) { SortMode = SortMode.Size, SortDescending = true };
        state.Refresh();

        Assert.Equal(["..", "big.txt", "small.txt"], state.Entries.Select(e => e.Name));
    }

    [Fact]
    public void Going_up_puts_cursor_on_directory_we_came_from()
    {
        using var t = new TempDir();
        t.Dir("alpha");
        string child = t.Dir("beta");

        var state = new PanelState(child);
        state.Refresh();
        state.GoToParent();

        Assert.Equal("beta", state.Current?.Name);
    }

    [Fact]
    public void Operation_targets_are_selection_or_current_entry()
    {
        using var t = new TempDir();
        t.File("a.txt");
        t.File("b.log");
        t.File("c.txt");

        var state = new PanelState(t.Path);
        state.Refresh();
        state.SetCursor(1);
        Assert.Equal(["a.txt"], state.GetOperationTargets().Select(e => e.Name));

        state.SelectByPattern("*.txt");
        Assert.Equal(["a.txt", "c.txt"], state.GetOperationTargets().Select(e => e.Name));

        state.InvertSelection();
        Assert.Equal(["b.log"], state.GetOperationTargets().Select(e => e.Name));
    }

    [Fact]
    public void Parent_link_is_never_a_target()
    {
        using var t = new TempDir();
        var state = new PanelState(t.Path);
        state.Refresh();
        state.SetCursor(0);

        Assert.Empty(state.GetOperationTargets());
    }

    [Fact]
    public void Missing_directory_keeps_old_path_and_reports_error()
    {
        using var t = new TempDir();
        var state = new PanelState(t.Path);
        state.Refresh();

        Assert.False(state.ChangeDirectory(System.IO.Path.Combine(t.Path, "nope")));
        Assert.Equal(System.IO.Path.GetFullPath(t.Path), state.CurrentPath);
        Assert.NotNull(state.LastError);
    }
}
