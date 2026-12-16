using System.Diagnostics;

namespace DayCommander.Core;

/// <summary>An immutable view of an operation's progress at one moment.</summary>
public sealed record ProgressSnapshot(
    string CurrentItem,
    int FilesDone,
    int FilesTotal,
    long BytesDone,
    long BytesTotal,
    long CurrentFileBytesDone,
    long CurrentFileBytesTotal,
    TimeSpan Elapsed)
{
    public double TotalFraction => BytesTotal > 0
        ? Math.Clamp((double)BytesDone / BytesTotal, 0, 1)
        : FilesTotal > 0 ? Math.Clamp((double)FilesDone / FilesTotal, 0, 1) : 0;

    public double CurrentFileFraction => CurrentFileBytesTotal > 0
        ? Math.Clamp((double)CurrentFileBytesDone / CurrentFileBytesTotal, 0, 1)
        : 0;

    /// <summary>Average speed in bytes per second, or 0 before there is enough data.</summary>
    public double BytesPerSecond => Elapsed.TotalSeconds >= 0.2 ? BytesDone / Elapsed.TotalSeconds : 0;

    public TimeSpan? Remaining => BytesPerSecond > 0 && BytesTotal > BytesDone
        ? TimeSpan.FromSeconds((BytesTotal - BytesDone) / BytesPerSecond)
        : null;
}

/// <summary>
/// Thread-safe progress counters. File operations write to it from a worker thread;
/// the UI polls <see cref="Snapshot"/> on a timer, so progress never floods the UI thread.
/// </summary>
public sealed class OperationProgress
{
    private readonly object _lock = new();
    private readonly Stopwatch _stopwatch = Stopwatch.StartNew();
    private string _currentItem = string.Empty;
    private int _filesDone;
    private int _filesTotal;
    private long _bytesDone;
    private long _bytesTotal;
    private long _fileDone;
    private long _fileTotal;

    public void SetTotals(int files, long bytes)
    {
        lock (_lock)
        {
            _filesTotal = files;
            _bytesTotal = bytes;
        }
    }

    public void StartFile(string name, long size)
    {
        lock (_lock)
        {
            _currentItem = name;
            _fileDone = 0;
            _fileTotal = size;
        }
    }

    /// <summary>Raised on the worker thread after each copied chunk. Keep handlers short.</summary>
    public event Action<long>? BytesAdded;

    public void AddBytes(long count)
    {
        lock (_lock)
        {
            _fileDone += count;
            _bytesDone += count;
        }

        BytesAdded?.Invoke(count);
    }

    /// <summary>Marks the current file finished; any bytes not reported yet are counted now.</summary>
    public void CompleteFile()
    {
        lock (_lock)
        {
            if (_fileTotal > _fileDone)
            {
                _bytesDone += _fileTotal - _fileDone;
                _fileDone = _fileTotal;
            }

            _filesDone++;
        }
    }

    /// <summary>Counts a file that was skipped or failed, so the totals still add up.</summary>
    public void SkipFile(long size)
    {
        lock (_lock)
        {
            _bytesDone += Math.Max(0, size - _fileDone);
            _fileDone = 0;
            _filesDone++;
        }
    }

    /// <summary>Stops the clock, e.g. while a question is shown to the user.</summary>
    public void Pause()
    {
        lock (_lock)
        {
            _stopwatch.Stop();
        }
    }

    public void Resume()
    {
        lock (_lock)
        {
            _stopwatch.Start();
        }
    }

    public ProgressSnapshot Snapshot()
    {
        lock (_lock)
        {
            return new ProgressSnapshot(_currentItem, _filesDone, _filesTotal, _bytesDone, _bytesTotal, _fileDone, _fileTotal, _stopwatch.Elapsed);
        }
    }
}
