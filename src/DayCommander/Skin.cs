using System.Reflection;
using Terminal.Gui.Drawing;
using Attr = Terminal.Gui.Drawing.Attribute;

namespace DayCommander;

/// <summary>
/// A colour set for the whole program: the file panels, key bar, command line and viewer
/// (drawn by DayCommander itself) and the dialogs and menus (Terminal.Gui schemes).
/// </summary>
internal sealed record Skin
{
    /// <summary>Key stored in the settings, e.g. "classic" or a file name without ".json".</summary>
    public required string Id { get; init; }

    public required string Name { get; init; }

    // File panels
    public Attr Panel { get; init; }
    public Attr PanelFrame { get; init; }
    public Attr PanelHeader { get; init; }
    public Attr Directory { get; init; }
    public Attr Executable { get; init; }
    public Attr Hidden { get; init; }
    public Attr Selected { get; init; }
    public Attr Cursor { get; init; }
    public Attr CursorSelected { get; init; }
    public Attr ActivePath { get; init; }
    public Attr Error { get; init; }

    // Bottom lines
    public Attr KeyNumber { get; init; }
    public Attr KeyLabel { get; init; }
    public Attr CommandLine { get; init; }

    // Viewer (F3)
    public Attr Viewer { get; init; }
    public Attr ViewerStatus { get; init; }

    // Dialogs, menus and error boxes
    public Attr Dialog { get; init; }
    public Attr DialogFocus { get; init; }
    public Attr DialogHotKey { get; init; }
    public Attr DialogInput { get; init; }
    public Attr Menu { get; init; }
    public Attr MenuFocus { get; init; }
    public Attr MenuHotKey { get; init; }
    public Attr ErrorDialog { get; init; }
    public Attr ErrorDialogFocus { get; init; }

    /// <summary>The colour slots by name, for skin files ("panel", "cursor", ...).</summary>
    public static IReadOnlyDictionary<string, PropertyInfo> Slots { get; } =
        typeof(Skin).GetProperties()
            .Where(p => p.PropertyType == typeof(Attr))
            .ToDictionary(p => p.Name, StringComparer.OrdinalIgnoreCase);

    /// <summary>A copy with one slot replaced.</summary>
    public Skin With(string slot, Attr value)
    {
        Skin copy = this with { };
        Slots[slot].SetValue(copy, value);
        return copy;
    }

    public Attr Get(string slot) => (Attr)Slots[slot].GetValue(this)!;

    /// <summary>
    /// The 16 console colours as RGB, from the classic VGA palette. Terminal.Gui's own RGB values for
    /// these names make Gray and DarkGray almost identical on true-colour terminals such as
    /// Windows Terminal; on 16-colour consoles these map back to the nearest console colour.
    /// </summary>
    public static Color Vga(ColorName16 name) => name switch
    {
        ColorName16.Black => new Color(0x00, 0x00, 0x00),
        ColorName16.Blue => new Color(0x00, 0x00, 0xAA),
        ColorName16.Green => new Color(0x00, 0xAA, 0x00),
        ColorName16.Cyan => new Color(0x00, 0xAA, 0xAA),
        ColorName16.Red => new Color(0xAA, 0x00, 0x00),
        ColorName16.Magenta => new Color(0xAA, 0x00, 0xAA),
        ColorName16.Yellow => new Color(0xAA, 0x55, 0x00), // "brown" on the VGA card
        ColorName16.Gray => new Color(0xAA, 0xAA, 0xAA),
        ColorName16.DarkGray => new Color(0x55, 0x55, 0x55),
        ColorName16.BrightBlue => new Color(0x55, 0x55, 0xFF),
        ColorName16.BrightGreen => new Color(0x55, 0xFF, 0x55),
        ColorName16.BrightCyan => new Color(0x55, 0xFF, 0xFF),
        ColorName16.BrightRed => new Color(0xFF, 0x55, 0x55),
        ColorName16.BrightMagenta => new Color(0xFF, 0x55, 0xFF),
        ColorName16.BrightYellow => new Color(0xFF, 0xFF, 0x55),
        _ => new Color(0xFF, 0xFF, 0xFF),
    };

    public static Attr Vga(ColorName16 fg, ColorName16 bg) => new(Vga(fg), Vga(bg));

    /// <summary>Parses "white on blue", "black on #FFD700", "BrightCyan on Black".</summary>
    public static bool TryParseAttr(string text, out Attr attr, out string? error)
    {
        attr = default;
        string[] parts = text.Split(" on ", 2, StringSplitOptions.TrimEntries);
        if (parts.Length != 2)
        {
            error = $"\"{text}\" must look like \"white on blue\"";
            return false;
        }

        if (!TryParseColor(parts[0], out Color fg))
        {
            error = $"unknown colour \"{parts[0]}\"";
            return false;
        }

        if (!TryParseColor(parts[1], out Color bg))
        {
            error = $"unknown colour \"{parts[1]}\"";
            return false;
        }

        attr = new Attr(fg, bg);
        error = null;
        return true;
    }

    private static bool TryParseColor(string text, out Color color)
    {
        // Accept "bright cyan" / "bright-cyan" as well as "BrightCyan".
        string compact = text.Replace(" ", string.Empty).Replace("-", string.Empty).Replace("_", string.Empty);
        if (Enum.TryParse(compact, ignoreCase: true, out ColorName16 name) && Enum.IsDefined(name))
        {
            color = Vga(name);
            return true;
        }

        if (compact.StartsWith('#') && Color.TryParse(compact, out Color? parsed))
        {
            color = parsed.Value;
            return true;
        }

        color = default;
        return false;
    }
}
