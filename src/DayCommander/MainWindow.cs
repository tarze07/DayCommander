using System.ComponentModel;
using System.Text;
using DayCommander.Core;
using Terminal.Gui.App;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>
/// What the window stopped for, besides quitting: the console (Ctrl+O), or a typed command to run
/// there. <see cref="Command"/> is null for the console alone.
/// </summary>
internal sealed record ConsoleRequest(string Directory, string? Command);

/// <summary>Menu bar, two file panels, a command line and the function key bar.</summary>
internal sealed partial class MainWindow : Runnable
{
    private readonly FilePanelView _left;
    private readonly FilePanelView _right;
    private readonly CommandLineView _commandLine;
    private readonly MenuBar _menuBar;

    private readonly SettingsStore _store;
    private readonly AppSettings _settings;
    private readonly CommandHistory _history;

    public MainWindow(SettingsStore store, AppSettings settings, string leftPath, string rightPath)
        : this(store, settings, CreatePanel(leftPath, settings.Left), CreatePanel(rightPath, settings.Right), CommandHistory.Load(store.HistoryFile))
    {
    }

    /// <summary>
    /// A window over panels that already exist: after the Ctrl+O console the window is made again,
    /// and the panels keep their directories, cursors, selections and sort orders.
    /// </summary>
    public MainWindow(SettingsStore store, AppSettings settings, PanelState left, PanelState right, CommandHistory history, bool rightActive = false)
    {
        _store = store;
        _settings = settings;
        _history = history;
        Theme.Apply(Skins.Find(settings.Skin, store.SkinsDirectory));

        Width = Dim.Fill();
        Height = Dim.Fill();

        _left = new FilePanelView(left) { X = 0, Y = 1, Width = Dim.Percent(50), Height = Dim.Fill(2) };
        _right = new FilePanelView(right) { X = Pos.Right(_left), Y = 1, Width = Dim.Fill(), Height = Dim.Fill(2) };
        _commandLine = new CommandLineView { X = 0, Y = Pos.AnchorEnd(2), Width = Dim.Fill() };
        KeyBarView keyBar = new() { X = 0, Y = Pos.AnchorEnd(1), Width = Dim.Fill() };

        _left.FileActivated += (_, entry) => OpenFile(entry);
        _right.FileActivated += (_, entry) => OpenFile(entry);
        _activePanel = _left;
        _left.HasFocusChanged += (_, e) => OnPanelFocusChanged(_left, e.NewValue);
        _right.HasFocusChanged += (_, e) => OnPanelFocusChanged(_right, e.NewValue);
        // The prompt shows the active panel's directory, so follow every directory change.
        _left.State.DirectoryChanged += OnDirectoryChanged;
        _right.State.DirectoryChanged += OnDirectoryChanged;
        keyBar.FunctionKeyClicked += (_, n) => HandleFunctionKey(n);

        _menuBar = BuildMenuBar();

        Add(_menuBar, _left, _right, _commandLine, keyBar);
        if (rightActive)
        {
            _activePanel = _right;
            _right.SetFocus();
        }
        else
        {
            _left.SetFocus();
        }

        UpdatePrompt();
    }

    /// <summary>Set when the window stopped for the console rather than to quit.</summary>
    public ConsoleRequest? Request { get; private set; }

    /// <summary>True when the right panel is the active one.</summary>
    public bool RightActive => Active == _right;

    internal CommandHistory History => _history;

