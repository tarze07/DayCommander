using DayCommander;
using Terminal.Gui.App;
using Terminal.Gui.Input;
using Terminal.Gui.Views;

// Usage: DayCommander [leftPath] [rightPath]
string left = args.Length > 0 ? args[0] : Environment.CurrentDirectory;
string right = args.Length > 1 ? args[1] : left;

// F9 opens the pull-down menu (and closes it again), as in Midnight Commander.
MenuBar.DefaultKey = Key.F9;

using IApplication app = Application.Create().Init();
app.Run(new MainWindow(left, right));
