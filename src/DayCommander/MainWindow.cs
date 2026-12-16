using System.ComponentModel;
using System.Text;
using DayCommander.Core;
using Terminal.Gui.App;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>Two file panels, a command line and the function key bar.</summary>
internal sealed class MainWindow : Runnable
{
    private readonly FilePanelView _left;
    private readonly FilePanelView _right;
    private readonly CommandLineView _commandLine;

    public MainWindow()
        : this(Environment.CurrentDirectory, Environment.CurrentDirectory)
    {
    }

    public MainWindow(string leftPath, string rightPath)
    {
        Width = Dim.Fill();
        Height = Dim.Fill();

        _left = new FilePanelView(new PanelState(leftPath)) { X = 0, Y = 0, Width = Dim.Percent(50), Height = Dim.Fill(2) };
        _right = new FilePanelView(new PanelState(rightPath)) { X = Pos.Right(_left), Y = 0, Width = Dim.Fill(), Height = Dim.Fill(2) };
        _commandLine = new CommandLineView { X = 0, Y = Pos.AnchorEnd(2), Width = Dim.Fill() };
        KeyBarView keyBar = new() { X = 0, Y = Pos.AnchorEnd(1), Width = Dim.Fill() };

        _left.FileActivated += (_, entry) => OpenFile(entry);
        _right.FileActivated += (_, entry) => OpenFile(entry);
        _left.HasFocusChanged += (_, _) => UpdatePrompt();
        _right.HasFocusChanged += (_, _) => UpdatePrompt();
        keyBar.FunctionKeyClicked += (_, n) => HandleFunctionKey(n);

        Add(_left, _right, _commandLine, keyBar);
        _left.SetFocus();
        UpdatePrompt();
    }

    private FilePanelView Active => _right.HasFocus ? _right : _left;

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

    private void HandleFunctionKey(int n)
    {
        try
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
                case 9: ChooseSort(); break;
                case 10: Quit(); break;
            }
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

        // Built-in "cd" so the panel follows, like in mc.
        if (command.Equals("cd", StringComparison.OrdinalIgnoreCase) || command.StartsWith("cd ", StringComparison.OrdinalIgnoreCase))
        {
            string arg = command.Length > 2 ? command[3..].Trim().Trim('"') : Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            arg = arg == "~" ? Environment.GetFolderPath(Environment.SpecialFolder.UserProfile) : arg;
            string target = Path.GetFullPath(Path.Combine(state.CurrentPath, arg));
            if (!state.ChangeDirectory(target))
            {
                Dialogs.Error(App!, "cd", state.LastError ?? "Cannot change directory.");
            }

            Active.SetNeedsDraw();
            return;
        }

        string output = ShellRunner.RunCaptured(command, state.CurrentPath);
        App!.Run(ViewerWindow.FromText($"$ {command}", output));
        Active.Reload();
        Passive.Reload();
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

        ShellRunner.Edit(entry.FullPath);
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

        OperationResult result;
        if (targets.Count == 1 && !Directory.Exists(destination))
        {
            // Destination is a new name: copy/rename the single item.
            result = SingleToName(targets[0], destination, move);
        }
        else
        {
            bool overwrite = AskOverwrite(targets, destination);
            result = move
                ? FileOperations.Move(targets, destination, overwrite)
                : FileOperations.Copy(targets, destination, overwrite);
        }

        Active.State.ClearSelection();
        Active.Reload();
        Passive.Reload();
        Dialogs.ShowResult(App!, verb, result);
    }

    private OperationResult SingleToName(FileEntry source, string destination, bool move)
    {
        var result = new OperationResult();
        string? parent = Path.GetDirectoryName(destination);
        if (parent is null || !Directory.Exists(parent))
        {
            result.Errors.Add($"Target directory does not exist: {parent}");
            return result;
        }

        if (move && string.Equals(Path.GetDirectoryName(source.FullPath), parent, StringComparison.OrdinalIgnoreCase))
        {
            FileOperations.Rename(source, Path.GetFileName(destination));
            result.Succeeded++;
            return result;
        }

        // Copy/move into "parent" under a new name: do it through a temporary entry with the new name.
        string newName = Path.GetFileName(destination);
        bool overwrite = File.Exists(destination) && Dialogs.Confirm(App!, "Overwrite", $"{newName} exists. Overwrite?");
        if (File.Exists(destination) && !overwrite)
        {
            return result;
        }

        if (source.IsDirectory)
        {
            OperationResult r = move ? FileOperations.Move([source], parent, overwrite) : FileOperations.Copy([source], parent, overwrite);
            if (!r.HasErrors && newName != source.Name)
            {
                Directory.Move(Path.Combine(parent, source.Name), destination);
            }

            return r;
        }

        if (move)
        {
            File.Move(source.FullPath, destination, overwrite);
        }
        else
        {
            File.Copy(source.FullPath, destination, overwrite);
        }

        result.Succeeded++;
        return result;
    }

    private bool AskOverwrite(IReadOnlyList<FileEntry> targets, string destination)
    {
        int conflicts = targets.Count(t => File.Exists(Path.Combine(destination, t.Name)) || Directory.Exists(Path.Combine(destination, t.Name)));
        return conflicts > 0 && Dialogs.Confirm(App!, "Overwrite", $"{conflicts} item(s) already exist in the target. Overwrite them?");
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
        if (!Dialogs.Confirm(App!, "Delete", $"Delete {what}?"))
        {
            return;
        }

        OperationResult result = FileOperations.Delete(targets);
        Active.State.ClearSelection();
        Active.Reload();
        Passive.Reload();
        Dialogs.ShowResult(App!, "Delete", result);
    }

    private void ChooseSort()
    {
        string[] options = ["Name", "Extension", "Size", "Modify time", "Reverse order", "Toggle hidden files"];
        int? choice = Dialogs.Choose(App!, "Sort / view", options);
        PanelState state = Active.State;
        switch (choice)
        {
            case 0: state.SortMode = SortMode.Name; break;
            case 1: state.SortMode = SortMode.Extension; break;
            case 2: state.SortMode = SortMode.Size; break;
            case 3: state.SortMode = SortMode.Time; break;
            case 4: state.SortDescending = !state.SortDescending; break;
            case 5: state.ShowHidden = !state.ShowHidden; break;
            default: return;
        }

        Active.Reload();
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
        sb.AppendLine("DayCommander - keyboard");
        sb.AppendLine();
        sb.AppendLine("Tab            switch panel");
        sb.AppendLine("Enter          open directory / file (or run command line)");
        sb.AppendLine("Backspace      parent directory");
        sb.AppendLine("Insert         select / unselect file");
        sb.AppendLine("+  \\  *        select by mask / unselect / invert");
        sb.AppendLine("F3 / F4        view / edit");
        sb.AppendLine("F5 / F6        copy / move or rename");
        sb.AppendLine("F7 / F8        make directory / delete");
        sb.AppendLine("F9             sort and view options");
        sb.AppendLine("F10            quit");
        sb.AppendLine("Alt+F1/Alt+F2  choose drive for left / right panel");
        sb.AppendLine("Ctrl+R         refresh    Ctrl+U  swap panels");
        sb.AppendLine("Ctrl+Enter     put file name on the command line");
        sb.AppendLine();
        sb.AppendLine("Typing goes to the command line; 'cd <dir>' changes the panel directory.");
        App!.Run(ViewerWindow.FromText("Help", sb.ToString()));
    }

    private void Quit()
    {
        if (Dialogs.Confirm(App!, "DayCommander", "Do you really want to quit?"))
        {
            App!.RequestStop(this);
        }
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
