using GreyHackMessageHook.Deploy;

namespace GreyHackMessageHook.Tests;

public class InstallerProgressTests
{
    private static IEnumerable<(string, InstallerStepState, string, float)> Read(
        InstallerProgress progress
    )
    {
        return progress
            .GetSteps()
            .Select(step => (step.Label, step.State, step.Text, step.GetFraction()));
    }

    [Fact]
    public void ShouldWaitInEveryStepBeforeTheFirstProgress()
    {
        var progress = new InstallerProgress();

        Assert.All(
            progress.GetSteps(),
            step => Assert.Equal((InstallerStepState.Idle, "Waiting"), (step.State, step.Text))
        );
        Assert.Equal("Starting", progress.Describe());
        Assert.Equal(0f, progress.GetFraction());
    }

    [Fact]
    public void ShouldCompareTheAssetsAndCountTheirDeletions()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Comparison(0, 25));
        progress.Apply(new Progress.Deletion("old.txt"));
        progress.Apply(new Progress.Comparison(10, 25));

        Assert.Equal(
            [
                ("Check assets", InstallerStepState.Active, "10 of 25 compared", 0.4f),
                ("Delete removed", InstallerStepState.Active, "1 deleted", 0f),
                ("Write files", InstallerStepState.Idle, "Waiting", 0f),
                ("Compile", InstallerStepState.Idle, "Waiting", 0f),
                ("Finish", InstallerStepState.Idle, "Waiting", 0f),
            ],
            Read(progress)
        );
        Assert.Equal("10 of 25 compared", progress.Describe());

        progress.Apply(new Progress.Check(22, 3));
        progress.Apply(new Progress.Plan(3, 0));

        Assert.Equal(
            [
                ("Check assets", InstallerStepState.Complete, "22 unchanged · 3 to write", 1f),
                ("Delete removed", InstallerStepState.Complete, "1 deleted", 1f),
                ("Write files", InstallerStepState.Active, "0 of 3 written", 0f),
                ("Compile", InstallerStepState.Skip, "Nothing to compile", 1f),
                ("Finish", InstallerStepState.Idle, "Waiting", 0f),
            ],
            Read(progress)
        );
    }

    [Fact]
    public void ShouldSkipTheAssetStepsOfADeployWithoutAssets()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Plan(2, 1));
        progress.Apply(new Progress.Write("/root/main.src", 10));

        Assert.Equal(
            [
                ("Check assets", InstallerStepState.Skip, "No assets", 1f),
                ("Delete removed", InstallerStepState.Skip, "No assets", 1f),
                ("Write files", InstallerStepState.Active, "1 of 2 written", 0.5f),
                ("Compile", InstallerStepState.Idle, "Waiting", 0f),
                ("Finish", InstallerStepState.Idle, "Waiting", 0f),
            ],
            Read(progress)
        );
        Assert.Equal(2f / 5f, progress.GetFraction());
    }

    [Fact]
    public void ShouldSkipTheWritesOfAnAssetSyncWithoutChanges()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Comparison(0, 4));
        progress.Apply(new Progress.Check(4, 0));
        progress.Apply(new Progress.Plan(0, 0));

        Assert.Equal(
            [
                ("Check assets", InstallerStepState.Complete, "4 unchanged · 0 to write", 1f),
                ("Delete removed", InstallerStepState.Skip, "None", 1f),
                ("Write files", InstallerStepState.Skip, "Nothing to write", 1f),
                ("Compile", InstallerStepState.Skip, "Nothing to compile", 1f),
                ("Finish", InstallerStepState.Idle, "Waiting", 0f),
            ],
            Read(progress)
        );
    }

    [Fact]
    public void ShouldCompileAfterTheWritesAndFinishAtTheEnd()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Plan(1, 2));
        progress.Apply(new Progress.Write("/root/main.src", 10));
        progress.Apply(new Progress.CompilationStart("/root/src/main.src"));

        Assert.Equal("main.src · 0 of 2", progress.Describe());

        progress.Apply(new Progress.CompilationEnd("/root/main"));
        progress.Apply(new Progress.CompilationStart("/root/src/tool.src"));
        progress.Apply(new Progress.CompilationEnd("/root/tool"));
        progress.Apply(new Progress.Completion(1, 0, 0, 2));

        Assert.Equal("Finishing", progress.Describe());
        Assert.False(progress.IsComplete());
        Assert.True(progress.GetFraction() < 1f);

        progress.End("");

        Assert.Equal(
            [
                ("Check assets", InstallerStepState.Skip, "No assets", 1f),
                ("Delete removed", InstallerStepState.Skip, "No assets", 1f),
                ("Write files", InstallerStepState.Complete, "1 written", 1f),
                ("Compile", InstallerStepState.Complete, "2 compiled", 1f),
                ("Finish", InstallerStepState.Complete, "Done", 1f),
            ],
            Read(progress)
        );
        Assert.Equal(1f, progress.GetFraction());
        Assert.True(progress.IsComplete());
        Assert.False(progress.HasFailure());
    }

    [Fact]
    public void ShouldShowTheFailedCommandOverTheEndMessage()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Plan(1, 1));
        progress.Apply(new Progress.Write("/root/main.src", 10));
        progress.Apply(new Progress.CompilationStart("/root/main.src"));
        progress.Apply(new Progress.Failure("compile", "unexpected keyword 'end' at line 3"));
        progress.End("Grey Hack deploy failed");

        Assert.Equal(
            [
                ("Check assets", InstallerStepState.Skip, "No assets", 1f),
                ("Delete removed", InstallerStepState.Skip, "No assets", 1f),
                ("Write files", InstallerStepState.Complete, "1 written", 1f),
                ("Compile", InstallerStepState.Failure, "unexpected keyword 'end' at line 3", 0f),
                (
                    "Finish",
                    InstallerStepState.Failure,
                    "compile failed: unexpected keyword 'end' at line 3",
                    0f
                ),
            ],
            Read(progress)
        );
        Assert.True(progress.HasFailure());
    }

    [Fact]
    public void ShouldStopTheOpenStepsOfAStoppedDeploy()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Plan(30, 0));
        for (int index = 0; index < 12; index++)
        {
            progress.Apply(new Progress.Write($"/root/f{index}.txt", 10));
        }
        progress.End("The deploy session was stopped");

        Assert.Equal(
            [
                ("Check assets", InstallerStepState.Skip, "No assets", 1f),
                ("Delete removed", InstallerStepState.Skip, "No assets", 1f),
                ("Write files", InstallerStepState.Stop, "Stopped", 0.4f),
                ("Compile", InstallerStepState.Skip, "Nothing to compile", 1f),
                ("Finish", InstallerStepState.Failure, "The deploy session was stopped", 0f),
            ],
            Read(progress)
        );
        Assert.Equal("The deploy session was stopped", progress.Describe());
    }
}
