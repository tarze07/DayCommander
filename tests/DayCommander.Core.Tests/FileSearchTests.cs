namespace DayCommander.Core.Tests;

public class FileSearchTests
{
    private static (TempDir T, string Root) Tree()
    {
        var t = new TempDir();
        t.File("readme.md", "# Title\nHello World\n");
        t.File("src/app.cs", "class App\n{\n    // TODO: fix me\n}\n");
        t.File("src/lib/util.cs", "static class Util { }\n");
        t.File("src/lib/notes.txt", "todo list\n");
        t.File("docs/guide.txt", "nothing here\n");
        t.Dir("src/empty-cs-dir.cs");
        return (t, t.Path);
    }

    private static List<SearchHit> Run(SearchOptions o)
    {
        var hits = new List<SearchHit>();
        FileSearch.Search(o, hits.Add);
        return hits;
    }

    private static string Rel(string root, SearchHit h) =>
        Path.GetRelativePath(root, h.FullPath).Replace('\\', '/');

    [Fact]
    public void Finds_files_by_mask_recursively_in_order()
    {
        (TempDir t, string root) = Tree();
        using (t)
        {
            List<SearchHit> hits = Run(new SearchOptions { StartDirectory = root, NameMask = "*.cs" });

            Assert.Equal(["src/app.cs", "src/empty-cs-dir.cs", "src/lib/util.cs"], hits.Select(h => Rel(root, h)));
            Assert.True(hits.Single(h => h.Name == "empty-cs-dir.cs").IsDirectory);
        }
    }

    [Fact]
    public void Several_masks_and_no_recursion()
    {
        (TempDir t, string root) = Tree();
        using (t)
        {
            Assert.Equal(["readme.md"], Run(new SearchOptions { StartDirectory = root, NameMask = "*.md; *.cs", Recursive = false })
                .Select(h => Rel(root, h)));
        }
    }

    [Fact]
    public void Content_search_reports_first_matching_line_case_insensitive_by_default()
    {
        (TempDir t, string root) = Tree();
        using (t)
        {
            List<SearchHit> hits = Run(new SearchOptions { StartDirectory = root, ContentText = "todo" });

            Assert.Equal(["src/app.cs", "src/lib/notes.txt"], hits.Select(h => Rel(root, h)));
            Assert.Equal(3, hits[0].LineNumber);
            Assert.Equal("// TODO: fix me", hits[0].LineText);
            Assert.All(hits, h => Assert.False(h.IsDirectory));
        }
    }

    [Fact]
    public void Case_sensitive_and_regex()
    {
        (TempDir t, string root) = Tree();
        using (t)
        {
            Assert.Equal(["src/app.cs"], Run(new SearchOptions { StartDirectory = root, ContentText = "TODO", CaseSensitive = true })
                .Select(h => Rel(root, h)));

            Assert.Equal(["src/app.cs", "src/lib/util.cs"], Run(new SearchOptions { StartDirectory = root, ContentText = @"^(static )?class \w+", RegularExpression = true })
                .Select(h => Rel(root, h)));
        }
    }

    [Fact]
    public void Plain_text_is_not_treated_as_regex()
    {
        using var t = new TempDir();
        t.File("a.txt", "price (USD) 5\n");
        t.File("b.txt", "price USD 5\n");

        Assert.Equal(["a.txt"], Run(new SearchOptions { StartDirectory = t.Path, ContentText = "(USD)" }).Select(h => h.Name));
    }

    [Fact]
    public void Invalid_regex_throws_argument_exception()
    {
        Assert.ThrowsAny<ArgumentException>(() =>
            FileSearch.BuildContentRegex(new SearchOptions { StartDirectory = ".", ContentText = "(", RegularExpression = true }));
    }

    [Fact]
    public void Cancellation_stops_the_search()
    {
        (TempDir t, string root) = Tree();
        using (t)
        {
            using var cts = new CancellationTokenSource();
            var hits = new List<SearchHit>();

            FileSearch.Search(new SearchOptions { StartDirectory = root }, h =>
            {
                hits.Add(h);
                cts.Cancel();
            }, cancellationToken: cts.Token);

            Assert.Single(hits);
        }
    }

    [Fact]
    public void Focus_entry_moves_the_cursor()
    {
        using var t = new TempDir();
        t.File("a.txt");
        t.File("b.txt");
        var state = new PanelState(t.Path);
        state.Refresh();

        Assert.True(state.FocusEntry("B.TXT"));
        Assert.Equal("b.txt", state.Current?.Name);
        Assert.False(state.FocusEntry("missing"));
    }
}

public class FileSearchLargeFileTests
{
    [Fact]
    public void Finds_text_in_a_huge_line_without_newlines_including_across_segments()
    {
        using var t = new TempDir();
        // 300K characters on one "line", with the needle straddling the 64K segment border.
        var sb = new System.Text.StringBuilder(new string('x', 65536 - 3));
        sb.Append("NEEDLE");
        sb.Append(new string('y', 300_000));
        t.File("blob.txt", sb.ToString());

        var hits = new List<SearchHit>();
        FileSearch.Search(new SearchOptions { StartDirectory = t.Path, ContentText = "needle" }, hits.Add);

        SearchHit hit = Assert.Single(hits);
        Assert.Equal(1, hit.LineNumber);
        Assert.True(hit.LineText!.Length <= 200);
    }

    [Fact]
    public void Line_numbers_count_newlines_and_ignore_carriage_returns()
    {
        using var t = new TempDir();
        t.File("crlf.txt", "one\r\ntwo\r\nend$\r\n");

        var hits = new List<SearchHit>();
        FileSearch.Search(new SearchOptions { StartDirectory = t.Path, ContentText = "end$", RegularExpression = false }, hits.Add);
        FileSearch.Search(new SearchOptions { StartDirectory = t.Path, ContentText = "^two$", RegularExpression = true }, hits.Add);

        Assert.Equal([3, 2], hits.Select(h => h.LineNumber));
    }

    [Fact]
    public void Empty_files_never_match_content()
    {
        using var t = new TempDir();
        t.File("empty.txt", "");

        var hits = new List<SearchHit>();
        FileSearch.Search(new SearchOptions { StartDirectory = t.Path, ContentText = ".*", RegularExpression = true }, hits.Add);

        Assert.Empty(hits);
    }
}
