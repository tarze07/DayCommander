using System.Globalization;
using DayCommander.Core;
using Terminal.Gui.Drawing;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;
using Attr = Terminal.Gui.Drawing.Attribute;

namespace DayCommander;

/// <summary>
/// A self-drawn file panel: frame with the current path, a Name/Size/Modified listing,
/// and a mini status line with details of the file under the cursor.
/// </summary>
internal sealed class FilePanelView : View
{
    private const int SizeWidth = 7;
    private const int TimeWidth = 12;

    private int _top;

    public FilePanelView(PanelState state)
    {
        State = state;
        CanFocus = true;
        State.Refresh();
        HasFocusChanged += (_, _) => SetNeedsDraw();
    }

    public PanelState State { get; }

    /// <summary>Raised when a file (not a directory) is activated with Enter or a double click.</summary>
    public event EventHandler<FileEntry>? FileActivated;

    /// <summary>Rows available for entries (frame, header, separator and status line excluded).</summary>
    private int ListHeight => Math.Max(0, Viewport.Height - 5);

    public void Reload(string? keepCursorOn = null)
    {
        State.Refresh(keepCursorOn);
        SetNeedsDraw();
    }

    public void NavigateTo(string path)
    {
        State.ChangeDirectory(path);
        SetNeedsDraw();
    }

    protected override bool OnKeyDown(Key key)
    {
        bool handled = true;

        if (key == Key.CursorUp)
        {
            State.MoveCursor(-1);
        }
        else if (key == Key.CursorDown)
        {
            State.MoveCursor(1);
        }
        else if (key == Key.PageUp || key == Key.CursorLeft)
        {
            State.MoveCursor(-Math.Max(1, ListHeight - 1));
        }
        else if (key == Key.PageDown || key == Key.CursorRight)
        {
            State.MoveCursor(Math.Max(1, ListHeight - 1));
        }
        else if (key == Key.Home)
        {
            State.SetCursor(0);
        }
        else if (key == Key.End)
        {
            State.SetCursor(State.Entries.Count - 1);
        }
        else if (key == Key.InsertChar)
        {
            if (State.Current is { } entry)
            {
                State.ToggleSelection(entry);
            }

            State.MoveCursor(1);
        }
        else if (key == Key.PageUp.WithCtrl)
        {
            State.GoToParent();
        }
        else if (key == Key.PageDown.WithCtrl)
        {
            State.EnterCurrent();
        }
        else
        {
            handled = false;
        }

        if (handled)
        {
            SetNeedsDraw();
        }

        return handled;
    }

    public void ActivateCurrent()
    {
        if (State.Current is not { } entry)
        {
            return;
        }

        if (entry.IsDirectory)
        {
            State.EnterCurrent();
            SetNeedsDraw();
        }
        else
        {
            FileActivated?.Invoke(this, entry);
        }
    }

    protected override bool OnMouseEvent(Mouse mouse)
    {
        if (mouse.Position is not { } pos)
        {
            return false;
        }

        if (mouse.Flags.HasFlag(MouseFlags.WheeledDown))
        {
            State.MoveCursor(3);
        }
        else if (mouse.Flags.HasFlag(MouseFlags.WheeledUp))
        {
            State.MoveCursor(-3);
        }
        else if (mouse.Flags.HasFlag(MouseFlags.LeftButtonClicked) || mouse.Flags.HasFlag(MouseFlags.LeftButtonDoubleClicked))
        {
            SetFocus();
            int row = pos.Y - 2;
            if (row >= 0 && row < ListHeight && _top + row < State.Entries.Count)
            {
                State.SetCursor(_top + row);
                if (mouse.Flags.HasFlag(MouseFlags.LeftButtonDoubleClicked))
                {
                    ActivateCurrent();
                }
            }
        }
        else
        {
            return false;
        }

        SetNeedsDraw();
        return true;
    }

    protected override bool OnDrawingContent(DrawContext? context)
    {
        int w = Viewport.Width;
        int h = Viewport.Height;
        if (w < 10 || h < 6)
        {
            return true;
        }

        int inner = w - 2;
        int nameWidth = Math.Max(4, inner - SizeWidth - TimeWidth - 2);
        bool narrow = inner < 30;
        if (narrow)
        {
            nameWidth = inner;
        }

        // Background
        SetAttribute(Theme.Panel);
        for (int y = 0; y < h; y++)
        {
            AddStr(0, y, new string(' ', w));
        }

        DrawFrame(w, h, nameWidth, narrow);

        // Header
        SetAttribute(Theme.PanelHeader);
        AddStr(1, 1, Center("Name", nameWidth));
        if (!narrow)
        {
            AddStr(1 + nameWidth + 1, 1, Center("Size", SizeWidth));
            AddStr(1 + nameWidth + 1 + SizeWidth + 1, 1, Center("Modify time", TimeWidth));
        }

        // Entries
        int listHeight = ListHeight;
        EnsureCursorVisible(listHeight);
        bool active = HasFocus;

        for (int row = 0; row < listHeight; row++)
        {
            int index = _top + row;
            if (index >= State.Entries.Count)
            {
                break;
            }

            FileEntry entry = State.Entries[index];
            bool isCursor = active && index == State.CursorIndex;
            bool isSelected = State.IsSelected(entry);
            SetAttribute(PickAttribute(entry, isCursor, isSelected));

            string name = (entry.IsDirectory && !entry.IsParentLink ? "/" : isSelected ? "*" : " ") + entry.Name;
            AddStr(1, row + 2, Formatting.Fit(name, nameWidth));

            if (!narrow)
            {
                string size = entry.IsParentLink ? "UP--DIR" : entry.IsDirectory && !entry.SizeCalculated ? "<DIR>" : Formatting.FormatSize(entry.Size);
                string time = entry.IsParentLink ? string.Empty : FormatTime(entry.LastWriteTime);
                AddStr(1 + nameWidth, row + 2, isCursor ? " " : string.Empty);
                AddStr(1 + nameWidth + 1, row + 2, size.PadLeft(SizeWidth));
                if (isCursor)
                {
                    AddStr(1 + nameWidth + 1 + SizeWidth, row + 2, " ");
                }

                AddStr(1 + nameWidth + 1 + SizeWidth + 1, row + 2, Formatting.Fit(time, TimeWidth));
            }
        }

        // Mini status line
        int statusRow = h - 2;
        SetAttribute(State.LastError is null ? Theme.Panel : Theme.Error);
        string status = State.LastError ?? DescribeCurrent();
        AddStr(1, statusRow, Formatting.Fit(status, inner));

        return true;
    }

