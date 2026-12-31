using System.Diagnostics;

namespace GreyHackTestSupport.Game;

internal sealed class StartupTimer
{
    private readonly Stopwatch total = Stopwatch.StartNew();
    private readonly Stopwatch step = Stopwatch.StartNew();

    public void Finish(string name)
    {
        Report(name, step);
        step.Restart();
    }

    public void FinishTotal() => Report("total", total);

    private static void Report(string name, Stopwatch watch) =>
        Console.Error.WriteLine($"[greyhack-test-support] {name}: {watch.ElapsedMilliseconds} ms");
}
