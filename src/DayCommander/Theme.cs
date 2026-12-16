using Terminal.Gui.App;
using Terminal.Gui.Configuration;
using Terminal.Gui.Drawing;
using Attr = Terminal.Gui.Drawing.Attribute;

namespace DayCommander;

/// <summary>The colours in use: the current <see cref="Skin"/>.</summary>
internal static class Theme
{
    public static Skin Current { get; private set; } = Skins.Classic;

    public static Attr Panel => Current.Panel;
    public static Attr PanelFrame => Current.PanelFrame;
    public static Attr PanelHeader => Current.PanelHeader;
    public static Attr Directory => Current.Directory;
    public static Attr Executable => Current.Executable;
    public static Attr Hidden => Current.Hidden;
    public static Attr Selected => Current.Selected;
    public static Attr Cursor => Current.Cursor;
    public static Attr CursorSelected => Current.CursorSelected;
    public static Attr ActivePath => Current.ActivePath;
    public static Attr Error => Current.Error;
    public static Attr KeyNumber => Current.KeyNumber;
    public static Attr KeyLabel => Current.KeyLabel;
    public static Attr CommandLine => Current.CommandLine;
    public static Attr Viewer => Current.Viewer;
    public static Attr ViewerStatus => Current.ViewerStatus;

    /// <summary>Switches to <paramref name="skin"/>, including Terminal.Gui's dialog and menu colours, and redraws.</summary>
    public static void Apply(Skin skin, IApplication? app = null)
    {
        Current = skin;

        Scheme dialog = MakeScheme(skin.Dialog, skin.DialogFocus, skin.DialogHotKey, skin.DialogInput);
        SchemeManager.AddScheme("Base", MakeScheme(skin.Panel, skin.Cursor, skin.PanelHeader, skin.DialogInput));
        SchemeManager.AddScheme("Dialog", dialog);
        SchemeManager.AddScheme("Accent", dialog);
        SchemeManager.AddScheme("Menu", MakeScheme(skin.Menu, skin.MenuFocus, skin.MenuHotKey, skin.MenuFocus));
        SchemeManager.AddScheme("Error", MakeScheme(skin.ErrorDialog, skin.ErrorDialogFocus, skin.ErrorDialog, skin.ErrorDialogFocus));

        app?.LayoutAndDraw(forceRedraw: true);
    }

    private static Scheme MakeScheme(Attr normal, Attr focus, Attr hotKey, Attr input)
    {
        Attr hotFocus = new(hotKey.Foreground, focus.Background);
        Color darkGray = Skin.Vga(ColorName16.DarkGray);
        Color dim = normal.Background == darkGray ? Skin.Vga(ColorName16.Gray) : darkGray;
        return new Scheme(normal)
        {
            Focus = focus,
            HotNormal = hotKey,
            HotFocus = hotFocus,
            Active = focus,
            HotActive = hotFocus,
            Highlight = focus,
            Editable = input,
            ReadOnly = normal,
            Disabled = new Attr(dim, normal.Background),
        };
    }
}
