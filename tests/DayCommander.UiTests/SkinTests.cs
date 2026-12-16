using Terminal.Gui.Drawing;
using Terminal.Gui.Input;
using Attr = Terminal.Gui.Drawing.Attribute;

namespace DayCommander.UiTests;

public sealed class SkinParsingTests
{
    [Theory]
    [InlineData("white on blue", ColorName16.White, ColorName16.Blue)]
    [InlineData("BrightCyan on Black", ColorName16.BrightCyan, ColorName16.Black)]
    [InlineData("bright yellow on dark-gray", ColorName16.BrightYellow, ColorName16.DarkGray)]
    public void Parses_named_colours(string text, ColorName16 fg, ColorName16 bg)
    {
        Assert.True(Skin.TryParseAttr(text, out Attr attr, out _));
        Assert.Equal(Skin.Vga(fg, bg), attr);
    }

    [Fact]
    public void Parses_hex_colours()
    {
        Assert.True(Skin.TryParseAttr("#FFD700 on #000080", out Attr attr, out _));
        Assert.Equal(new Color(0xFF, 0xD7, 0x00), attr.Foreground);
        Assert.Equal(new Color(0x00, 0x00, 0x80), attr.Background);
    }

    [Theory]
    [InlineData("white")]
    [InlineData("white on")]
    [InlineData("pink on blue")]
    [InlineData("white on #12")]
    public void Rejects_bad_colours(string text)
    {
        Assert.False(Skin.TryParseAttr(text, out _, out string? error));
        Assert.False(string.IsNullOrEmpty(error));
    }

    [Fact]
    public void Skin_file_overrides_slots_of_its_base()
    {
        Skin skin = Skins.Parse("mine", """
            {
              // comments and trailing commas are fine
              "name": "Mine",
              "base": "dark",
              "colors": { "panel": "green on black", "Cursor": "black on yellow", },
            }
            """);

        Assert.Equal("mine", skin.Id);
        Assert.Equal("Mine", skin.Name);
        Assert.Equal(Skin.Vga(ColorName16.Green, ColorName16.Black), skin.Panel);
        Assert.Equal(Skin.Vga(ColorName16.Black, ColorName16.Yellow), skin.Cursor);
        Assert.Equal(Skins.Dark.Directory, skin.Directory); // untouched slot comes from the base
        Assert.Equal("Dark", Skins.Dark.Name); // the built-in skin itself is not changed
        Assert.Equal(Skin.Vga(ColorName16.Gray, ColorName16.Black), Skins.Dark.Panel);
    }

    [Theory]
    [InlineData("""{ "base": "nope" }""", "unknown base skin")]
    [InlineData("""{ "colors": { "panels": "white on blue" } }""", "unknown colour slot")]
    [InlineData("""{ "colors": { "panel": "white over blue" } }""", "\"panel\"")]
    [InlineData("""{ "colors": { "panel": 7 } }""", "expected text")]
    [InlineData("""[1, 2]""", "JSON object")]
    public void Bad_skin_files_explain_the_problem(string json, string expected)
    {
        FormatException ex = Assert.Throws<FormatException>(() => Skins.Parse("x", json));
        Assert.Contains(expected, ex.Message);
    }

    [Fact]
    public void All_lists_built_ins_then_valid_user_files_and_reports_broken_ones()
    {
        string dir = Directory.CreateTempSubdirectory("dc-skins-").FullName;
        try
        {
            File.WriteAllText(Path.Combine(dir, "zebra.json"), """{ "name": "Zebra", "base": "light" }""");
            File.WriteAllText(Path.Combine(dir, "broken.json"), "{ not json");
            File.WriteAllText(Path.Combine(dir, "dark.json"), """{ "name": "My dark", "base": "dark" }""");

            List<string> errors = [];
            IReadOnlyList<Skin> all = Skins.All(dir, errors);

            Assert.Equal("classic", all[0].Id);
            Assert.Contains(all, s => s.Name == "Zebra");
            Assert.Single(all, s => s.Id == "dark"); // a user file replaces the built-in of the same id
            Assert.Equal("My dark", all.Single(s => s.Id == "dark").Name);
            Assert.Single(errors);
            Assert.Contains("broken.json", errors[0]);
            Assert.Equal("Zebra", Skins.Find("ZEBRA", dir).Name);
            Assert.Same(Skins.Classic, Skins.Find("missing", dir));
        }
        finally
        {
            Directory.Delete(dir, recursive: true);
        }
    }

