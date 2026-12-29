using System.Diagnostics;
using DayCommander.Core;

namespace DayCommander;

/// <summary>
/// The screen behind the panels, as in mc: Ctrl+O hides the panels and leaves a shell prompt with the
/// output of the commands run so far. Commands, "cd" and the history (Up / Down) work there;
/// Ctrl+O or "exit" brings the panels back, in the directory the console ended in.
/// Runs while Terminal.Gui is shut down, on the plain console.
/// </summary>
internal static class ConsoleMode
{
    private static bool _hintShown;

    /// <summary>Runs one command typed on the panel command line, then returns at once.</summary>
    public static void RunCommand(string command, string directory)
    {
        Console.WriteLine($"{directory}> {command}");
        Execute(command, directory);
    }

    /// <summary>The console prompt; returns the directory it ended in.</summary>
    public static string Run(string directory, CommandHistory history)
    {
        if (!_hintShown)
        {
            _hintShown = true;
            Console.WriteLine();
            Console.WriteLine("[DayCommander] Panels hidden. Ctrl+O (or exit) brings them back; Up/Down: history.");
        }

        string cwd = directory;
        bool treatCtrlC = Console.TreatControlCAsInput;
        Console.TreatControlCAsInput = true;
        try
        {
            while (true)
            {
                string? line = ReadLine(cwd, history);
                if (line is null)
                {
                    return cwd; // Ctrl+O
                }

                string command = line.Trim();
                if (command.Length == 0)
                {
                    continue;
                }

                history.Push(command);
                if (ShellCommand.IsExit(command))
                {
                    return cwd;
                }

                if (ShellCommand.CdTarget(command, cwd) is { } target)
                {
                    if (Directory.Exists(target))
                    {
                        cwd = target;
                    }
                    else
                    {
                        Console.WriteLine($"cd: no such directory: {target}");
                    }

                    continue;
                }

                Console.TreatControlCAsInput = false;
                Execute(command, cwd);
                Console.TreatControlCAsInput = true;
            }
        }
        finally
        {
            Console.TreatControlCAsInput = treatCtrlC;
        }
    }

    /// <summary>Runs a command with the console as its input and output, and waits for it.</summary>
    private static void Execute(string command, string directory)
    {
        ProcessStartInfo psi = ShellRunner.StartInfo(command, directory);

        // Ctrl+C stops the command, not DayCommander.
        ConsoleCancelEventHandler ignore = (_, e) => e.Cancel = true;
        Console.CancelKeyPress += ignore;
        try
        {
            using Process process = Process.Start(psi)!;
            process.WaitForExit();
        }
        catch (Exception ex) when (ex is System.ComponentModel.Win32Exception or InvalidOperationException)
        {
            Console.WriteLine($"Cannot run the command: {ex.Message}");
        }
        finally
        {
            Console.CancelKeyPress -= ignore;
        }

        // Start the next prompt on a line of its own.
        try
        {
            if (Console.CursorLeft > 0)
            {
                Console.WriteLine();
            }
        }
        catch (IOException)
        {
        }
    }

    /// <summary>Reads one line at the prompt; null when Ctrl+O was pressed.</summary>
    private static string? ReadLine(string cwd, CommandHistory history)
    {
        var editor = new LineEditor();
        string prompt = cwd + "> ";
        while (true)
        {
            Draw(prompt, editor);
            ConsoleKeyInfo key = Console.ReadKey(intercept: true);
            switch (editor.Handle(key, history))
            {
                case LineEditor.Result.Back:
                    Clear();
                    return null;
                case LineEditor.Result.Enter:
                    Draw(prompt, editor);
                    Console.WriteLine();
                    return editor.Text;
                case LineEditor.Result.Cancel:
                    Draw(prompt, editor);
                    Console.WriteLine("^C");
                    editor = new LineEditor();
                    history.Reset();
                    break;
            }
        }
    }

    private static int Width => Math.Max(20, SafeWindowWidth());

    private static int SafeWindowWidth()
    {
        try
        {
            return Console.WindowWidth;
        }
        catch (IOException)
        {
            return 80;
        }
    }

    /// <summary>Redraws the prompt line, scrolled sideways when it does not fit.</summary>
    private static void Draw(string prompt, LineEditor editor)
    {
        int width = Width - 1;
        if (prompt.Length > width / 2)
        {
            prompt = "..." + prompt[^(width / 2 - 3)..];
        }

        int room = Math.Max(1, width - prompt.Length);
        int start = Math.Max(0, editor.Cursor - room + 1);
        string shown = editor.Text[start..];
        if (shown.Length > room)
        {
            shown = shown[..room];
        }

        // One write, so the cursor is not seen jumping to the end of the line and back.
        Console.Write("\r" + (prompt + shown).PadRight(width) + "\r" + prompt + editor.Text[start..editor.Cursor]);
    }

    private static void Clear() => Console.Write("\r" + new string(' ', Width - 1) + "\r");
}

/// <summary>The line being typed at the console prompt: editing keys and the history.</summary>
internal sealed class LineEditor
{
    public enum Result
    {
        Keep,
        Enter,
        Cancel,
        Back,
    }

    public string Text { get; private set; } = string.Empty;

    public int Cursor { get; private set; }

    public Result Handle(ConsoleKeyInfo key, CommandHistory history)
    {
        bool ctrl = key.Modifiers.HasFlag(ConsoleModifiers.Control);
        if (key.KeyChar == '\x0f' || (ctrl && key.Key == ConsoleKey.O))
        {
            return Result.Back;
        }

        if (key.KeyChar == '\x03' || (ctrl && key.Key == ConsoleKey.C))
        {
            return Result.Cancel;
        }

        switch (key.Key)
        {
            case ConsoleKey.Enter:
                return Result.Enter;
            case ConsoleKey.Escape:
                Set(string.Empty);
                history.Reset();
                break;
            case ConsoleKey.UpArrow:
                if (history.Older(Text) is { } older)
                {
                    Set(older);
                }

                break;
            case ConsoleKey.DownArrow:
                if (history.Newer() is { } newer)
                {
                    Set(newer);
                }

                break;
            case ConsoleKey.LeftArrow:
                Cursor = Math.Max(0, Cursor - 1);
                break;
            case ConsoleKey.RightArrow:
                Cursor = Math.Min(Text.Length, Cursor + 1);
                break;
            case ConsoleKey.Home:
                Cursor = 0;
                break;
            case ConsoleKey.End:
                Cursor = Text.Length;
                break;
            case ConsoleKey.Backspace:
                if (Cursor > 0)
                {
                    Text = Text.Remove(Cursor - 1, 1);
                    Cursor--;
                }

                break;
            case ConsoleKey.Delete:
                if (Cursor < Text.Length)
                {
                    Text = Text.Remove(Cursor, 1);
                }

                break;
            default:
                if (key.KeyChar != '\0' && !char.IsControl(key.KeyChar))
                {
                    Text = Text.Insert(Cursor, key.KeyChar.ToString());
                    Cursor++;
                }

                break;
        }

        return Result.Keep;
    }

    private void Set(string text)
    {
        Text = text;
        Cursor = text.Length;
    }
}
