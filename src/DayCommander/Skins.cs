using System.Text.Json;
using Terminal.Gui.Drawing;
using Attr = Terminal.Gui.Drawing.Attribute;
using C = Terminal.Gui.Drawing.ColorName16;

namespace DayCommander;

/// <summary>Built-in skins plus the user's own skin files.</summary>
internal static class Skins
{
    public static Skin Classic { get; } = new()
    {
        Id = "classic",
        Name = "Classic (blue)",
        Panel = A(C.Gray, C.Blue),
        PanelFrame = A(C.Gray, C.Blue),
        PanelHeader = A(C.BrightYellow, C.Blue),
        Directory = A(C.White, C.Blue),
        Executable = A(C.BrightGreen, C.Blue),
        Hidden = A(C.DarkGray, C.Blue),
        Selected = A(C.BrightYellow, C.Blue),
        Cursor = A(C.Black, C.Cyan),
        CursorSelected = A(C.BrightYellow, C.Cyan),
        ActivePath = A(C.Black, C.Cyan),
        Error = A(C.BrightRed, C.Blue),
        KeyNumber = A(C.White, C.Black),
        KeyLabel = A(C.Black, C.Cyan),
        CommandLine = A(C.Gray, C.Black),
        Viewer = A(C.Gray, C.Blue),
        ViewerStatus = A(C.Black, C.Cyan),
        Dialog = A(C.Black, C.Gray),
        DialogFocus = A(C.Black, C.Cyan),
        DialogHotKey = A(C.Blue, C.Gray),
        DialogInput = A(C.Black, C.Cyan),
        Menu = A(C.White, C.Cyan),
        MenuFocus = A(C.White, C.Black),
        MenuHotKey = A(C.BrightYellow, C.Cyan),
        ErrorDialog = A(C.White, C.Red),
        ErrorDialogFocus = A(C.Black, C.Gray),
    };

    /// <summary>Cyan text on blue, as in the old DOS commanders.</summary>
    public static Skin Retro { get; } = Classic with
    {
        Id = "retro",
        Name = "Retro (cyan on blue)",
        Panel = A(C.BrightCyan, C.Blue),
        PanelFrame = A(C.BrightCyan, C.Blue),
        PanelHeader = A(C.BrightYellow, C.Blue),
        Directory = A(C.White, C.Blue),
        Hidden = A(C.Cyan, C.Blue),
        Selected = A(C.BrightYellow, C.Blue),
        Cursor = A(C.Black, C.Cyan),
        CursorSelected = A(C.BrightYellow, C.Cyan),
        Viewer = A(C.BrightCyan, C.Blue),
        CommandLine = A(C.Gray, C.Black),
    };

    public static Skin Dark { get; } = new()
    {
        Id = "dark",
        Name = "Dark",
        Panel = A(C.Gray, C.Black),
        PanelFrame = A(C.DarkGray, C.Black),
        PanelHeader = A(C.BrightYellow, C.Black),
        Directory = A(C.White, C.Black),
        Executable = A(C.BrightGreen, C.Black),
        Hidden = A(C.DarkGray, C.Black),
        Selected = A(C.BrightYellow, C.Black),
        Cursor = A(C.Black, C.Gray),
        CursorSelected = A(C.Red, C.Gray),
        ActivePath = A(C.Black, C.Gray),
        Error = A(C.BrightRed, C.Black),
        KeyNumber = A(C.Gray, C.Black),
        KeyLabel = A(C.White, C.DarkGray),
        CommandLine = A(C.Gray, C.Black),
        Viewer = A(C.Gray, C.Black),
        ViewerStatus = A(C.Black, C.Gray),
        Dialog = A(C.White, C.DarkGray),
        DialogFocus = A(C.Black, C.Gray),
        DialogHotKey = A(C.BrightYellow, C.DarkGray),
        DialogInput = A(C.White, C.Black),
        Menu = A(C.Gray, C.DarkGray),
        MenuFocus = A(C.Black, C.Gray),
        MenuHotKey = A(C.BrightYellow, C.DarkGray),
        ErrorDialog = A(C.White, C.Red),
        ErrorDialogFocus = A(C.Black, C.Gray),
    };

    public static Skin Light { get; } = new()
    {
        Id = "light",
        Name = "Light",
        Panel = A(C.Black, C.White),
        PanelFrame = A(C.DarkGray, C.White),
        PanelHeader = A(C.Blue, C.White),
        Directory = A(C.Blue, C.White),
        Executable = A(C.Green, C.White),
        Hidden = A(C.DarkGray, C.White),
        Selected = A(C.Red, C.White),
        Cursor = A(C.White, C.Blue),
        CursorSelected = A(C.BrightYellow, C.Blue),
        ActivePath = A(C.White, C.Blue),
        Error = A(C.Red, C.White),
        KeyNumber = A(C.Black, C.White),
        KeyLabel = A(C.Black, C.Gray),
        CommandLine = A(C.Black, C.White),
        Viewer = A(C.Black, C.White),
        ViewerStatus = A(C.White, C.Blue),
        Dialog = A(C.Black, C.Gray),
        DialogFocus = A(C.White, C.Blue),
        DialogHotKey = A(C.Red, C.Gray),
        DialogInput = A(C.Black, C.White),
        Menu = A(C.Black, C.Gray),
        MenuFocus = A(C.White, C.Blue),
        MenuHotKey = A(C.Red, C.Gray),
        ErrorDialog = A(C.White, C.Red),
        ErrorDialogFocus = A(C.Black, C.White),
    };

