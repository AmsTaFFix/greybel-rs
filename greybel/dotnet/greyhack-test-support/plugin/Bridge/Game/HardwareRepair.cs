using System.Collections.Generic;
using System.Linq;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

internal static class HardwareRepair
{
    /// <summary>
    /// Below 45 health or with insufficient power, downloads and processes fail randomly and block scripts
    /// indefinitely; saved health degrades across test runs.
    /// </summary>
    public static void RestoreNetwork(Router router)
    {
        NetworkLan lan = router.GetNetworkLan();
        List<Computer> computers = new List<Computer> { router };

        void Collect(NetworkLan.Device device)
        {
            computers.AddRange(
                device.GetLanPcInfos().Select(info => router.GetComputer(info.localIp))
            );

            foreach (NetworkLan.Device child in device.GetDevices())
            {
                Collect(child);
            }
        }

        Collect(lan.routerDevice);

        foreach (Computer computer in computers.Where(computer => computer != null).Distinct())
        {
            Stabilize(computer);
        }
    }

    /// <summary>
    /// Unsaved generated computers are recreated from their seed on every <c>ServerMap.GetRemoteComputer</c> lookup,
    /// so their state must be persisted.
    /// </summary>
    public static void Stabilize(Computer computer)
    {
        Hardware hardware = computer.GetHardware();

        if (hardware == null)
        {
            return;
        }

        foreach (
            Hardware.ItemHardware component in new Hardware.ItemHardware[]
            {
                hardware.hardDisk,
                hardware.gpu,
                hardware.powerSupply,
                hardware.motherBoard,
            }
                .Concat(hardware.cpus)
                .Concat(hardware.rams)
                .Where(component => component != null)
        )
        {
            component.health = 100f;
        }

        while (hardware.powerSupply.GetAvailablePower(hardware) < 1f)
        {
            hardware.powerSupply.power += 50;
        }

        if (computer.isPlayer)
        {
            Database.Singleton.SyncHardwareDB(computer.GetID(), hardware);
        }
        else
        {
            computer.SetAllowSyncDB(true);
            Database.Singleton.SyncFileSystemDB(computer);
        }
    }
}
