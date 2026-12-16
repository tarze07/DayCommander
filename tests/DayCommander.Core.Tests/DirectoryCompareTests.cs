namespace DayCommander.Core.Tests;

public class DirectoryCompareTests
{
    private static IReadOnlyList<FileEntry> List(string path)
    {
        var state = new PanelState(path);
        state.Refresh();
        return state.Entries;
    }

    private static (TempDir T, string A, string B) Setup()
    {
        var t = new TempDir();
        string a = t.Dir("a");
        string b = t.Dir("b");
        t.File("a/only-left.txt");
        t.File("b/only-right.txt");
        t.File("a/same.txt", "same");
        t.File("b/same.txt", "same");
        t.File("a/size.txt", "short");
        t.File("b/size.txt", "much longer");
        t.File("a/content.txt", "AAAA");
        t.File("b/content.txt", "BBBB");
        t.Dir("a/dir-only-left"); // directories are never selected

        DateTime old = new(2020, 1, 1, 0, 0, 0, DateTimeKind.Utc);
        foreach (string f in Directory.GetFiles(a).Concat(Directory.GetFiles(b)))
        {
            File.SetLastWriteTimeUtc(f, old);
        }

        File.SetLastWriteTimeUtc(Path.Combine(b, "content.txt"), old.AddDays(1));
        return (t, a, b);
    }

    [Fact]
    public void Quick_selects_missing_and_newer_files()
    {
        (TempDir t, string a, string b) = Setup();
        using (t)
        {
            var (left, right) = DirectoryCompare.Compare(List(a), List(b), CompareMode.Quick);

            Assert.Equal(["only-left.txt"], left);
            Assert.Equal(["content.txt", "only-right.txt"], right);
        }
    }

    [Fact]
    public void Size_selects_missing_and_different_sizes()
    {
        (TempDir t, string a, string b) = Setup();
        using (t)
        {
            var (left, right) = DirectoryCompare.Compare(List(a), List(b), CompareMode.Size);

            Assert.Equal(["only-left.txt", "size.txt"], left);
            Assert.Equal(["only-right.txt", "size.txt"], right);
        }
    }

    [Fact]
    public void Thorough_compares_content()
    {
        (TempDir t, string a, string b) = Setup();
        using (t)
        {
            var (left, right) = DirectoryCompare.Compare(List(a), List(b), CompareMode.Thorough);

            Assert.Equal(["content.txt", "only-left.txt", "size.txt"], left);
            Assert.Equal(["content.txt", "only-right.txt", "size.txt"], right);
        }
    }
}
