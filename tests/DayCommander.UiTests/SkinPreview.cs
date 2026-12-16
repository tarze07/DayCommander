using System.Net;
using System.Text;
using Terminal.Gui.Drawing;
using Terminal.Gui.Input;
using Attr = Terminal.Gui.Drawing.Attribute;

namespace DayCommander.UiTests;

/// <summary>
/// Not a check: with DC_SKIN_PREVIEW=&lt;dir&gt; set, writes one HTML picture of the screen per
/// built-in skin (panels plus an open Copy dialog), to look at the skins without a terminal.
/// </summary>
public sealed class SkinPreview
{
    [Fact]
    public void Write_previews_when_asked()
    {
        string? outDir = Environment.GetEnvironmentVariable("DC_SKIN_PREVIEW");
        if (string.IsNullOrEmpty(outDir))
        {
            return;
        }

        Directory.CreateDirectory(outDir);
        foreach (Skin skin in Skins.BuiltIn)
        {
            using UiScript ui = new(s => s.Skin = skin.Id);
            Directory.CreateDirectory(ui.Left("Documents"));
            Directory.CreateDirectory(ui.Left("Projects"));
            Directory.CreateDirectory(ui.Left(".cache"));
            File.WriteAllText(ui.Left("notes.txt"), new string('x', 1234));
            File.WriteAllText(ui.Left("photo.jpg"), new string('x', 2_345_678));
            File.WriteAllText(ui.Left("setup.exe"), new string('x', 45_000));
            File.WriteAllText(ui.Left("report.pdf"), new string('x', 98_000));
            File.WriteAllText(ui.Right("readme.md"), "x");
            Directory.CreateDirectory(ui.Right("backup"));

            ui.WaitForText("notes.txt")
              .Press(Key.CursorDown)
              .Press(Key.CursorDown)
              .Press(Key.CursorDown)
              .Press(Key.InsertChar) // select two entries (Insert also moves down)
              .Press(Key.InsertChar)
              .Press(Key.F5)
              .WaitForText("to:")
              .Do("snapshot", () => File.WriteAllText(Path.Combine(outDir, skin.Id + ".html"), ToHtml(ui, skin.Name)))
              .Press(Key.Esc)
              .Quit();
            ui.Run();
        }
    }

    private static string ToHtml(UiScript ui, string title)
    {
        var cells = ui.App.Driver!.Contents!;
        var sb = new StringBuilder();
        sb.Append("<!DOCTYPE html><meta charset=utf-8><title>").Append(WebUtility.HtmlEncode(title)).Append("</title>");
        sb.Append("<body style='margin:0;background:#000'><pre style='margin:0;font:16px/1.15 \"DejaVu Sans Mono\",Consolas,monospace'>");
        for (int r = 0; r < cells.GetLength(0); r++)
        {
            for (int c = 0; c < cells.GetLength(1); c++)
            {
                Cell cell = cells[r, c];
                Attr a = cell.Attribute ?? new Attr(ColorName16.Gray, ColorName16.Black);
                string text = string.IsNullOrEmpty(cell.Grapheme) ? " " : cell.Grapheme;
                sb.Append($"<span style='color:{Css(a.Foreground)};background:{Css(a.Background)}'>")
                  .Append(WebUtility.HtmlEncode(text)).Append("</span>");
            }

            sb.Append('\n');
        }

        return sb.Append("</pre>").ToString();
    }

    private static string Css(Color c) => $"rgb({c.R},{c.G},{c.B})";
}
