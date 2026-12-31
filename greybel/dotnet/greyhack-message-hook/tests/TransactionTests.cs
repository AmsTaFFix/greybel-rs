using GreyHackMessageHook.TerminalExtension;
using GreyHackMessageHook.Tests.Support;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests;

public class TransactionTests
{
    [Fact]
    public void ShouldRunTheSharedTransactionCases()
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "transactions.json");

        foreach (JObject fixture in JArray.Parse(File.ReadAllText(path)).Cast<JObject>())
        {
            var buffer = new TransactionBuffer();
            var imageOffsets = new ImageOffsetReader();
            var model = new SceneModel();
            var now = TimeSpan.Zero;
            var results = new JArray();
            var executionNames = new List<string>();
            var rejectionNames = new List<string>();

            foreach (JObject step in fixture["steps"]!.Cast<JObject>())
            {
                if (step["seconds"] != null)
                {
                    now += TimeSpan.FromSeconds(step.Value<int>("seconds"));
                    continue;
                }

                imageOffsets.StartBatch();
                int repeat = step["repeat"]?.Value<int>() ?? 1;
                for (int round = 0; round < repeat; round++)
                {
                    foreach (JToken json in step["commands"]!)
                    {
                        Command? command;
                        try
                        {
                            command = imageOffsets.Read(CommandJson.Read(json));
                        }
                        catch (TerminalCommandException)
                        {
                            rejectionNames.Add(CommandBatch.GetName(CommandJson.Read(json)));
                            continue;
                        }
                        if (command == null)
                        {
                            continue;
                        }

                        TransactionResult? timeoutResult = buffer.Expire(now);
                        if (timeoutResult != null)
                        {
                            results.Add(Describe(timeoutResult));
                        }

                        TransactionStep result = buffer.Receive(command, now, model.GetMemory());
                        switch (result.Kind)
                        {
                            case TransactionStepKind.Execute:
                                Execute(model, command, executionNames);
                                break;
                            case TransactionStepKind.Apply:
                                var failures = new List<Failure>();
                                foreach (Command batchCommand in result.Commands)
                                {
                                    if (!Execute(model, batchCommand, executionNames))
                                    {
                                        failures.Add(
                                            new Failure(CommandBatch.GetIndex(batchCommand))
                                        );
                                    }
                                }
                                results.Add(
                                    Describe(
                                        new TransactionResult(
                                            result.Result!.Transaction,
                                            result.Result.Status,
                                            result.Result.ArrivalCount,
                                            failures
                                        )
                                    )
                                );
                                break;
                            case TransactionStepKind.Report:
                                results.Add(Describe(result.Result!));
                                break;
                        }
                    }
                }
            }

            string name = fixture.Value<string>("name")!;
            Assert.True(JToken.DeepEquals(fixture["results"], results), $"{name}: {results}");
            Assert.Equal(fixture["executed"]!.Values<string>(), executionNames);
            Assert.Equal(
                fixture["rejected"]?.Values<string>() ?? Enumerable.Empty<string>(),
                rejectionNames
            );
            if (fixture["images"] is JArray images)
            {
                AssertImages(fixture, model, images.Values<uint>().ToHashSet(), name);
            }
        }
    }

    private static void AssertImages(
        JObject fixture,
        SceneModel model,
        HashSet<uint> fixtureIds,
        string name
    )
    {
        var ids = new HashSet<uint>(fixtureIds);
        foreach (JToken command in fixture.SelectTokens("steps[*].commands[*].Image.image"))
        {
            ids.Add(command.Value<uint>());
        }
        foreach (uint id in ids)
        {
            Assert.True(
                (model.FindImageOrNull(id) != null) == fixtureIds.Contains(id),
                $"{name}: image {id}"
            );
        }
    }

    private static bool Execute(SceneModel model, Command command, List<string> executionNames)
    {
        executionNames.Add(CommandBatch.GetName(command));
        try
        {
            model.Apply(command);
            return true;
        }
        catch (TerminalCommandException)
        {
            return false;
        }
    }

    private static JObject Describe(TransactionResult result)
    {
        return new JObject
        {
            ["transaction"] = result.Transaction,
            ["status"] = result.Status.ToString(),
            ["arrivalCount"] = result.ArrivalCount,
            ["failures"] = new JArray(
                result.Failures.Select(failure => new JObject { ["kind"] = failure.Kind })
            ),
        };
    }
}