    /// <summary>Maximum contrast: white and bright yellow on black, black on white for focus.</summary>
    public static Skin HighContrast { get; } = new()
    {
        Id = "contrast",
        Name = "High contrast",
        Panel = A(C.White, C.Black),
        PanelFrame = A(C.White, C.Black),
        PanelHeader = A(C.BrightYellow, C.Black),
        Directory = A(C.BrightCyan, C.Black),
        Executable = A(C.BrightGreen, C.Black),
        Hidden = A(C.Gray, C.Black),
        Selected = A(C.BrightYellow, C.Black),
        Cursor = A(C.Black, C.White),
        CursorSelected = A(C.Red, C.White),
        ActivePath = A(C.Black, C.BrightYellow),
        Error = A(C.BrightRed, C.Black),
        KeyNumber = A(C.White, C.Black),
        KeyLabel = A(C.Black, C.White),
        CommandLine = A(C.White, C.Black),
        Viewer = A(C.White, C.Black),
        ViewerStatus = A(C.Black, C.White),
        Dialog = A(C.White, C.Black),
        DialogFocus = A(C.Black, C.BrightYellow),
        DialogHotKey = A(C.BrightYellow, C.Black),
        DialogInput = A(C.Black, C.White),
        Menu = A(C.White, C.Black),
        MenuFocus = A(C.Black, C.BrightYellow),
        MenuHotKey = A(C.BrightYellow, C.Black),
        ErrorDialog = A(C.White, C.Red),
        ErrorDialogFocus = A(C.Black, C.White),
    };

    /// <summary>Green phosphor monitor.</summary>
    public static Skin Green { get; } = Monochrome("green", "Green phosphor", Skin.Vga(C.Green), Skin.Vga(C.BrightGreen));

    /// <summary>Amber phosphor monitor.</summary>
    public static Skin Amber { get; } = Monochrome("amber", "Amber phosphor", Color.Parse("#B07800", null), Color.Parse("#FFB000", null));

    /// <summary>A cool blue-grey palette; needs a terminal with 24-bit colour (Windows Terminal).</summary>
    public static Skin Nord { get; } = new()
    {
        Id = "nord",
        Name = "Nord (24-bit colour)",
        Panel = A("#D8DEE9", "#2E3440"),
        PanelFrame = A("#4C566A", "#2E3440"),
        PanelHeader = A("#88C0D0", "#2E3440"),
        Directory = A("#81A1C1", "#2E3440"),
        Executable = A("#A3BE8C", "#2E3440"),
        Hidden = A("#4C566A", "#2E3440"),
        Selected = A("#EBCB8B", "#2E3440"),
        Cursor = A("#2E3440", "#88C0D0"),
        CursorSelected = A("#BF616A", "#88C0D0"),
        ActivePath = A("#2E3440", "#88C0D0"),
        Error = A("#BF616A", "#2E3440"),
        KeyNumber = A("#D8DEE9", "#2E3440"),
        KeyLabel = A("#2E3440", "#81A1C1"),
        CommandLine = A("#D8DEE9", "#2E3440"),
        Viewer = A("#D8DEE9", "#2E3440"),
        ViewerStatus = A("#2E3440", "#88C0D0"),
        Dialog = A("#ECEFF4", "#3B4252"),
        DialogFocus = A("#2E3440", "#88C0D0"),
        DialogHotKey = A("#EBCB8B", "#3B4252"),
        DialogInput = A("#ECEFF4", "#434C5E"),
        Menu = A("#ECEFF4", "#3B4252"),
        MenuFocus = A("#2E3440", "#88C0D0"),
        MenuHotKey = A("#EBCB8B", "#3B4252"),
        ErrorDialog = A("#ECEFF4", "#BF616A"),
        ErrorDialogFocus = A("#2E3440", "#ECEFF4"),
    };

    public static IReadOnlyList<Skin> BuiltIn { get; } = [Classic, Retro, Dark, Light, HighContrast, Green, Amber, Nord];

