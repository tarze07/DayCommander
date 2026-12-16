using Terminal.Gui.Drawing;
using Terminal.Gui.Input;
using Terminal.Gui.ViewBase;

namespace DayCommander;

/// <summary>The bottom "1Help 2Menu 3View ..." function key bar. Clicking a label acts like pressing the key.</summary>
internal sealed class KeyBarView : View
{
    private static readonly string[] Labels =
        ["Help", "Menu", "View", "Edit", "Copy", "RenMov", "Mkdir", "Delete", "PullDn", "Quit"];

    public KeyBarView()
    {
        Height = 1;
        CanFocus = false;
    }

    public event EventHandler<int>? FunctionKeyClicked;

    private int SlotWidth => Math.Max(3, Viewport.Width / Labels.Length);

    protected override bool OnDrawingContent(DrawContext? context)
    {
        int slot = SlotWidth;
        for (int i = 0; i < Labels.Length; i++)
        {
            int x = i * slot;
            string number = (i + 1).ToString();
            int labelWidth = i == Labels.Length - 1 ? Viewport.Width - x - number.Length : slot - number.Length;
            if (labelWidth <= 0)
            {
                break;
            }

            SetAttribute(Theme.KeyNumber);
            AddStr(x, 0, number);
            SetAttribute(Theme.KeyLabel);
            string label = Labels[i].Length > labelWidth ? Labels[i][..labelWidth] : Labels[i].PadRight(labelWidth);
            AddStr(x + number.Length, 0, label);
        }

        return true;
    }

    protected override bool OnMouseEvent(Mouse mouse)
    {
        if (mouse.Position is { } pos && mouse.Flags.HasFlag(MouseFlags.LeftButtonClicked))
        {
            int index = Math.Min(Labels.Length - 1, pos.X / SlotWidth);
            FunctionKeyClicked?.Invoke(this, index + 1);
            return true;
        }

        return false;
    }
}

/// <summary>
/// mc-style command line under the panels. It never takes focus: the main window feeds it
/// printable keys while the panel keeps the cursor.
/// </summary>
internal sealed class CommandLineView : View
{
    private string _text = string.Empty;
    private string _prompt = "> ";

    public CommandLineView()
    {
        Height = 1;
        CanFocus = false;
    }

    public string Command
    {
        get => _text;
        set
        {
            _text = value;
            SetNeedsDraw();
        }
    }

    public string Prompt
    {
        get => _prompt;
        set
        {
            _prompt = value;
            SetNeedsDraw();
        }
    }

    protected override bool OnDrawingContent(DrawContext? context)
    {
        SetAttribute(Theme.CommandLine);
        int w = Viewport.Width;
        string line = Prompt + Command + "_";
        if (line.Length > w)
        {
            line = line[^w..];
        }

        AddStr(0, 0, line.PadRight(w));
        return true;
    }
}
