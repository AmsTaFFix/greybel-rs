using System;
using System.Collections.Generic;
using System.Linq;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Protocol.Provider;
using HarmonyLib;
using Newtonsoft.Json;
using OS = Util.OS;

namespace GreyHackTestSupport.Plugin.Bridge.Fixtures;

internal sealed class NpcFixture : IFixture
{
    private NpcInfo alarmNpc;
    private Router alarmRouter;
    private Persona alarmPersona;

    public void Reset()
    {
        alarmNpc = null;
        alarmRouter = null;
        alarmPersona = null;
    }

    public Reply PromoteAdmin(PromoteAdminRpc request)
    {
        Router router = GetNetwork(request.PublicIp);
        NpcInfo admin =
            router.GetNetworkLan().GetAdminNpcInfo()
            ?? throw new InvalidOperationException("No administrator at " + request.PublicIp);

        GameField.NpcIntelligence.SetValue(admin, 10);
        GameField.NpcPcExperience.SetValue(admin, 10);
        GameField.NpcWorkPerformance.SetValue(
            admin,
            Enum.GetValues(typeof(NpcInfo.WorkStatus)).Cast<NpcInfo.WorkStatus>().Max()
        );
        Database.Singleton.SyncConfigOS(router);
        return new Reply.Application();
    }

    public Reply FireNpc(FireNpcRpc request)
    {
        Router router = GetNetwork(request.PublicIp);
        string error = router.GetNetworkLan().FireNpc(router, request.User);

        if (!string.IsNullOrEmpty(error))
        {
            throw new InvalidOperationException(error);
        }

        Database.Singleton.SyncConfigOS(router);
        return new Reply.Application();
    }

    /// <summary>
    /// Mail and shell logins read the <c>Persona.npcInfo</c> copy, which the game refreshes only when a player connects
    /// (<c>Computer.NpcActions</c>).
    /// </summary>
    public Reply RefreshAccount(RefreshNpcAccountRpc request)
    {
        Router router = GetNetwork(request.PublicIp);
        NpcInfo npc =
            router.GetNetworkLan().GetNpcInfo(request.User)
            ?? throw new InvalidOperationException("No NPC " + request.User);
        Computer workstation =
            router.GetComputer(npc.GetLocalIP())
            ?? throw new InvalidOperationException("No workstation for " + request.User);
        Persona account =
            workstation.GetPersona(npc.GetSurname(), true)
            ?? throw new InvalidOperationException("No account of " + request.User);

        account.NextCita();
        Database.Singleton.SyncConfigOS(workstation);
        return new Reply.Application();
    }

    internal static NpcInfo EnsureNpc(NetworkLan network, Router router, string localIp = null)
    {
        NpcInfo existingNpc = network
            .GetNpcInfos()
            .Values.FirstOrDefault(npc =>
                !npc.IsDevice() && network.GetLanPcInfo(npc.GetLocalIP()) != null
            );
        if (existingNpc != null)
        {
            return existingNpc;
        }

        LanPcInfo workstation =
            localIp == null
                ? network
                    .GetLanPcInfos()
                    .FirstOrDefault(info => info.typeDevice == NetworkLan.TypeDevice.COMPUTER)
                : network.GetLanPcInfo(localIp);
        if (workstation == null)
        {
            throw new InvalidOperationException(
                "The fixture has no computer workstation for an NPC"
            );
        }

        NpcInfo npc = new NpcInfo(
            "FixtureWalker",
            router.GetDomain(),
            true,
            new Random(0),
            router.GetPublicIP()
        );
        // RentServer creates empty account lists for every workstation before any NPC exists.
        Traverse
            .Create(network)
            .Field("npcUserNames")
            .GetValue<Dictionary<string, List<string>>>()
            .Remove(workstation.GetID());
        Traverse
            .Create(network)
            .Field("userBankIds")
            .GetValue<Dictionary<string, List<string>>>()
            .Remove(workstation.GetID());
        Traverse
            .Create(network)
            .Method(
                "AddNpcUser",
                workstation.GetID(),
                new List<string> { npc.GetSurname() },
                new List<string> { string.Empty },
                new Dictionary<string, NpcInfo> { { npc.GetSurname(), npc } }
            )
            .GetValue();
        GameMethod.NetworkUpdateNpcsLocalIps.Invoke(network, null);
        npc.SetLocalIP(workstation.localIp);

        return npc;
    }