    /// <summary>Built-in skins followed by valid *.json files from <paramref name="userDirectory"/>.</summary>
    public static IReadOnlyList<Skin> All(string? userDirectory, List<string>? errors = null)
    {
        List<Skin> skins = [.. BuiltIn];
        if (userDirectory is null || !System.IO.Directory.Exists(userDirectory))
        {
            return skins;
        }

        IEnumerable<string> files;
        try
        {
            files = System.IO.Directory.EnumerateFiles(userDirectory, "*.json").Order(StringComparer.OrdinalIgnoreCase).ToList();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            errors?.Add($"{userDirectory}: {ex.Message}");
            return skins;
        }

        foreach (string file in files)
        {
            try
            {
                Skin skin = Parse(Path.GetFileNameWithoutExtension(file), File.ReadAllText(file));
                skins.RemoveAll(s => s.Id.Equals(skin.Id, StringComparison.OrdinalIgnoreCase));
                skins.Add(skin);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or FormatException or JsonException)
            {
                errors?.Add($"{Path.GetFileName(file)}: {ex.Message}");
            }
        }

        return skins;
    }

    /// <summary>The skin with this id, or <see cref="Classic"/>.</summary>
    public static Skin Find(string? id, string? userDirectory) =>
        All(userDirectory).FirstOrDefault(s => s.Id.Equals(id, StringComparison.OrdinalIgnoreCase)) ?? Classic;

    /// <summary>
    /// Reads a skin file:
    /// <code>{ "name": "My skin", "base": "dark", "colors": { "panel": "gray on black", "cursor": "black on #FFD700" } }</code>
    /// Slots not listed come from the base skin (classic by default).
    /// </summary>
    public static Skin Parse(string id, string json)
    {
        using JsonDocument doc = JsonDocument.Parse(json, new JsonDocumentOptions
        {
            CommentHandling = JsonCommentHandling.Skip,
            AllowTrailingCommas = true,
        });

        JsonElement root = doc.RootElement;
        if (root.ValueKind != JsonValueKind.Object)
        {
            throw new FormatException("the file must contain a JSON object");
        }

        string? baseId = Text(root, "base");
        Skin skin = BuiltIn.FirstOrDefault(s => s.Id.Equals(baseId ?? "classic", StringComparison.OrdinalIgnoreCase))
            ?? throw new FormatException($"unknown base skin \"{baseId}\" (use one of: {string.Join(", ", BuiltIn.Select(s => s.Id))})");

        skin = skin with { Id = id, Name = Text(root, "name") ?? id };

        if (Property(root, "colors") is { ValueKind: JsonValueKind.Object } colors)
        {
            foreach (JsonProperty slot in colors.EnumerateObject())
            {
                if (!Skin.Slots.ContainsKey(slot.Name))
                {
                    throw new FormatException($"unknown colour slot \"{slot.Name}\"");
                }

                if (slot.Value.ValueKind != JsonValueKind.String)
                {
                    throw new FormatException($"\"{slot.Name}\": expected text like \"white on blue\"");
                }

                if (!Skin.TryParseAttr(slot.Value.GetString()!, out Attr attr, out string? error))
                {
                    throw new FormatException($"\"{slot.Name}\": {error}");
                }

                skin = skin.With(slot.Name, attr);
            }
        }

        return skin;
    }

    private static JsonElement? Property(JsonElement obj, string name)
    {
        foreach (JsonProperty p in obj.EnumerateObject())
        {
            if (p.Name.Equals(name, StringComparison.OrdinalIgnoreCase))
            {
                return p.Value;
            }
        }

        return null;
    }

    private static string? Text(JsonElement obj, string name) =>
        Property(obj, name) is { ValueKind: JsonValueKind.String } v ? v.GetString() : null;

    private static Skin Monochrome(string id, string name, Color dim, Color bright)
    {
        Color black = Skin.Vga(C.Black);
        Color white = Skin.Vga(C.White);
        Color darkGray = Skin.Vga(C.DarkGray);
        return new Skin
        {
            Id = id,
            Name = name,
            Panel = new(dim, black),
            PanelFrame = new(dim, black),
            PanelHeader = new(bright, black),
            Directory = new(bright, black),
            Executable = new(bright, black),
            Hidden = new(darkGray, black),
            Selected = new(white, black),
            Cursor = new(black, dim),
            CursorSelected = new(white, dim),
            ActivePath = new(black, bright),
            Error = Skin.Vga(C.BrightRed, C.Black),
            KeyNumber = new(dim, black),
            KeyLabel = new(black, dim),
            CommandLine = new(bright, black),
            Viewer = new(dim, black),
            ViewerStatus = new(black, dim),
            Dialog = new(bright, black),
            DialogFocus = new(black, bright),
            DialogHotKey = new(white, black),
            DialogInput = new(black, dim),
            Menu = new(bright, black),
            MenuFocus = new(black, bright),
            MenuHotKey = new(white, black),
            ErrorDialog = Skin.Vga(C.White, C.Red),
            ErrorDialogFocus = new(black, bright),
        };
    }

    private static Attr A(C fg, C bg) => Skin.Vga(fg, bg);

    private static Attr A(string fg, string bg) => new(Color.Parse(fg, null), Color.Parse(bg, null));
}