    private void DrawFrame(int w, int h, int nameWidth, bool narrow)
    {
        SetAttribute(Theme.PanelFrame);
        string horizontal = new('─', w - 2);
        AddStr(0, 0, "┌" + horizontal + "┐");
        AddStr(0, h - 3, "├" + horizontal + "┤");
        AddStr(0, h - 1, "└" + horizontal + "┘");
        for (int y = 1; y < h - 1; y++)
        {
            if (y == h - 3)
            {
                continue;
            }

            AddStr(0, y, "│");
            AddStr(w - 1, y, "│");
        }

        if (!narrow)
        {
            int c1 = 1 + nameWidth;
            int c2 = c1 + 1 + SizeWidth;
            AddStr(c1, 0, "┬");
            AddStr(c2, 0, "┬");
            AddStr(c1, h - 3, "┴");
            AddStr(c2, h - 3, "┴");
            for (int y = 1; y < h - 3; y++)
            {
                AddStr(c1, y, "│");
                AddStr(c2, y, "│");
            }
        }

        // Path in the top border
        string path = " " + State.CurrentPath + " ";
        if (path.Length > w - 4)
        {
            path = " ..." + path[^(w - 8)..];
        }

        SetAttribute(HasFocus ? Theme.ActivePath : Theme.PanelFrame);
        AddStr(Math.Max(1, (w - path.Length) / 2), 0, path);

        // Active filter in the top-left corner
        if (!string.IsNullOrEmpty(State.Filter) && State.Filter != "*")
        {
            SetAttribute(Theme.PanelHeader);
            string filter = $"[{State.Filter}]";
            if (filter.Length < w / 3)
            {
                AddStr(1, 0, filter);
            }
        }

        // Selection summary / free space in the bottom border
        SetAttribute(Theme.Selected);
        string footer = State.SelectedNames.Count > 0
            ? $" {Formatting.FormatSize(State.SelectedBytes)} in {State.SelectedNames.Count} file(s) "
            : Drives.FreeSpaceText(State.CurrentPath) is { } free ? $" {free} " : string.Empty;

        if (footer.Length > 0 && footer.Length < w - 2)
        {
            AddStr((w - footer.Length) / 2, h - 3, footer);
        }
    }

    private static Attr PickAttribute(FileEntry entry, bool isCursor, bool isSelected)
    {
        if (isCursor)
        {
            return isSelected ? Theme.CursorSelected : Theme.Cursor;
        }

        if (isSelected)
        {
            return Theme.Selected;
        }

        if (entry.IsHidden && !entry.IsParentLink)
        {
            return Theme.Hidden;
        }

        if (entry.IsDirectory)
        {
            return Theme.Directory;
        }

        return IsExecutable(entry) ? Theme.Executable : Theme.Panel;
    }

    private static bool IsExecutable(FileEntry entry) =>
        entry.Extension.ToLowerInvariant() is ".exe" or ".com" or ".bat" or ".cmd" or ".ps1";

    private string DescribeCurrent()
    {
        if (State.Current is not { } e)
        {
            return string.Empty;
        }

        if (e.IsParentLink)
        {
            return "UP--DIR";
        }

        string kind = e.IsDirectory ? "<DIR>" : e.Size.ToString("N0", CultureInfo.CurrentCulture) + " B";
        return $"{e.Name}  {kind}  {e.LastWriteTime:yyyy-MM-dd HH:mm}";
    }

    private void EnsureCursorVisible(int listHeight)
    {
        if (listHeight <= 0)
        {
            return;
        }

        int cursor = State.CursorIndex;
        if (cursor < _top)
        {
            _top = cursor;
        }
        else if (cursor >= _top + listHeight)
        {
            _top = cursor - listHeight + 1;
        }

        _top = Math.Clamp(_top, 0, Math.Max(0, State.Entries.Count - listHeight));
    }

    private static string FormatTime(DateTime time) =>
        time.Year == DateTime.Now.Year
            ? time.ToString("MMM dd HH:mm", CultureInfo.InvariantCulture)
            : time.ToString("MMM dd  yyyy", CultureInfo.InvariantCulture);

    private static string Center(string text, int width)
    {
        if (text.Length >= width)
        {
            return text[..width];
        }

        int left = (width - text.Length) / 2;
        return new string(' ', left) + text + new string(' ', width - text.Length - left);
    }
}
