using DayCommander.Core;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>The F9 pull-down menu: Left, File, Command, Options, Right (like mc).</summary>
internal sealed partial class MainWindow
{
    private MenuItem? _rightMenuFirst;

    private MenuBar BuildMenuBar()
    {
        MenuBar bar = new();

        bar.Add(PanelMenu("_Left", () => _left, Key.F1.WithAlt, out _));

        bar.Add(new MenuBarItem("_File",
        [
            Item("_View", Key.F3, ViewCurrent),
            Item("_Edit", Key.F4, EditCurrent),
            Item("_Copy", Key.F5, () => CopyOrMove(move: false)),
            Item("_Rename/Move", Key.F6, () => CopyOrMove(move: true)),
            Item("_Mkdir", Key.F7, MakeDirectory),
            Item("_Delete", Key.F8, DeleteTargets),
            new Line(),
            Item("_Select group", null, () => HandleSelectionKey("+"), "+"),
            Item("_Unselect group", null, () => HandleSelectionKey("\\"), "\\"),
            Item("_Invert selection", null, () => HandleSelectionKey("*"), "*"),
            new Line(),
            Item("E_xit", Key.F10, Quit),
        ]));

        bar.Add(new MenuBarItem("_Command",
        [
            Item("_Find file...", Key.F7.WithAlt, FindFile),
            Item("_Swap panels", Key.U.WithCtrl, SwapPanels),
            Item("_Compare directories...", null, CompareDirectories),
            Item("Show directory si_zes", null, CalculateDirectorySizes),
            new Line(),
            Item("_Help", Key.F1, ShowHelp),
        ]));

        bar.Add(OptionsMenu());

        bar.Add(PanelMenu("_Right", () => _right, Key.F2.WithAlt, out _rightMenuFirst));

        return bar;
    }

    private MenuBarItem PanelMenu(string title, Func<FilePanelView> panel, Key driveKey, out MenuItem first)
    {
        first = Item("_Sort order...", null, () => ChooseSort(panel()));

        return new MenuBarItem(title,
        [
            first,
            Item("_Filter...", null, () => SetFilter(panel())),
            Item("Show/hide _hidden files", null, () => ToggleHidden(panel())),
            new Line(),
            Item("_Drive...", driveKey, () => ChooseDrive(panel())),
            Item("_Rescan", Key.R.WithCtrl, () => panel().Reload()),
        ]);
    }

    /// <summary>
    /// A menu entry. <paramref name="key"/> is only shown as a hint: the keys themselves are
    /// handled by <see cref="OnKeyDown"/>, so they work with the menu closed as well.
    /// </summary>
    private MenuItem Item(string title, Key? key, Action action, string? hint = null)
    {
        MenuItem item = new() { Title = title, Action = () => Guard(action) };
        if (key is not null)
        {
            item.Key = key;
        }
        else if (hint is not null)
        {
            item.HelpText = hint;
        }

        return item;
    }

    /// <summary>F9: open the menu on the side of the active panel, like mc.</summary>
    private void OpenMenu()
    {
        // HotKey activates the bar (it takes the keyboard) and opens the first menu, "Left".
        _menuBar.InvokeCommand(Command.HotKey);

        if (Active == _right && _rightMenuFirst is not null)
        {
            _menuBar.OpenAndSelect(_rightMenuFirst);
        }
    }

    private void SetFilter(FilePanelView panel)
    {
        string? mask = Dialogs.Input(App!, "Filter", "Show only files matching (empty = all):", panel.State.Filter ?? "*");
        if (mask is null)
        {
            return;
        }

        mask = mask.Trim();
        panel.State.Filter = mask is "" or "*" or "*.*" ? null : mask;
        panel.Reload();
    }

    private static void ToggleHidden(FilePanelView panel)
    {
        panel.State.ShowHidden = !panel.State.ShowHidden;
        panel.Reload();
    }

    private void CompareDirectories()
    {
        int? choice = Dialogs.Choose(App!, "Compare directories", ["Quick (newer)", "Size only", "Thorough (content)"]);
        if (choice is not { } mode)
        {
            return;
        }

        (IReadOnlyList<string> left, IReadOnlyList<string> right) =
            DirectoryCompare.Compare(_left.State.Entries, _right.State.Entries, (CompareMode)mode);

        _left.State.ClearSelection();
        _right.State.ClearSelection();
        _left.State.Select(left);
        _right.State.Select(right);
        _left.SetNeedsDraw();
        _right.SetNeedsDraw();

        if (left.Count == 0 && right.Count == 0)
        {
            Dialogs.Info(App!, "Compare directories", "The directories contain the same files.");
        }
    }

    private SearchOptions? _lastSearch;

    /// <summary>Alt+F7: find files by name and content, then jump to a result.</summary>
    private void FindFile()
    {
        // A new search starts in the active panel; "Again" keeps the previous form as it was.
        SearchOptions options = (_lastSearch ?? new SearchOptions { StartDirectory = Active.State.CurrentPath })
            with { StartDirectory = Active.State.CurrentPath };

        while (true)
        {
            if (FindForm.Ask(App!, options) is not { } chosen)
            {
                return;
            }

            _lastSearch = options = chosen;
            (FindOutcome outcome, SearchHit? hit) = FindResultsDialog.Run(App!, chosen);

            if (outcome == FindOutcome.Again)
            {
                continue;
            }

            if (outcome == FindOutcome.GoTo && hit is not null)
            {
                Active.NavigateTo(hit.Directory);
                Active.State.FocusEntry(hit.Name);
                Active.SetFocus();
                Active.SetNeedsDraw();
            }

            return;
        }
    }

    /// <summary>Calculates total sizes of the selected directories (or the one under the cursor, or all).</summary>
    private void CalculateDirectorySizes()
    {
        PanelState state = Active.State;
        List<FileEntry> dirs = state.GetOperationTargets().Where(e => e.IsDirectory).ToList();
        if (dirs.Count == 0)
        {
            dirs = state.Entries.Where(e => e.IsDirectory && !e.IsParentLink).ToList();
        }

        if (dirs.Count == 0)
        {
            return;
        }

        var sizes = new Dictionary<string, long>();
        OperationResult result = ProgressDialog.Run(App!, "Directory sizes", showBytes: false, (progress, ct) =>
        {
            var r = new OperationResult();
            progress.SetTotals(dirs.Count, 0);
            foreach (FileEntry dir in dirs)
            {
                if (ct.IsCancellationRequested)
                {
                    r.Cancelled = true;
                    break;
                }

                progress.StartFile(dir.Name, 0);
                sizes[dir.Name] = FileOperations.Measure([dir]).Bytes;
                progress.CompleteFile();
                r.Succeeded++;
            }

            return r;
        });

        foreach ((string name, long size) in sizes)
        {
            state.SetDirectorySize(name, size);
        }

        Active.SetNeedsDraw();
        if (result.HasErrors)
        {
            Dialogs.ShowResult(App!, "Directory sizes", result);
        }
    }
}
