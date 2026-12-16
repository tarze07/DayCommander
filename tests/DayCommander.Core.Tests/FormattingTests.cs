namespace DayCommander.Core.Tests;

public class FormattingTests
{
    [Theory]
    [InlineData(0, "0")]
    [InlineData(999_999, "999999")]
    [InlineData(1_500_000, "1.4M")]
    [InlineData(50L * 1024 * 1024 * 1024, "50G")]
    public void FormatSize_is_compact(long bytes, string expected) =>
        Assert.Equal(expected, Formatting.FormatSize(bytes));

    [Theory]
    [InlineData("short", 8, "short   ")]
    [InlineData("averyverylongname.txt", 9, "aver~.txt")]
    [InlineData("abc", 1, "~")]
    public void Fit_pads_or_truncates(string text, int width, string expected) =>
        Assert.Equal(expected, Formatting.Fit(text, width));

    [Theory]
    [InlineData("readme.txt", "*.txt", true)]
    [InlineData("README.TXT", "*.txt", true)]
    [InlineData("readme.md", "*.txt", false)]
    [InlineData("a1.log", "a?.log", true)]
    [InlineData("file.with+regex(chars)", "*+regex(*", true)]
    [InlineData("anything", "*.*", true)]
    public void Wildcard_matches_dos_style(string name, string pattern, bool expected) =>
        Assert.Equal(expected, Wildcard.IsMatch(name, pattern));
}

public class FormatBytesTests
{
    [Theory]
    [InlineData(512, "512 B")]
    [InlineData(1536, "1.5 KB")]
    [InlineData(151L * 1024 * 1024, "151 MB")]
    [InlineData(1932735283L, "1.8 GB")]
    public void FormatBytes_uses_units(long bytes, string expected) =>
        Assert.Equal(expected, Formatting.FormatBytes(bytes));
}
