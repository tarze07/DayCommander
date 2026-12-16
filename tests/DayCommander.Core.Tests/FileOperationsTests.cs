namespace DayCommander.Core.Tests;

public class FileOperationsTests
{
    private static FileEntry Entry(string path) =>
        FileEntry.FromInfo(Directory.Exists(path) ? new DirectoryInfo(path) : new FileInfo(path));

    [Fact]
    public void Copies_files_and_directory_trees()
    {
        using var t = new TempDir();
        string file = t.File("src/one.txt", "1");
        string dir = t.Dir("src/tree");
        t.File("src/tree/deep/two.txt", "2");
        string dest = t.Dir("dest");

        OperationResult r = FileOperations.Copy([Entry(file), Entry(dir)], dest);

        Assert.False(r.HasErrors);
        Assert.Equal(2, r.Succeeded);
        Assert.Equal("1", File.ReadAllText(Path.Combine(dest, "one.txt")));
        Assert.Equal("2", File.ReadAllText(Path.Combine(dest, "tree", "deep", "two.txt")));
        Assert.True(File.Exists(file));
    }

    [Fact]
    public void Move_removes_source()
    {
        using var t = new TempDir();
        string file = t.File("src/one.txt");
        string dir = t.Dir("src/tree");
        t.File("src/tree/two.txt");
        string dest = t.Dir("dest");

        OperationResult r = FileOperations.Move([Entry(file), Entry(dir)], dest);

        Assert.False(r.HasErrors);
        Assert.False(File.Exists(file));
        Assert.False(Directory.Exists(dir));
        Assert.True(File.Exists(Path.Combine(dest, "tree", "two.txt")));
    }

    [Fact]
    public void Existing_target_is_an_error_unless_overwrite()
    {
        using var t = new TempDir();
        string file = t.File("src/one.txt", "new");
        t.File("dest/one.txt", "old");
        string dest = Path.Combine(t.Path, "dest");

        OperationResult r = FileOperations.Copy([Entry(file)], dest);
        Assert.True(r.HasErrors);
        Assert.Equal("old", File.ReadAllText(Path.Combine(dest, "one.txt")));

        r = FileOperations.Copy([Entry(file)], dest, ConflictResolver.OverwriteAll());
        Assert.False(r.HasErrors);
        Assert.Equal("new", File.ReadAllText(Path.Combine(dest, "one.txt")));
    }

    [Fact]
    public void Cannot_copy_directory_into_itself()
    {
        using var t = new TempDir();
        string dir = t.Dir("a");
        string inner = t.Dir("a/b");

        OperationResult r = FileOperations.Copy([Entry(dir)], inner);

        Assert.True(r.HasErrors);
        Assert.False(Directory.Exists(Path.Combine(inner, "a")));
    }

    [Fact]
    public void Deletes_read_only_files_and_trees()
    {
        using var t = new TempDir();
        string ro = t.File("ro.txt");
        File.SetAttributes(ro, FileAttributes.ReadOnly);
        string dir = t.Dir("tree");
        string inner = t.File("tree/x/ro2.txt");
        File.SetAttributes(inner, FileAttributes.ReadOnly);

        OperationResult r = FileOperations.Delete([Entry(ro), Entry(dir)]);

        Assert.False(r.HasErrors);
        Assert.False(File.Exists(ro));
        Assert.False(Directory.Exists(dir));
    }

    [Fact]
    public void Creates_and_renames()
    {
        using var t = new TempDir();
        string created = FileOperations.CreateDirectory(t.Path, "new folder");
        Assert.True(Directory.Exists(created));

        FileOperations.Rename(Entry(created), "renamed");
        Assert.True(Directory.Exists(Path.Combine(t.Path, "renamed")));
        Assert.Throws<ArgumentException>(() => FileOperations.CreateDirectory(t.Path, "  "));
    }
}
