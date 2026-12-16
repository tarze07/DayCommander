namespace DayCommander.Core.Tests;

public class ConflictTests
{
    private static FileEntry Entry(string path) =>
        FileEntry.FromInfo(Directory.Exists(path) ? new DirectoryInfo(path) : new FileInfo(path));

    private static readonly DateTime Old = new(2020, 1, 1, 0, 0, 0, DateTimeKind.Utc);
    private static readonly DateTime New = new(2024, 1, 1, 0, 0, 0, DateTimeKind.Utc);

    /// <summary>src has a.txt, b.txt, c.txt (new); dest has the same names (old content), plus d.txt only in src.</summary>
    private static (TempDir T, string Src, string Dest) Setup()
    {
        var t = new TempDir();
        string src = t.Dir("src");
        string dest = t.Dir("dest");
        foreach (string n in new[] { "a", "b", "c" })
        {
            File.SetLastWriteTimeUtc(t.File($"src/{n}.txt", "new " + n), New);
            File.SetLastWriteTimeUtc(t.File($"dest/{n}.txt", "old"), Old);
        }

        t.File("src/d.txt", "new d");
        return (t, src, dest);
    }

    private static IReadOnlyList<FileEntry> Files(string dir) =>
        Directory.GetFiles(dir).Order(StringComparer.Ordinal).Select(Entry).ToList();

    private static string Read(string dest, string name) => File.ReadAllText(Path.Combine(dest, name));

    [Fact]
    public void Asks_per_file_and_honours_each_answer()
    {
        (TempDir t, string src, string dest) = Setup();
        using (t)
        {
            var asked = new List<string>();
            var answers = new Queue<ConflictChoice>([ConflictChoice.Overwrite, ConflictChoice.Skip, ConflictChoice.Overwrite]);
            var resolver = ConflictResolver.Ask(c =>
            {
                asked.Add(Path.GetFileName(c.TargetPath));
                return answers.Dequeue();
            });

            OperationResult r = FileOperations.Copy(Files(src), dest, resolver);

            Assert.Equal(["a.txt", "b.txt", "c.txt"], asked);
            Assert.Equal("new a", Read(dest, "a.txt"));
            Assert.Equal("old", Read(dest, "b.txt"));
            Assert.Equal("new c", Read(dest, "c.txt"));
            Assert.Equal("new d", Read(dest, "d.txt"));
            Assert.Equal(1, r.Skipped);
            Assert.Equal(3, r.Succeeded);
            Assert.False(r.HasErrors);
        }
    }

    [Fact]
    public void All_stops_asking_and_overwrites_the_rest()
    {
        (TempDir t, string src, string dest) = Setup();
        using (t)
        {
            int questions = 0;
            var resolver = ConflictResolver.Ask(_ =>
            {
                questions++;
                return questions == 1 ? ConflictChoice.Skip : ConflictChoice.OverwriteAll;
            });

            FileOperations.Copy(Files(src), dest, resolver);

            Assert.Equal(2, questions);
            Assert.Equal("old", Read(dest, "a.txt"));
            Assert.Equal("new b", Read(dest, "b.txt"));
            Assert.Equal("new c", Read(dest, "c.txt"));
        }
    }

    [Fact]
    public void None_skips_every_conflict()
    {
        (TempDir t, string src, string dest) = Setup();
        using (t)
        {
            OperationResult r = FileOperations.Copy(Files(src), dest, ConflictResolver.Ask(_ => ConflictChoice.SkipAll));

            Assert.All(["a.txt", "b.txt", "c.txt"], n => Assert.Equal("old", Read(dest, n)));
            Assert.Equal("new d", Read(dest, "d.txt"));
            Assert.Equal(3, r.Skipped);
        }
    }