    internal string CommandText => _commandLine.Command;

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            // The panel states outlive this window when it is made again after the console.
            _left.State.DirectoryChanged -= OnDirectoryChanged;
            _right.State.DirectoryChanged -= OnDirectoryChanged;
        }

        base.Dispose(disposing);
    }

    private void OnDirectoryChanged(object? sender, EventArgs e) => UpdatePrompt();

    private FilePanelView _activePanel = null!;

    // For the UI tests.
    internal PanelState LeftState => _left.State;
    internal PanelState RightState => _right.State;
    internal PanelState ActiveState => Active.State;

    /// <summary>A problem to show once the window is up, e.g. an unreadable settings file.</summary>
    public string? StartupWarning { get; init; }

    protected override void OnIsRunningChanged(bool newIsRunning)
    {
        base.OnIsRunningChanged(newIsRunning);
        if (newIsRunning && StartupWarning is { } warning)
        {
            App?.Invoke(() => Dialogs.Error(App!, "Settings", warning + "\nDefault settings are used."));
        }
    }

    /// <summary>
    /// The panel the user works in. Tracked explicitly, because while a menu or dialog is open
    /// neither panel has focus.
    /// </summary>
    private FilePanelView Active => _activePanel;

    private FilePanelView Passive => Active == _left ? _right : _left;

    protected override bool OnKeyDown(Key key)
    {
        // Function keys
        for (int n = 1; n <= 10; n++)
        {
            if (key == FunctionKey(n))
            {
                HandleFunctionKey(n);
                return true;
            }
        }

        if (key == Key.Tab)
        {
            Passive.SetFocus();
            return true;
        }

        if (key == Key.Esc)
        {
            _commandLine.Command = string.Empty;
            _history.Reset();
            return true;
        }

        if (key == Key.O.WithCtrl)
        {
            // Hide the panels: the console with the output of the commands, as in mc.
            StopForConsole(new ConsoleRequest(Active.State.CurrentPath, null));
            return true;
        }

        if (key == Key.P.WithAlt)
        {
            if (_history.Older(_commandLine.Command) is { } older)
            {
                _commandLine.Command = older;
            }

            return true;
        }

        if (key == Key.N.WithAlt)
        {
            if (_history.Newer() is { } newer)
            {
                _commandLine.Command = newer;
            }

            return true;
        }

        if (key == Key.H.WithAlt)
        {
            ShowHistory();
            return true;
        }

        if (key == Key.Enter)
        {
            // Enter is handled here, not in the panel: a typed command wins over the file under the cursor.
            if (_commandLine.Command.Length > 0)
            {
                ExecuteCommandLine();
            }
            else
            {
                Active.ActivateCurrent();
            }

            return true;
        }

        if (key == Key.Backspace)
        {
            if (_commandLine.Command.Length > 0)
            {
                _commandLine.Command = _commandLine.Command[..^1];
            }
            else
            {
                Active.State.GoToParent();
                Active.SetNeedsDraw();
            }

            return true;
        }

        if (key == Key.R.WithCtrl)
        {
            Active.Reload();
            Passive.Reload();
            return true;
        }

        if (key == Key.U.WithCtrl)
        {
            SwapPanels();
            return true;
        }

        if (key == Key.F7.WithAlt)
        {
            Guard(FindFile);
            return true;
        }

        if (key == Key.F1.WithAlt)
        {
            ChooseDrive(_left);
            return true;
        }

        if (key == Key.F2.WithAlt)
        {
            ChooseDrive(_right);
            return true;
        }

        if (key == Key.Enter.WithAlt || key == Key.Enter.WithCtrl)
        {
            // Put the current file name on the command line (Ctrl+Enter in mc).
            if (Active.State.Current is { IsParentLink: false } entry)
            {
                _commandLine.Command += Quote(entry.Name) + " ";
            }

            return true;
        }

        if (TryGetPrintable(key, out string text))
        {
            if (_commandLine.Command.Length == 0 && HandleSelectionKey(text))
            {
                return true;
            }

            _commandLine.Command += text;
            return true;
        }

        return base.OnKeyDown(key);
    }

    private static Key FunctionKey(int n) => n switch
    {
        1 => Key.F1, 2 => Key.F2, 3 => Key.F3, 4 => Key.F4, 5 => Key.F5,
        6 => Key.F6, 7 => Key.F7, 8 => Key.F8, 9 => Key.F9, _ => Key.F10,
    };

    private void OnPanelFocusChanged(FilePanelView panel, bool hasFocus)
    {
        if (Request is not null)
        {
            // Stopped for the console: keep the active side for the window made afterwards,
            // whatever focus does while this one closes.
            return;
        }

        if (hasFocus && _activePanel != panel)
        {
            FilePanelView previous = _activePanel;
            _activePanel = panel;
            previous.SetNeedsDraw();
        }

        UpdatePrompt();
    }

    private void HandleFunctionKey(int n) => Guard(() =>
    {
            switch (n)
            {
                case 1: ShowHelp(); break;
                case 2: Dialogs.Info(App!, "Menu", "User menu is not implemented yet."); break;
                case 3: ViewCurrent(); break;
                case 4: EditCurrent(); break;
                case 5: CopyOrMove(move: false); break;
                case 6: CopyOrMove(move: true); break;
                case 7: MakeDirectory(); break;
                case 8: DeleteTargets(); break;
                case 9: OpenMenu(); break;
                case 10: Quit(); break;
            }
    });

    /// <summary>Runs a user command and turns file system errors into an error box.</summary>
    private void Guard(Action action)
    {
        try
        {
            action();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or Win32Exception or ArgumentException)
        {
            Dialogs.Error(App!, "Error", ex.Message);
            Active.Reload();
            Passive.Reload();
        }
    }

    private bool HandleSelectionKey(string text)
    {
        PanelState state = Active.State;
        switch (text)
        {
            case "+":
                if (Dialogs.Input(App!, "Select", "Select files matching:", "*") is { } select)
                {
                    state.SelectByPattern(select);
                }

                break;
            case "\\":
                if (Dialogs.Input(App!, "Unselect", "Unselect files matching:", "*") is { } unselect)
                {
                    state.SelectByPattern(unselect, select: false);
                }

                break;
            case "*":
                state.InvertSelection();
                break;
            default:
                return false;
        }

        Active.SetNeedsDraw();
        return true;
    }

    private void OpenFile(FileEntry entry)
    {
        try
        {
            ShellRunner.OpenWithAssociation(entry.FullPath, Active.State.CurrentPath);
        }
        catch (Exception ex) when (ex is Win32Exception or InvalidOperationException)
        {
            Dialogs.Error(App!, "Open", $"Cannot open {entry.Name}:\n{ex.Message}");
        }
    }

    private void ExecuteCommandLine()
    {
        string command = _commandLine.Command.Trim();
        _commandLine.Command = string.Empty;
        PanelState state = Active.State;
        if (command.Length == 0)
        {
            return;
        }

        if (_history.Push(command) is { } error)
        {
            Dialogs.Error(App!, "History", $"Cannot save the command history:\n{error}");
        }

        // Built-in "cd" so the panel follows, like in mc.
        if (ShellCommand.CdTarget(command, state.CurrentPath) is { } target)
        {
            if (!state.ChangeDirectory(target))
            {
                Dialogs.Error(App!, "cd", state.LastError ?? "Cannot change directory.");
            }

            Active.SetNeedsDraw();
            return;
        }

        // The command runs in the console, where Ctrl+O shows its output later, as in mc.
        StopForConsole(new ConsoleRequest(state.CurrentPath, command));
    }

    private void StopForConsole(ConsoleRequest request)
    {
        Request = request;
        App!.RequestStop(this);
    }

    private void ShowHistory()
    {
        if (_history.Items.Count == 0)
        {
            Dialogs.Info(App!, "Command history", "No commands yet.");
            return;
        }

        // Newest at the bottom, as typed; the cursor starts there.
        IReadOnlyList<string> items = _history.Items;
        if (Dialogs.Choose(App!, "Command history", items, selected: items.Count - 1) is { } i)
        {
            _commandLine.Command = items[i];
            _history.Reset();
        }
    }

    private void ViewCurrent()
    {
        if (Active.State.Current is not { IsDirectory: false } entry)
        {
            return;
        }

        App!.Run(ViewerWindow.FromFile(entry.FullPath));
    }

    private void EditCurrent()
    {
        if (Active.State.Current is not { IsDirectory: false } entry)
        {
            return;
        }

        ShellRunner.Edit(entry.FullPath, _settings.Editor);
    }

    private void CopyOrMove(bool move)
    {
        IReadOnlyList<FileEntry> targets = Active.State.GetOperationTargets();
        if (targets.Count == 0)
        {
            return;
        }

        string verb = move ? "Move/rename" : "Copy";
        string what = targets.Count == 1 ? $"\"{targets[0].Name}\"" : $"{targets.Count} files/directories";

        // Single item moved within the same directory = rename.
        string initial = Passive.State.CurrentPath;
        string? destination = Dialogs.Input(App!, verb, $"{verb} {what} to:", initial);
        if (string.IsNullOrWhiteSpace(destination))
        {
            return;
        }

        destination = Path.GetFullPath(Path.Combine(Active.State.CurrentPath, destination.Trim()));

        List<TransferItem> items;

        if (targets.Count == 1 && !Directory.Exists(destination))
        {
            // Destination is a new name for the single item.
            FileEntry source = targets[0];
            string? parent = Path.GetDirectoryName(destination);
            if (parent is null || !Directory.Exists(parent))
            {
                Dialogs.Error(App!, verb, $"Target directory does not exist:\n{parent}");
                return;
            }

            bool sameDirectory = string.Equals(Path.GetDirectoryName(source.FullPath), parent, StringComparison.OrdinalIgnoreCase);
            if (move && sameDirectory && !File.Exists(destination))
            {
                // Plain rename: instant, no progress needed.
                FileOperations.Rename(source, Path.GetFileName(destination));
                Active.Reload(Path.GetFileName(destination));
                Passive.Reload();
                return;
            }

            items = [new TransferItem(source, destination)];
        }
        else
        {
            items = targets.Select(t => new TransferItem(t, Path.Combine(destination, t.Name))).ToList();
        }

        // Existing files are asked about one by one, from the worker thread, while the copy waits.
        IApplication app = App!;
        ConflictResolver conflicts = _settings.ConfirmOverwrite
            ? ConflictResolver.Ask(c => ConflictDialog.AskFromWorker(app, c))
            : ConflictResolver.OverwriteAll();

        OperationResult result = ProgressDialog.Run(
            app,
            move ? "Move" : "Copy",
            showBytes: true,
            (progress, ct) => FileOperations.Transfer(items, move, conflicts, progress, ct));

        Active.State.ClearSelection();
        Active.Reload();
        Passive.Reload();
        Dialogs.ShowResult(App!, verb, result);
    }

    private void MakeDirectory()
    {
        string? name = Dialogs.Input(App!, "Make directory", "Enter directory name:", string.Empty);
        if (string.IsNullOrWhiteSpace(name))
        {
            return;
        }

        string created = FileOperations.CreateDirectory(Active.State.CurrentPath, name);
        Active.Reload(Path.GetFileName(created));
        Passive.Reload();
    }

    private void DeleteTargets()
    {
        IReadOnlyList<FileEntry> targets = Active.State.GetOperationTargets();
        if (targets.Count == 0)
        {
            return;
        }

        string what = targets.Count == 1 ? $"\"{targets[0].Name}\"" : $"{targets.Count} files/directories";
        if (_settings.ConfirmDelete && !Dialogs.Confirm(App!, "Delete", $"Delete {what}?"))
        {
            return;
        }

        OperationResult result = ProgressDialog.Run(
            App!,
            "Delete",
            showBytes: false,
            (progress, ct) => FileOperations.Delete(targets, progress, ct));
        Active.State.ClearSelection();
        Active.Reload();
        Passive.Reload();
        Dialogs.ShowResult(App!, "Delete", result);
    }

    private void ChooseSort(FilePanelView panel)
    {
        string[] options = ["Name", "Extension", "Size", "Modify time"];
        int? choice = Dialogs.Choose(App!, "Sort order", options);
        if (choice is not { } i)
        {
            return;
        }

        SortMode mode = (SortMode)i;
        PanelState state = panel.State;

        // Choosing the current order again reverses it, as a quick way to sort descending.
        state.SortDescending = state.SortMode == mode && !state.SortDescending;
        state.SortMode = mode;
        panel.Reload();
    }

    private void ChooseDrive(FilePanelView panel)
    {
        IReadOnlyList<DriveEntry> drives = Drives.GetReadyDrives();
        int? choice = Dialogs.Choose(App!, "Drive", drives.Select(d => $"{d.RootPath,-6} {d.Label}").ToList());
        if (choice is { } i)
        {
            panel.NavigateTo(drives[i].RootPath);
            panel.SetFocus();
        }
    }

    private void SwapPanels()
    {
        string left = _left.State.CurrentPath;
        string right = _right.State.CurrentPath;
        _left.NavigateTo(right);
        _right.NavigateTo(left);
    }

    private void ShowHelp()
    {
        var sb = new StringBuilder();
        sb.AppendLine($"DayCommander {Program.Version} - keyboard");
        sb.AppendLine();
        sb.AppendLine("Tab            switch panel");
        sb.AppendLine("Enter          open directory / file (or run command line)");
        sb.AppendLine("Backspace      parent directory");
        sb.AppendLine("Insert         select / unselect file");
        sb.AppendLine("+  \\  *        select by mask / unselect / invert");
        sb.AppendLine("F3 / F4        view / edit");
        sb.AppendLine("F5 / F6        copy / move or rename");
        sb.AppendLine("F7 / F8        make directory / delete");
        sb.AppendLine("F9             pull-down menu (Left / File / Command / Right)");
        sb.AppendLine("F10            quit");
        sb.AppendLine("Alt+F1/Alt+F2  choose drive for left / right panel");
        sb.AppendLine("Alt+F7         find file (name mask, content, regex)");
        sb.AppendLine("Ctrl+R         refresh    Ctrl+U  swap panels");
        sb.AppendLine("Ctrl+Enter     put file name on the command line");
        sb.AppendLine("Ctrl+O         hide the panels: the console with command output");
        sb.AppendLine("Alt+P / Alt+N  previous / next command,  Alt+H  history");
        sb.AppendLine();
        sb.AppendLine("Menu Left/Right: sort order, filter, hidden files, drive, rescan");
        sb.AppendLine("Menu Command:    find file, swap panels, compare directories, directory sizes");
        sb.AppendLine("Menu Options:    configuration, confirmations, editor, skin, save setup");
        sb.AppendLine($"Settings file:   {_store.FilePath}");
        sb.AppendLine();
        sb.AppendLine("Typing goes to the command line; 'cd <dir>' changes the panel directory.");
        sb.AppendLine("Commands typed below the panels run in the console; Ctrl+O shows their output.");
        sb.AppendLine($"Command history: {_store.HistoryFile}");
        App!.Run(ViewerWindow.FromText("Help", sb.ToString()));
    }

    private void Quit()
    {
        if (_settings.ConfirmQuit && !Dialogs.Confirm(App!, "DayCommander", "Do you really want to quit?"))
        {
            return;
        }

        if (_settings.AutoSaveSetup)
        {
            SaveSetup(showConfirmation: false);
        }

        App!.RequestStop(this);
    }

    private static PanelState CreatePanel(string path, PanelSettings saved)
    {
        var state = new PanelState(path);
        saved.ApplyTo(state);
        return state;
    }

    private void UpdatePrompt()
    {
        _commandLine.Prompt = Active.State.CurrentPath + "> ";
    }

    private static bool TryGetPrintable(Key key, out string text)
    {
        text = string.Empty;
        if (key.IsCtrl || key.IsAlt)
        {
            return false;
        }

        System.Text.Rune rune = key.AsRune;
        if (rune.Value == 0 || System.Text.Rune.IsControl(rune))
        {
            return false;
        }

        text = rune.ToString();
        return true;
    }

    private static string Quote(string name) => name.Contains(' ') ? $"\"{name}\"" : name;
}
