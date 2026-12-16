using System.Text;
using Terminal.Gui.Drawing;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;
using Terminal.Gui.Views;

namespace DayCommander;

/// <summary>Full-screen read-only viewer (F3): text mode, or hex mode for binary files (F4 toggles).</summary>
internal sealed class ViewerWindow : Runnable
{
    private const int MaxBytes = 16 * 1024 * 1024;

    private readonly string _title;
    private readonly byte[] _data;
    private readonly bool _truncated;
    private List<string> _lines = [];
    private bool _hex;
    private int _top;
    private int _left;

    public ViewerWindow(string title, byte[] data, bool truncated)
    {
        _title = title;
        _data = data;
        _truncated = truncated;
        _hex = LooksBinary(data);
        CanFocus = true;
        Width = Dim.Fill();
        Height = Dim.Fill();
        Rebuild();
    }

    /// <summary>Opens a file; in text mode, <paramref name="line"/> (1-based) is scrolled to the top.</summary>
    public static ViewerWindow FromFile(string path, int line = 1)
    {
        ViewerWindow viewer = FromFileCore(path);
        if (!viewer._hex && line > 1)
        {
            viewer._top = line - 1; // clamped to the text when drawn
        }

        return viewer;
    }

    private static ViewerWindow FromFileCore(string path)
    {
        using FileStream fs = new(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
        int length = (int)Math.Min(fs.Length, MaxBytes);
        byte[] buffer = new byte[length];
        fs.ReadExactly(buffer, 0, length);
        return new ViewerWindow(path, buffer, fs.Length > MaxBytes);
    }

    public static ViewerWindow FromText(string title, string text) =>
        new(title, Encoding.UTF8.GetBytes(text), truncated: false);

    private int PageHeight => Math.Max(1, Viewport.Height - 1);

    private void Rebuild()
    {
        _lines = _hex ? BuildHex(_data) : BuildText(_data);
        _top = 0;
        _left = 0;
    }

    protected override bool OnKeyDown(Key key)
    {
        if (key == Key.Esc || key == Key.F3 || key == Key.F10 || key == Key.Q)
        {
            App?.RequestStop(this);
            return true;
        }

        if (key == Key.F4)
        {
            _hex = !_hex;
            Rebuild();
        }
        else if (key == Key.CursorDown || key == Key.Enter)
        {
            _top++;
        }
        else if (key == Key.CursorUp)
        {
            _top--;
        }
        else if (key == Key.PageDown || key == Key.Space)
        {
            _top += PageHeight;
        }
        else if (key == Key.PageUp || key == Key.Backspace)
        {
            _top -= PageHeight;
        }
        else if (key == Key.Home)
        {
            _top = 0;
            _left = 0;
        }
        else if (key == Key.End)
        {
            _top = int.MaxValue;
        }
        else if (key == Key.CursorRight)
        {
            _left += 8;
        }
        else if (key == Key.CursorLeft)
        {
            _left = Math.Max(0, _left - 8);
        }
        else
        {
            return base.OnKeyDown(key);
        }

        SetNeedsDraw();
        return true;
    }

    protected override bool OnMouseEvent(Mouse mouse)
    {
        if (mouse.Flags.HasFlag(MouseFlags.WheeledDown))
        {
            _top += 3;
        }
        else if (mouse.Flags.HasFlag(MouseFlags.WheeledUp))
        {
            _top -= 3;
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
        int page = PageHeight;
        _top = Math.Clamp(_top, 0, Math.Max(0, _lines.Count - page));

        SetAttribute(Theme.ViewerStatus);
        int percent = _lines.Count <= page ? 100 : (int)((_top + page) * 100L / _lines.Count);
        string status = $" {_title}  {(_hex ? "HEX" : "TEXT")}  line {_top + 1}/{_lines.Count}  {percent}%{(_truncated ? "  [truncated]" : string.Empty)}   F4 hex/text  Esc close ";
        AddStr(0, 0, Core.Formatting.Fit(status, w));

        SetAttribute(Theme.Viewer);
        for (int row = 0; row < page; row++)
        {
            int index = _top + row;
            string line = index < _lines.Count ? _lines[index] : string.Empty;
            line = _left < line.Length ? line[_left..] : string.Empty;
            AddStr(0, row + 1, line.Length > w ? line[..w] : line.PadRight(w));
        }

        return true;
    }

    private static bool LooksBinary(byte[] data)
    {
        int probe = Math.Min(data.Length, 8000);
        for (int i = 0; i < probe; i++)
        {
            if (data[i] == 0)
            {
                return true;
            }
        }

        return false;
    }

    private static List<string> BuildText(byte[] data)
    {
        string text = Encoding.UTF8.GetString(data);
        var lines = new List<string>();
        foreach (string raw in text.Split('\n'))
        {
            var sb = new StringBuilder(raw.Length);
            foreach (char c in raw.TrimEnd('\r'))
            {
                if (c == '\t')
                {
                    sb.Append(' ', 8 - (sb.Length % 8));
                }
                else
                {
                    sb.Append(char.IsControl(c) ? '.' : c);
                }
            }

            lines.Add(sb.ToString());
        }

        return lines;
    }

    private static List<string> BuildHex(byte[] data)
    {
        var lines = new List<string>((data.Length / 16) + 1);
        var sb = new StringBuilder(80);
        for (int offset = 0; offset < data.Length; offset += 16)
        {
            sb.Clear();
            sb.Append(offset.ToString("X8")).Append("  ");
            int count = Math.Min(16, data.Length - offset);
            for (int i = 0; i < 16; i++)
            {
                sb.Append(i < count ? data[offset + i].ToString("X2") + " " : "   ");
                if (i == 7)
                {
                    sb.Append(' ');
                }
            }

            sb.Append(' ');
            for (int i = 0; i < count; i++)
            {
                byte b = data[offset + i];
                sb.Append(b is >= 32 and < 127 ? (char)b : '.');
            }

            lines.Add(sb.ToString());
        }

        return lines;
    }
}
