using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Plugin.Bridge.Setup;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Fixtures;

internal sealed class KernelFixture(
    RouterKernel kernels,
    WorldRestore restore,
    NetworkFixture networks
)
{
    public Reply SetRequirement(SetRouterKernelRequirementRpc request)
    {
        string original = kernels.Read(request.LocalIp);
        Library.Vulnerabilidad.Required requirement = (Library.Vulnerabilidad.Required)
            request.Requirement;

        restore.RecordKernel(request.LocalIp);
        networks.InstallFixture(
            new InstallFixtureLibraryRpc(
                0,
                request.LocalIp,
                "kernel_router.so",
                new[]
                {
                    new FixtureWeakness(
                        (byte)Library.Vulnerabilidad.HackResult.RANDOM_FOLDER,
                        new[] { request.Requirement },
                        "",
                        ""
                    ),
                },
                false
            )
        );
        return new Reply.KernelReplacement(new KernelReplacementReply(original));
    }

    public Reply Write(WriteRouterKernelRpc request)
    {
        restore.RecordKernel(request.LocalIp);
        kernels.Write(request.LocalIp, request.Content);
        restore.RemoveRestoredKernel(request.LocalIp, request.Content);
        return new Reply.Application();
    }
}