    public Reply WriteZeroDayInfo(ConfigZeroDayInfoRpc request)
    {
        Router router = GetNetwork(request.PublicIp);

        router.GetNetworkLan().ConfigZeroDayInfo();
        Database.Singleton.SyncConfigOS(router);
        return new Reply.Application();
    }

    public Reply SetPhoneAlarm(SetPhoneAlarmRpc request)
    {
        if (request.Hour < 0 || request.Hour > 23 || request.Minute < 0 || request.Minute > 59)
        {
            throw new InvalidOperationException(
                "Error: Incorrect time. A 24-hour format is expected."
            );
        }
        Router router = GetNetwork(request.PublicIp);
        NpcInfo npc = router.GetNetworkLan().GetNpcInfo(request.User);
        alarmNpc = npc;
        alarmRouter = router;
        Computer workstation = router.GetComputer(npc.GetLocalIP());
        alarmPersona = workstation
            ?.GetConfigOS()
            .personas.FirstOrDefault(persona => persona.GetNombreUser(true) == request.User);
        if (alarmPersona == null && router.admin?.GetNombreUser(true) == request.User)
        {
            alarmPersona = router.admin;
        }
        AlarmConfig alarm = npc.GetAlarmConfig();
        alarm.SetAlarmConfig((int)request.Hour, (int)request.Minute, request.DeleteAlarm);
        npc.SetLateToWork();
        Database.Singleton.SyncConfigOS(router);
        return new Reply.Application();
    }

    /// <summary>The game dismisses the NPC on the third lateness count.</summary>
    public void UpdateLateness(DateTime later)
    {
        if (alarmNpc != null)
        {
            alarmNpc.IsLateToWork(later, out bool shouldReset);
            if (shouldReset)
            {
                if (alarmNpc.ResetLateToWork())
                {
                    alarmNpc.SetFired(alarmRouter, alarmRouter.GetNetworkLan());
                }
                Database.Singleton.SyncConfigOS(alarmRouter);
                Computer workstation = alarmRouter.GetComputer(alarmNpc.GetLocalIP());
                Persona account = workstation?.GetPersona(alarmNpc.GetSurname(), true);
                if (account != null)
                {
                    account.npcInfo = alarmNpc;
                    Database.Singleton.SyncConfigOS(workstation);
                }
            }
        }
        if (alarmPersona != null)
        {
            alarmPersona.npcInfo = alarmNpc;
            alarmPersona.NextCita();
        }
    }

    public Reply ForceAdminLogin(ForceAdminLoginRpc request)
    {
        Router router = GetNetwork(request.PublicIp);

        (
            router.admin
            ?? throw new InvalidOperationException("No administrator at " + request.PublicIp)
        ).ForceLogin();
        return new Reply.Application();
    }

    /// <summary>The administrator skips the update when the company's guild turned Admin Restore off.</summary>
    public Reply ReportLibraryUpdate(ReportLibraryUpdateRpc request)
    {
        Router router = GetNetwork(request.PublicIp);
        Persona admin =
            router.admin
            ?? throw new InvalidOperationException("No administrator at " + request.PublicIp);
        string result = (string)
            GameMethod.PersonaUpdateReportedNetworks.Invoke(
                admin,
                new object[] { request.PublicIp, request.Library }
            );

        if (result == TranslationManager.GetText("ING_UPDATE_LIBS_SKIPPED"))
        {
            return new Reply.LibraryReport(new LibraryReportReply(""));
        }
        if (result != TranslationManager.GetText("ING_UPDATE_LIBS_OK"))
        {
            throw new InvalidOperationException(result);
        }

        return new Reply.LibraryReport(
            new LibraryReportReply(
                JsonConvert.SerializeObject(
                    VersionsControl.Singleton.GetLastLibs()[request.Library]
                )
            )
        );
    }

    public Reply HireRentalAdmin(HireRentalAdminRpc request)
    {
        Router router = GetNetwork(request.PublicIp);
        List<ServerMap.TipoRed> kinds = OS.GetListTipoRedComun();
        Random random = new Random(Guid.NewGuid().GetHashCode());
        Router employer = ServerMap.Singleton.SpawnRouter(kinds[random.Next(kinds.Count)]);

        router
            .GetNetworkLan()
            .SetSuperAdminRental(employer.GetNetworkLan().GetRandomNpc(), employer.GetPublicIP());
        Database.Singleton.SyncConfigOS(router);
        return new Reply.Application();
    }

    private static Router GetNetwork(string publicIp) =>
        ServerMap.Singleton.GetRouter(new IP(publicIp), false)
        ?? throw new InvalidOperationException("No network at " + publicIp);
}
