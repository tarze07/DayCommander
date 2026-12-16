using DayCommander;
using Terminal.Gui.App;

// Usage: DayCommander [leftPath] [rightPath]
string left = args.Length > 0 ? args[0] : Environment.CurrentDirectory;
string right = args.Length > 1 ? args[1] : left;

using IApplication app = Application.Create().Init();
app.Run(new MainWindow(left, right));
