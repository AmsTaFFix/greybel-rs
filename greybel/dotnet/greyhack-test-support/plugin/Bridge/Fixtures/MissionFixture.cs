using System;
using System.Collections.Generic;
using System.Linq;
using GreyHackTestSupport.Plugin.Bridge.State;
using GreyHackTestSupport.Protocol.Provider;
using MissionConfig;
using Newtonsoft.Json.Linq;

namespace GreyHackTestSupport.Plugin.Bridge.Fixtures;

internal sealed class MissionFixture(ClockFixture clock)
{
    public Reply ReadMission(MissionRpc request)
    {
        TypeMission type = Enum.Parse<TypeMission>(request.Kind);

        // NetworkLan.ConfigureMissions only gives a zero-day group its mission while the rumor is open.
        if (type == TypeMission.ZERODAY)
        {
            EnsureRumorTime();
        }

        List<string> group = IPGroupManager.GetRandomGroupForMission(
            type.ToString(),
            (int)request.Index
        );
        System.Random random = new System.Random(MissionGen.Singleton.GetMissionSeed(group));
        List<Mission> parts = MissionGen.IsProceduralMission(type)
            ? MissionGen.Singleton.GetProceduralMission(
                random,
                group.Count,
                MissionGen.GetProceduralSource(type)
            )
            : MissionGen.Singleton.GetMission((int)request.Index, type, random);
        List<MissionNetworkSnapshot> networks = [];

        // Retained worlds may contain an earlier run's computers; the game removes rumor networks the same way before
        // regenerating them.
        Database.Singleton.DeleteNetworks(group);

        for (int index = 0; index < parts.Count && index < group.Count; index++)
        {
            Router router = ServerMap.Singleton.GetRouter(new IP(group[index]));
            List<MissionComputerSnapshot> computers = [];

            // GetComputers returns only saved computers; Router.GetComputer generates unsaved ones with their mission
            // files. One router instance per network: an unsaved router is generated again on every GetRouter. Only
            // mission-assigned computers, including the main router: PostGenComputer can give unrelated ones a HackShop
            // catalog from the game's larger random LAN.
            List<Computer> network = [router];

            foreach (LanPcInfo info in router.GetNetworkLan().GetLanPcInfos())
            {
                if (router.GetNetworkLan().GetComputerMission(info.localIp) == null)
                {
                    continue;
                }

                Computer computer = router.GetComputer(info.localIp);

                if (computer != null)
                {
                    network.Add(computer);
                }
            }

            foreach (Computer computer in network)
            {
                List<FileSnapshot> files = [];

                NetworkSnapshotReader.ReadFolder(computer.GetFileSystem().GetCarpetaRaiz(), files);
                computers.Add(new MissionComputerSnapshot(computer.GetLocalIP(), files));
            }

            NetworkLan.Device main = router.GetNetworkLan().routerDevice;

            networks.Add(
                new MissionNetworkSnapshot(
                    group[index],
                    computers,
                    main.firewallRules.Select(rule => new FirewallRuleSnapshot(
                            rule.action.ToString(),
                            NetworkSnapshotReader.ReadRuleField(rule.port),
                            NetworkSnapshotReader.ReadRuleField(rule.sourceAddress),
                            NetworkSnapshotReader.ReadRuleField(rule.destAddress)
                        ))
                        .ToList(),
                    router
                        .GetConfigOS()
                        .puertos.allPorts.Select(port =>
                            NetworkSnapshotReader.ReadTablePort(router, port)
                        )
                        .ToList()
                )
            );
        }

        return new Reply.Mission(
            new MissionReply(
                group,
                ReadParts(parts).ToString(0),
                networks,
                ClockServer.Singleton.GetFechaCompleta()
            )
        );
    }

    private void EnsureRumorTime()
    {
        DateTime now = ClockServer.Singleton.GetDateTime();

        if (ZeroDaySystem.IsRumorTime())
        {
            return;
        }

        DateTime next = new DateTime(now.Year, now.Month, 1).AddMonths(1);

        while (next.Month % 2 != 0)
        {
            next = next.AddMonths(1);
        }

        clock.SetTime(next);
    }

    /// <summary>
    /// The list order decides every seeded draw (<c>WordGenerator.GetNombre</c>, <c>MarkovNameGenerator.NextName</c>).
    /// </summary>
    public Reply ReadWordLists()
    {
        string[] names =
        [
            "male-names",
            "female-names",
            "Surnamesmod",
            "usernames",
            "CorpNames",
            "Passwords",
            "lib_variables",
            "exploitNames",
        ];
        List<WordListSnapshot> lists = [];

        foreach (string name in names)
        {
            UnityEngine.TextAsset asset = (UnityEngine.TextAsset)
                UnityEngine.Resources.Load("TextFiles/Names/" + name);

            lists.Add(new WordListSnapshot(name, asset.text));
        }

        return new Reply.WordLists(new WordListsReply(lists));
    }

