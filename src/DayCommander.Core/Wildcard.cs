using System.Text.RegularExpressions;

namespace DayCommander.Core;

/// <summary>DOS-style wildcard matching ("*" and "?"), case-insensitive.</summary>
public static class Wildcard
{
    public static bool IsMatch(string name, string pattern)
    {
        if (string.IsNullOrEmpty(pattern) || pattern is "*" or "*.*")
        {
            return true;
        }

        string regex = "^" + Regex.Escape(pattern).Replace(@"\*", ".*").Replace(@"\?", ".") + "$";
        return Regex.IsMatch(name, regex, RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    }
}
