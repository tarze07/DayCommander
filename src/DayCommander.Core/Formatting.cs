using System.Globalization;

namespace DayCommander.Core;

public static class Formatting
{
    private static readonly string[] Units = ["B", "K", "M", "G", "T"];

    /// <summary>Compact size for a panel column, at most 7 characters ("123456", "12.3M").</summary>
    public static string FormatSize(long bytes)
    {
        if (bytes < 1_000_000)
        {
            return bytes.ToString(CultureInfo.InvariantCulture);
        }

        double value = bytes;
        int unit = 0;
        while (value >= 1000 && unit < Units.Length - 1)
        {
            value /= 1024;
            unit++;
        }

        string format = value < 10 ? "0.0" : "0";
        return value.ToString(format, CultureInfo.InvariantCulture) + Units[unit];
    }

    /// <summary>Human-readable size for messages: "512 B", "151 MB", "1.8 GB".</summary>
    public static string FormatBytes(long bytes)
    {
        string[] units = ["B", "KB", "MB", "GB", "TB"];
        double value = bytes;
        int unit = 0;
        while (value >= 1024 && unit < units.Length - 1)
        {
            value /= 1024;
            unit++;
        }

        string format = unit == 0 ? "0" : value < 10 ? "0.0" : "0";
        return value.ToString(format, CultureInfo.InvariantCulture) + " " + units[unit];
    }

    /// <summary>Fits text into a fixed width, truncating with "~" like mc does.</summary>
    public static string Fit(string text, int width)
    {
        if (width <= 0)
        {
            return string.Empty;
        }

        if (text.Length <= width)
        {
            return text.PadRight(width);
        }

        if (width == 1)
        {
            return "~";
        }

        int head = (width - 1) / 2;
        int tail = width - 1 - head;
        return string.Concat(text.AsSpan(0, head), "~", text.AsSpan(text.Length - tail));
    }
}
