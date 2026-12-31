using System;
using System.Collections.Generic;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

internal sealed class RouterKernel(Player player)
{
    public const string KernelPath = "/lib/kernel_router.so";

    public string Read(string localIp)
    {
        Router router = player.GetRouterInstances(localIp)[0];

        return (
            router.GetFileSystem().GetArchivo(KernelPath)
            ?? throw new InvalidOperationException("Kernel not found: " + router.GetLocalIP())
        ).GetContenido();
    }

    public void Write(string localIp, string content)
    {
        string hash = Computer.Md5Sum(content);

        foreach (Router router in player.GetRouterInstances(localIp))
        {
            router.SetAllowSyncDB(true);
            // Replacing both the serialized file ID and cached content makes Database.RestoreRouter return this kernel
            // to later net_use calls.
            router
                .GetFileSystem()
                .ForceAddFile(
                    new FileSystem.Archivo(
                        "kernel_router.so",
                        content,
                        "root",
                        FileSystem.Fichero.TypeFile.Library,
                        saveToDB: true,
                        isDefaultContent: true
                    ),
                    "/lib"
                );
            Database.Singleton.SyncFileSystemDB(router, onlyFileSystem: true);
            if (router.routerNodo != null)
            {
                (
                    (Dictionary<string, string>)
                        GameField.RouterLibraryVersions.GetValue(
                            router.routerNodo.helperLibVersions
                        )
                )["kernel_router.so"] = hash;
                Database.Singleton.SyncServerMap(router.routerNodo);
            }
        }
    }
}
