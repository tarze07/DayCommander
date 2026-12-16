namespace DayCommander.Core;

public sealed record DriveEntry(string RootPath, string Label);

public static class Drives
{
    /// <summary>Ready drives (C:\, D:\, ... on Windows; mount points elsewhere).</summary>
    public static IReadOnlyList<DriveEntry> GetReadyDrives()
    {
        var result = new List<DriveEntry>();

        foreach (DriveInfo d in DriveInfo.GetDrives())
        {
            try
            {
                if (!d.IsReady)
                {
                    continue;
                }

                bool realDrive = d.DriveType is DriveType.Fixed or DriveType.Removable or DriveType.Network or DriveType.CDRom;
                if (!OperatingSystem.IsWindows() && !realDrive && d.RootDirectory.FullName != "/")
                {
                    continue; // skip /proc, /sys, tmpfs etc. outside Windows
                }

                string label = string.IsNullOrEmpty(d.VolumeLabel) ? d.DriveType.ToString() : d.VolumeLabel;
                result.Add(new DriveEntry(d.RootDirectory.FullName, $"{label}, {Formatting.FormatSize(d.AvailableFreeSpace)} free"));
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // Drive vanished or is not accessible – skip it.
            }
        }

        return result;
    }

    public static string? FreeSpaceText(string path)
    {
        try
        {
            string? root = Path.GetPathRoot(Path.GetFullPath(path));
            if (root is null)
            {
                return null;
            }

            var drive = new DriveInfo(root);
            return $"{Formatting.FormatSize(drive.AvailableFreeSpace)} free";
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException)
        {
            return null;
        }
    }
}
