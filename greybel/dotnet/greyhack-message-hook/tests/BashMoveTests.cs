namespace GreyHackMessageHook.Tests;

public class BashMoveTests
{
    private readonly List<string> moves = [];
    private readonly List<string> failures = [];

    [Fact]
    public async Task ShouldMoveBashBackAfterTheStep()
    {
        BashMove move = CreateMove(_ => false);

        int result = await move.Run("x1", () => Task.FromResult(7));

        Assert.Equal(7, result);
        Assert.Equal(["/bin/bash -> /bin/x1", "/bin/x1 -> /bin/bash"], moves);
    }

    [Fact]
    public async Task ShouldMoveBashBackAfterAFailedStep()
    {
        BashMove move = CreateMove(_ => false);

        var error = await Assert.ThrowsAsync<TimeoutException>(() =>
            move.Run<int>("x1", () => throw new TimeoutException("window"))
        );

        Assert.Equal("window", error.Message);
        Assert.Equal(["/bin/bash -> /bin/x1", "/bin/x1 -> /bin/bash"], moves);
        Assert.Empty(failures);
    }

    [Fact]
    public async Task ShouldMoveBashBackWhenMovingItAwayFails()
    {
        BashMove move = CreateMove(path => path == "/bin/bash");

        await Assert.ThrowsAsync<InvalidOperationException>(() =>
            move.Run("x1", () => Task.FromResult(1))
        );

        Assert.Equal(["/bin/bash -> /bin/x1", "/bin/x1 -> /bin/bash"], moves);
    }

    [Fact]
    public async Task ShouldRethrowTheStepFailureWhenTheMoveBackFails()
    {
        BashMove move = CreateMove(path => path == "/bin/x1");

        await Assert.ThrowsAsync<TimeoutException>(() =>
            move.Run<int>("x1", () => throw new TimeoutException("window"))
        );

        Assert.Equal(["can't move /bin/x1 back to /bin/bash: refused"], failures);
    }

    [Fact]
    public async Task ShouldReportAFailedMoveBackAfterTheStep()
    {
        BashMove move = CreateMove(path => path == "/bin/x1");

        var error = await Assert.ThrowsAsync<Exception>(() =>
            move.Run("x1", () => Task.FromResult(1))
        );

        Assert.Equal("can't move /bin/x1 back to /bin/bash: refused", error.Message);
    }

    private BashMove CreateMove(Func<string, bool> refuse)
    {
        return new BashMove(
            (path, folder, name) =>
            {
                moves.Add($"{path} -> {folder}/{name}");
                return refuse(path)
                    ? Task.FromException(new InvalidOperationException("refused"))
                    : Task.CompletedTask;
            },
            failures.Add
        );
    }
}
