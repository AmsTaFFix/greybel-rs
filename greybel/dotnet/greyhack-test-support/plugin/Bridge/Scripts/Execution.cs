using System.Collections.Generic;
using GreyHackTestSupport.Plugin.Bridge.Connection;
using GreyHackTestSupport.Protocol.Provider;
using GameProtocol = GreyHackMessageHook.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Scripts;

internal sealed class Execution
{
    public Requester Requester;

    public int Pid;

    public int OwnedTerminal = -1;

    public readonly Output Output = new Output();

    public string PairId;
    public bool First;

    public Queue<string> Inputs;

    public bool Pauses;

    public CaptureMirrorRpc Capture;

    public GameProtocol.InputSentClientRpc InputRequest;
}

internal sealed class PairExecution
{
    public Requester Requester;
    public ExecutionResultReply First;
    public ExecutionResultReply Second;
}