    private static JObject ReadParts(List<Mission> parts)
    {
        Mission first = parts[0];

        return new JObject
        {
            ["missionType"] = first.missionType.ToString(),
            ["starterTextId"] = first.starterTextID,
            ["closureNetworkIndex"] = first.closureNetworkIndex,
            ["closureLocalIndex"] = first.closureLocalIndex,
            ["proceduralGlobalNpcIndex"] = first.proceduralGlobalNpcIndex,
            ["proceduralLevel"] = first.proceduralLevel,
            ["npcs"] = new JArray(first.preGenNpcs.Select(ReadNpc)),
            ["parts"] = new JArray(
                parts.Select(part => new JArray(part.computers.Select(ReadComputer)))
            ),
        };
    }

    private static JObject ReadNpc(PreGenNpc npc) =>
        new JObject
        {
            ["name"] = npc.name,
            ["surname"] = npc.surname,
            ["isVictim"] = npc.isVictim,
            ["isGuilty"] = npc.isGuilty,
            ["isForcedPass"] = npc.isForcedPass,
            ["forcedPass"] = npc.forcedPass,
        };

    private static JObject ReadComputer(ComputerMission computer) =>
        new JObject
        {
            ["networkKind"] = computer.isRandomTipoRed ? null : (int)computer.tipoRed,
            ["computerIndexNet"] = computer.computerIndexNet,
            ["cloneNpcPcIdx"] = computer.cloneNpcPcIdx,
            ["archetype"] = computer.proceduralArchetype.HasValue
                ? (int)computer.proceduralArchetype.Value
                : null,
            ["items"] = new JArray(computer.GetMission().Select(ReadItem)),
        };

    private static JObject ReadItem(MissionItem item)
    {
        JObject json = new JObject
        {
            ["type"] = (int)item.typeItem,
            ["id"] = item.ID,
            ["isEvidence"] = item.isEvidence,
            ["tags"] = new JObject(
                item.runtimeTags.OrderBy(tag => tag.Key, System.StringComparer.Ordinal)
                    .Select(tag => new JProperty(tag.Key, tag.Value))
            ),
        };

        switch (item)
        {
            case ChatLogItem chat:
                json["forceNpcReceive"] = chat.forceNpcReceive;
                json["indexNpc"] = chat.indexNpc;
                json["randomPath"] = chat.randomPath;
                json["path"] = chat.path;
                break;
            case MailConversItem mail:
                json["forceNpcReceive"] = mail.forceNpcReceive;
                json["indexNpc"] = mail.indexNpc;
                json["useNetworkNpcSender"] = mail.useNetworkNpcSender;
                json["titleId"] = mail.titleID;
                break;
            case SystemLogItem log:
                json["action"] = (int)log.action;
                json["port"] = log.port;
                json["toComputerIdx"] = log.toComputerIdx;
                json["isReceivingConn"] = log.isReceivingConn;
                break;
            case FileItem file:
                json["rowShuffleSeed"] = file.rowShuffleSeed;
                json["fileName"] = file.fileName;
                json["randomPath"] = file.randomPath;
                json["isPdf"] = file.isPdf;
                json["isBinary"] = file.isBinary;
                json["isScript"] = file.isScript;
                json["allowImport"] = file.allowImport;
                json["isImage"] = file.isImage;
                // `Router.PostGenMission` reads the path with `string.IsNullOrEmpty`; authored lists use null, the
                // procedural builder empty.
                json["path"] = file.path ?? "";
                json["symlinkTarget"] = file.symlinkTarget;
                json["owner"] = file.owner;
                json["permissions"] = file.permissions;
                json["directoryPermissions"] = file.directoryPermissions;
                json["encryptWithOwnerPassword"] = file.encryptWithOwnerPassword;
                json["encryptionPassword"] = file.encryptionPassword;
                json["isWeb"] = file.isWeb;
                json["rawContent"] = file.rawContent;
                json["companions"] = new JArray(
                    file.companionFiles.Select(companion => new JObject
                    {
                        ["fileName"] = companion.fileName,
                        ["content"] = companion.content,
                        ["textId"] = companion.textId,
                        ["permissions"] = companion.permissions,
                        ["encryptionPassword"] = companion.encryptionPassword,
                    })
                );
                break;
            case ServiceItem service:
                json["service"] = (int)service.servicio;
                json["allowDuplicates"] = service.allowDuplicates;
                break;
            case FirewallItem firewall:
                json["action"] = (int)firewall.action;
                json["statusPort"] = (int)firewall.statusPort;
                json["port"] = firewall.port;
                json["statusSourceIp"] = (int)firewall.statusSourceIP;
                json["pcIndexSourceIp"] = firewall.pcIndexSourceIP;
                json["statusDestIp"] = (int)firewall.statusDestIP;
                json["pcIndexDestIp"] = firewall.pcIndexDestIP;
                break;
        }

        return json;
    }
}
