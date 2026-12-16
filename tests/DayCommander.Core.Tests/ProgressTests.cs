namespace DayCommander.Core.Tests;

public class ProgressTests
{
    private static FileEntry Entry(string path) =>
        FileEntry.FromInfo(Directory.Exists(path) ? new DirectoryInfo(path) : new FileInfo(path));

    [Fact]
    public void Measure_counts_files_and_bytes_recursively()
    {
        using var t = new TempDir();
        string file = t.File("a.txt", "12345");
        string dir = t.Dir("tree");
        t.File("tree/b.txt", "123");
        t.File("tree/deep/c.txt", "12");

        (int files, long bytes) = FileOperations.Measure([Entry(file), Entry(dir)]);

        Assert.Equal(3, files);
        Assert.Equal(10, bytes);
    }

    [Fact]
    public void Copy_reports_full_progress_when_done()
    {
        using var t = new TempDir();
        string big = t.File("src/big.bin", new string('x', 3 * 1024 * 1024 + 17));
        string dir = t.Dir("src/tree");
        t.File("src/tree/small.txt", "abc");
        string dest = t.Dir("dest");
        var progress = new OperationProgress();

        OperationResult r = FileOperations.Copy([Entry(big), Entry(dir)], dest, progress: progress);

        ProgressSnapshot s = progress.Snapshot();
        Assert.False(r.HasErrors);
        Assert.Equal(2, s.FilesTotal);
        Assert.Equal(2, s.FilesDone);
        Assert.Equal(s.BytesTotal, s.BytesDone);
        Assert.Equal(3 * 1024 * 1024 + 20, s.BytesTotal);
        Assert.Equal(1.0, s.TotalFraction);
        Assert.Equal(File.GetLastWriteTimeUtc(big), File.GetLastWriteTimeUtc(Path.Combine(dest, "big.bin")));
    }

    [Fact]
    public void Failed_files_still_count_towards_totals()
    {
        using var t = new TempDir();
        string a = t.File("src/a.txt", "aaaa");
        t.File("dest/a.txt", "old");
        string dest = Path.Combine(t.Path, "dest");
        var progress = new OperationProgress();

        OperationResult r = FileOperations.Copy([Entry(a)], dest, progress: progress);

        Assert.True(r.HasErrors);
        Assert.Equal(1, progress.Snapshot().FilesDone);
        Assert.Equal(1.0, progress.Snapshot().TotalFraction);
    }

    [Fact]
    public void Cancelled_copy_leaves_no_partial_file()
    {
        using var t = new TempDir();
        string big = t.File("src/big.bin", new string('x', 4 * 1024 * 1024));
        string dest = t.Dir("dest");
        using var cts = new CancellationTokenSource();

        // Cancel as soon as the first megabyte has been written.
        var progress = new OperationProgress();
        progress.BytesAdded += _ => cts.Cancel();
        OperationResult r = FileOperations.Transfer(
            [new TransferItem(Entry(big), Path.Combine(dest, "big.bin"))],
            move: false,
            progress: progress,
            cancellationToken: cts.Token);

        Assert.True(progress.Snapshot().BytesDone > 0);
        Assert.True(r.Cancelled);
        Assert.False(File.Exists(Path.Combine(dest, "big.bin")));
        Assert.True(File.Exists(big));
    }

    [Fact]
    public void Cancelled_move_keeps_source()
    {
        using var t = new TempDir();
        string a = t.File("src/a.txt");
        string dest = t.Dir("dest");
        using var cts = new CancellationTokenSource();
        cts.Cancel();

        OperationResult r = FileOperations.Move([Entry(a)], dest, cancellationToken: cts.Token);

        Assert.True(r.Cancelled);
        Assert.True(File.Exists(a));
        Assert.Equal(0, r.Succeeded);
        Assert.Equal(0, r.FilesProcessed);
        Assert.Equal(1, r.FilesTotal);
    }

    [Fact]
    public void Transfer_can_copy_under_a_new_name()
    {
        using var t = new TempDir();
        string a = t.File("a.txt", "data");
        string dir = t.Dir("tree");
        t.File("tree/x.txt", "x");

        OperationResult r = FileOperations.Transfer(
            [
                new TransferItem(Entry(a), Path.Combine(t.Path, "copy of a.txt")),
                new TransferItem(Entry(dir), Path.Combine(t.Path, "tree2")),
            ],
            move: false);

        Assert.False(r.HasErrors);
        Assert.Equal("data", File.ReadAllText(Path.Combine(t.Path, "copy of a.txt")));
        Assert.True(File.Exists(Path.Combine(t.Path, "tree2", "x.txt")));
    }

    [Fact]
    public void Delete_reports_file_counts()
    {
        using var t = new TempDir();
        string dir = t.Dir("tree");
        t.File("tree/1.txt");
        t.File("tree/sub/2.txt");
        string f = t.File("3.txt");
        var progress = new OperationProgress();

        OperationResult r = FileOperations.Delete([Entry(dir), Entry(f)], progress);

        Assert.False(r.HasErrors);
        Assert.Equal(3, progress.Snapshot().FilesTotal);
        Assert.Equal(3, progress.Snapshot().FilesDone);
    }

    [Fact]
    public void Snapshot_estimates_remaining_time()
    {
        var s = new ProgressSnapshot("f", 1, 2, 50, 100, 50, 100, TimeSpan.FromSeconds(5));

        Assert.Equal(10, s.BytesPerSecond);
        Assert.Equal(TimeSpan.FromSeconds(5), s.Remaining);
        Assert.Equal(0.5, s.TotalFraction);
    }
}