    [Fact]
    public void Older_overwrites_only_older_targets()
    {
        (TempDir t, string src, string dest) = Setup();
        using (t)
        {
            // Make b.txt in the target newer than the source.
            File.SetLastWriteTimeUtc(Path.Combine(dest, "b.txt"), New.AddDays(1));

            OperationResult r = FileOperations.Copy(Files(src), dest, ConflictResolver.OverwriteOlder());

            Assert.Equal("new a", Read(dest, "a.txt"));
            Assert.Equal("old", Read(dest, "b.txt"));
            Assert.Equal("new c", Read(dest, "c.txt"));
            Assert.Equal(1, r.Skipped);
        }
    }

    [Fact]
    public void Abort_stops_the_operation()
    {
        (TempDir t, string src, string dest) = Setup();
        using (t)
        {
            OperationResult r = FileOperations.Copy(Files(src), dest, ConflictResolver.Ask(_ => ConflictChoice.Abort));

            Assert.True(r.Cancelled);
            Assert.Equal("old", Read(dest, "a.txt"));
            Assert.False(File.Exists(Path.Combine(dest, "d.txt")));
        }
    }

    [Fact]
    public void Skipped_files_stay_in_the_source_when_moving_a_tree()
    {
        using var t = new TempDir();
        string tree = t.Dir("src/tree");
        t.File("src/tree/keep.txt", "new");
        t.File("src/tree/go.txt", "go");
        t.File("src/tree/sub/deep.txt", "deep");
        t.File("dest/tree/keep.txt", "old");
        string dest = Path.Combine(t.Path, "dest");

        OperationResult r = FileOperations.Move([Entry(tree)], dest, ConflictResolver.SkipAll());

        Assert.Equal("old", Read(Path.Combine(dest, "tree"), "keep.txt"));
        Assert.Equal("go", Read(Path.Combine(dest, "tree"), "go.txt"));
        Assert.Equal("deep", File.ReadAllText(Path.Combine(dest, "tree", "sub", "deep.txt")));
        Assert.True(File.Exists(Path.Combine(tree, "keep.txt")), "skipped file must not be lost");
        Assert.False(File.Exists(Path.Combine(tree, "go.txt")));
        Assert.False(Directory.Exists(Path.Combine(tree, "sub")), "emptied directories are removed");
        Assert.Equal(1, r.Skipped);
    }

    [Fact]
    public void Overwrites_read_only_target()
    {
        (TempDir t, string src, string dest) = Setup();
        using (t)
        {
            string target = Path.Combine(dest, "a.txt");
            File.SetAttributes(target, FileAttributes.ReadOnly);

            OperationResult r = FileOperations.Copy([Entry(Path.Combine(src, "a.txt"))], dest, ConflictResolver.OverwriteAll());

            Assert.False(r.HasErrors);
            Assert.Equal("new a", File.ReadAllText(target));
        }
    }

    [Fact]
    public void Cancelled_overwrite_keeps_the_existing_file()
    {
        using var t = new TempDir();
        string big = t.File("src/big.bin", new string('x', 3 * 1024 * 1024));
        string existing = t.File("dest/big.bin", "precious");
        using var cts = new CancellationTokenSource();
        var progress = new OperationProgress();
        progress.BytesAdded += _ => cts.Cancel();

        OperationResult r = FileOperations.Copy([Entry(big)], Path.Combine(t.Path, "dest"), ConflictResolver.OverwriteAll(), progress, cts.Token);

        Assert.True(r.Cancelled);
        Assert.Equal("precious", File.ReadAllText(existing));
        Assert.Single(Directory.GetFiles(Path.Combine(t.Path, "dest"))); // no temp file left
    }

    [Fact]
    public void File_cannot_replace_a_directory()
    {
        using var t = new TempDir();
        string file = t.File("src/x", "file");
        t.Dir("dest/x");

        OperationResult r = FileOperations.Copy([Entry(file)], Path.Combine(t.Path, "dest"), ConflictResolver.OverwriteAll());

        Assert.True(r.HasErrors);
        Assert.True(Directory.Exists(Path.Combine(t.Path, "dest", "x")));
    }
}
