using Terminal.Gui.Drawing;
using Attr = Terminal.Gui.Drawing.Attribute;

namespace DayCommander;

/// <summary>Classic blue "commander" palette.</summary>
internal static class Theme
{
    public static readonly Attr Panel = new(ColorName16.Gray, ColorName16.Blue);
    public static readonly Attr PanelFrame = new(ColorName16.Gray, ColorName16.Blue);
    public static readonly Attr PanelHeader = new(ColorName16.Yellow, ColorName16.Blue);
    public static readonly Attr Directory = new(ColorName16.White, ColorName16.Blue);
    public static readonly Attr Executable = new(ColorName16.BrightGreen, ColorName16.Blue);
    public static readonly Attr Hidden = new(ColorName16.DarkGray, ColorName16.Blue);
    public static readonly Attr Selected = new(ColorName16.Yellow, ColorName16.Blue);
    public static readonly Attr Cursor = new(ColorName16.Black, ColorName16.Cyan);
    public static readonly Attr CursorSelected = new(ColorName16.Yellow, ColorName16.Cyan);
    public static readonly Attr ActivePath = new(ColorName16.Black, ColorName16.Cyan);
    public static readonly Attr Error = new(ColorName16.BrightRed, ColorName16.Blue);

    public static readonly Attr KeyNumber = new(ColorName16.White, ColorName16.Black);
    public static readonly Attr KeyLabel = new(ColorName16.Black, ColorName16.Cyan);

    public static readonly Attr CommandLine = new(ColorName16.Gray, ColorName16.Black);
    public static readonly Attr Viewer = new(ColorName16.Gray, ColorName16.Blue);
    public static readonly Attr ViewerStatus = new(ColorName16.Black, ColorName16.Cyan);
}
