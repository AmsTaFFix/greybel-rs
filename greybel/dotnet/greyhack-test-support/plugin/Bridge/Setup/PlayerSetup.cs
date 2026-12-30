using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using GreyHackTestSupport.Plugin.Bridge.Connection;
using GreyHackTestSupport.Plugin.Bridge.Fixtures;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Plugin.Patches;
using GreyHackTestSupport.Protocol.Provider;
using GameProtocol = GreyHackMessageHook.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Setup;

internal sealed class PlayerSetup(
    MainThread main,
    Player player,
    WorldRestore restore,
    FixtureStore store,
    IReadOnlyList<IFixture> fixtures
)
{
    private static readonly TimeSpan NewPlayerTime = TimeSpan.FromSeconds(120);

    /// <summary>Concurrent setups would wait for the same new computer.</summary>
    private Task currentSetup = Task.CompletedTask;

    public void ReplaceComputer(Requester requester)
    {
        main.Post(
            requester,
            async () =>
            {
                Task previous = currentSetup;
                TaskCompletionSource<bool> completion = new TaskCompletionSource<bool>();
                currentSetup = completion.Task;

                try
                {
                    await previous;
                    requester.Reply(await CreateComputer());
                }
                finally
                {
                    completion.SetResult(true);
                }
            }
        );
    }

    private async Task<Reply> CreateComputer()
    {
        GameMemberTable.CheckMembers();
        foreach (IFixture fixture in fixtures)
        {
            fixture.Reset();
        }
        restore.Restore();
        store.Reset();

        TaskCompletionSource<bool> installation = new TaskCompletionSource<bool>();
        Action signalInstallation = () => installation.TrySetResult(true);

        NewPlayerPatch.NotifyNewComputer += signalInstallation;

        try
        {
            BiosMenuPatch.DeleteComputer = true;
            PlayerClient.Singleton.Disconnect();

            if (
                await Task.WhenAny(installation.Task, Task.Delay(NewPlayerTime))
                != installation.Task
            )
            {
                throw new InvalidOperationException(
                    "The game didn't create the new player's computer"
                );
            }
        }
        finally
        {
            NewPlayerPatch.NotifyNewComputer -= signalInstallation;
        }

        PlayerServer server = player.Server;
        PlayerComputer computer = server.GetComputer();
        ZeroDayPlayerInfo zeroDay = Database.Singleton.GetZeroDayRequestPlayer(
            server.GetPlayerID()
        );
        zeroDay.ResetLoginAttempts();
        zeroDay.ResetSoloAttempts();
        Database.Singleton.SyncZeroDayRequestPlayer(server.GetPlayerID(), zeroDay, false, false);
        Hardware hardware = computer.GetHardware();
        hardware.rams.Clear();
        hardware.rams.Add(new Hardware.RAM(PlayerFixture.MachineName, 4096, 1, new Random(), true));
        // A new player's CPU takes about 48 s per decipher or metaxploit scan (`PlayerUtils.GetTiempoCracking`:
        // 30 / speed × 1.65); a faster CPU lets tests that run several finish in time.
        foreach (Hardware.CPU cpu in hardware.cpus)
        {
            cpu.speed = PlayerFixture.CpuSpeed;
        }
        // New computers can receive a power supply insufficient for their disks and CPUs.
        HardwareRepair.Stabilize(computer);
        player.User = PlayerFixture.TestUser;
        computer
            .GetFileSystem()
            .ForceAddFile(VersionsControl.Singleton.UpgradeLibrary("metaxploit.so"), "/lib");
        Database.Singleton.SyncFileSystemDB(computer, onlyFileSystem: true);
        return new Reply.PlayerReady(
            new PlayerReadyReply(
                computer.GetID(),
                player.User,
                computer.GetConfigOS().GetNombreMaquina()
            )
        );
    }
}
