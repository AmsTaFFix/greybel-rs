using System;
using System.Collections.Generic;
using System.Linq;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.State;

internal static class NpcSnapshotReader
{
    public static List<NpcSnapshot> ReadNpcs(Router router, NetworkLan lan)
    {
        DateTime now = ClockServer.Singleton.GetDateTime();
        return lan.GetNpcInfos()
            .Values.Select(npc =>
            {
                Activity activity = npc.schedule.GetCurrentActivity(now.DayOfWeek, now.TimeOfDay);
                AlarmConfig alarm = npc.GetAlarmConfig();
                DateTime? lateUntil = (DateTime?)GameField.NpcLateUntil.GetValue(npc);
                return new NpcSnapshot(
                    npc.GetLocalIP(),
                    npc.GetSurname(),
                    npc.GetNombreCompleto(),
                    (byte)npc.GetJobRole(),
                    npc.GetLicensePlate() ?? "",
                    npc.schedule.dayTime,
                    (ulong)npc.schedule.GetActivityTimeStart(Activity.Trabajando).TotalSeconds,
                    (ulong)
                        (
                            npc.schedule.GetActivityTimeStart(Activity.ViajeCasa)
                            - TimeSpan.FromHours(4)
                        ).TotalSeconds,
                    (ulong)npc.schedule.GetTimeWalkToAppliance().TotalSeconds,
                    activity == Activity.ViajeTrabajo || activity == Activity.ViajeCasa,
                    npc.IsDead(),
                    npc.IsForcedLogin() || activity == Activity.Trabajando,
                    npc.IsForcedLogin()
                        ? (ulong?)
                            ((DateTime)GameField.NpcForcedLoginEnd.GetValue(npc) - now).TotalSeconds
                        : null,
                    (byte)alarm.hour,
                    (byte)alarm.minute,
                    alarm.isAlarmModified,
                    alarm.isAlarmDeleted,
                    lateUntil?.GetFechaCompleta(),
                    (byte)npc.GetLateWorkStrikes(),
                    npc.IsFired(),
                    (byte)npc.GetWorkPerformance(),
                    (byte)npc.GetCompanyAlign(),
                    npc.GetDayZeroContact() ?? "",
                    AccountSnapshotReader.ReadNpcMail(router, npc)
                );
            })
            .ToList();
    }

    public static AdminSnapshot ReadAdmin(Router router)
    {
        NpcInfo admin = router.GetNetworkLan().GetAdminNpcInfo();
        if (admin == null)
        {
            return null;
        }

        return new AdminSnapshot(
            (byte)(int)GameField.NpcIntelligence.GetValue(admin),
            (byte)(int)GameField.NpcPcExperience.GetValue(admin),
            (byte)admin.GetWorkPerformance(),
            admin.IsDeadOrFired(),
            router.admin != null,
            admin.GetSurname()
        );
    }

    public static TrafficSnapshot ReadTraffic(
        Router router,
        NetworkLan lan,
        string accidentAt,
        string accidentDriver
    )
    {
        if (router.GetTipoRed() != ServerMap.TipoRed.Comisaria)
        {
            return null;
        }
        // Read the stored field, not GetNpcInfoTrafficCrecentials: some police networks have no camera account, which
        // makes that getter and locate_vehicle fail.
        return new TrafficSnapshot(
            (string)GameField.NetworkTrafficCredentials.GetValue(lan) ?? "",
            router.GetConfigOS().IsOverrideSettingsEnabled(),
            router.GetConfigOS().IsOverrideUsed(),
            accidentAt,
            accidentDriver
        );
    }
}