    [Fact]
    public void Every_built_in_skin_sets_every_slot_and_has_a_unique_id()
    {
        Assert.Equal(Skins.BuiltIn.Count, Skins.BuiltIn.Select(s => s.Id).Distinct().Count());
        foreach (Skin skin in Skins.BuiltIn)
        {
            foreach (string slot in Skin.Slots.Keys)
            {
                Attr a = skin.Get(slot);
                Assert.True(a.Foreground != a.Background, $"{skin.Id}.{slot} is unreadable: same colour on both sides");
            }
        }
    }
}

public sealed class SkinUiTests
{
    private static bool ScreenUses(UiScript ui, Attr attr)
    {
        var contents = ui.App.Driver!.Contents!;
        for (int r = 0; r < contents.GetLength(0); r++)
        {
            for (int c = 0; c < contents.GetLength(1); c++)
            {
                if (contents[r, c].Attribute == attr)
                {
                    return true;
                }
            }
        }

        return false;
    }

    private static UiScript OpenSkinDialog(UiScript ui) =>
        ui.WaitForText("Name")
          .Press(Key.F9)
          .WaitForText("Sort order...")
          .Press(Key.CursorRight) // File
          .Press(Key.CursorRight) // Command
          .Press(Key.CursorRight) // Options
          .WaitForText("Skin...")
          .Press(new Key('k'))
          .WaitForText("Your own skins")
          .WaitForText("Classic (blue)");

    [Fact]
    public void Options_Skin_previews_and_OK_keeps_and_saves_the_skin()
    {
        using UiScript ui = new();

        OpenSkinDialog(ui)
          .Press(Key.CursorDown) // Retro
          .Press(Key.CursorDown) // Dark: previewed at once
          .WaitUntil("dark previewed", () => Theme.Current.Id == "dark")
          .WaitUntil("panel drawn in dark colours", () => ScreenUses(ui, Skins.Dark.PanelHeader))
          .Press(Key.Enter)
          .WaitForNoText("Your own skins")
          .Do("dark kept", () => Assert.Equal("dark", Theme.Current.Id))
          .WaitUntil("saved", () => File.Exists(ui.SettingsPath) && File.ReadAllText(ui.SettingsPath).Contains("\"dark\""))
          .Quit();

        ui.Run();
    }

    [Fact]
    public void Options_Skin_Esc_restores_the_previous_skin()
    {
        using UiScript ui = new(s => s.Skin = "light");

        ui.WaitUntil("light applied at startup", () => Theme.Current.Id == "light" && ScreenUses(ui, Skins.Light.Panel));
        OpenSkinDialog(ui)
          .Press(Key.Home)
          .WaitUntil("classic previewed", () => Theme.Current.Id == "classic")
          .Press(Key.Esc)
          .WaitForNoText("Your own skins")
          .WaitUntil("light restored", () => Theme.Current.Id == "light" && ScreenUses(ui, Skins.Light.Panel))
          .Quit();

        ui.Run();
        Assert.False(File.Exists(ui.SettingsPath) && File.ReadAllText(ui.SettingsPath).Contains("\"classic\""));
    }

    [Fact]
    public void A_user_skin_file_is_listed_and_used_at_startup()
    {
        using UiScript ui = new(s => s.Skin = "mine");
        Directory.CreateDirectory(Path.Combine(ui.Root, "skins"));
        File.WriteAllText(Path.Combine(ui.Root, "skins", "mine.json"),
            """{ "name": "My green", "base": "dark", "colors": { "panel": "bright green on black" } }""");

        Attr expected = Skin.Vga(ColorName16.BrightGreen, ColorName16.Black);
        ui.WaitUntil("user skin applied", () => Theme.Current.Id == "mine" && ScreenUses(ui, expected));
        OpenSkinDialog(ui)
          .WaitForText("My green")
          .Press(Key.Esc)
          .Quit();

        ui.Run();
    }
}
