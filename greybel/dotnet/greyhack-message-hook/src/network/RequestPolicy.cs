using System.Collections.Generic;
using System.Linq;
using GreyHackMessageHook.Protocol.Provider;
using Typeport.Duplex;

namespace GreyHackMessageHook
{
    public enum GameMode
    {
        None,
        SinglePlayer,
        Multiplayer,
    }

    public enum RequestRequirement
    {
        AnyMode,
        PlayerClient,
        SinglePlayer,
    }

    /// <summary>
    /// In single-player the game's server runs in the player's process; in multiplayer it doesn't, so requests that
    /// reach server objects are refused there. Builds, imports and the game's own client messages work in both.
    /// </summary>
    public static class RequestPolicy
    {
        public const int InternalBashPid = -10;

        public const string NoGameReason = "Grey Hack has no active game; start a game first.";

        public const string MultiplayerReason =
            "This needs a single-player game: in multiplayer, programs and the player's files are on a server the "
            + "player doesn't control. Building and importing work in multiplayer.";

        public const string UnknownRequestReason = "The message hook doesn't accept this request.";

        private static readonly string[] KeyFields = { "context_id", "session_id" };

        private static readonly Dictionary<MessageType, RequestRequirement> Requirements =
            new Dictionary<MessageType, RequestRequirement>
            {
                [HealthCheckRpc.MessageType] = RequestRequirement.AnyMode,
                [TerminalImageCapabilityRpc.MessageType] = RequestRequirement.AnyMode,
                [ProfileCapabilityRpc.MessageType] = RequestRequirement.AnyMode,
                [TerminalSizeRpc.MessageType] = RequestRequirement.AnyMode,
                [UserLoginServerRpc.MessageType] = RequestRequirement.PlayerClient,
                [PrepareCommandServerRpc.MessageType] = RequestRequirement.PlayerClient,
                [CloseProgramServerRpc.MessageType] = RequestRequirement.PlayerClient,
                [DeploySessionRpc.MessageType] = RequestRequirement.PlayerClient,
                [DeployInputRpc.MessageType] = RequestRequirement.PlayerClient,
                [DisposeDeploySessionRpc.MessageType] = RequestRequirement.PlayerClient,
                [CaptureTerminalRpc.MessageType] = RequestRequirement.SinglePlayer,
                [TerminalFrameConfigRpc.MessageType] = RequestRequirement.SinglePlayer,
                [CreateContextRpc.MessageType] = RequestRequirement.SinglePlayer,
                [ContextRuntimeStateServerRpc.MessageType] = RequestRequirement.SinglePlayer,
                [ContextDebugModeRpc.MessageType] = RequestRequirement.SinglePlayer,
                [ContextStepRpc.MessageType] = RequestRequirement.SinglePlayer,
                [ContextPassBreakpointRpc.MessageType] = RequestRequirement.SinglePlayer,
                [ContextInjectCodeRpc.MessageType] = RequestRequirement.SinglePlayer,
                [ContextSetBreakpointsRpc.MessageType] = RequestRequirement.SinglePlayer,
                [ContextEvaluateRpc.MessageType] = RequestRequirement.SinglePlayer,
                [DisposeContextRpc.MessageType] = RequestRequirement.SinglePlayer,
                [TerminalKeysRpc.MessageType] = RequestRequirement.SinglePlayer,
            };

        public static IReadOnlyCollection<MessageType> GetRequestTypes()
        {
            return Requirements.Keys;
        }

        public static RequestRequirement? FindRequirement(Message message, bool isExtension)
        {
            if (
                message is PrepareCommandServerRpc command
                && command.TerminalPid == InternalBashPid
            )
            {
                return RequestRequirement.SinglePlayer;
            }

            if (
                Requirements.TryGetValue(
                    message.GetMessageType(),
                    out RequestRequirement requirement
                )
            )
            {
                return requirement;
            }

            return isExtension ? (RequestRequirement?)null : RequestRequirement.PlayerClient;
        }

        public static string FindRefusalReason(Message message, bool isExtension, GameMode mode)
        {
            RequestRequirement? requirement = FindRequirement(message, isExtension);

            if (requirement == null)
            {
                return UnknownRequestReason;
            }

            switch (requirement.Value)
            {
                case RequestRequirement.AnyMode:
                    return null;
                case RequestRequirement.PlayerClient:
                    return mode == GameMode.None ? NoGameReason : null;
                default:
                    return mode switch
                    {
                        GameMode.None => NoGameReason,
                        GameMode.Multiplayer => MultiplayerReason,
                        _ => null,
                    };
            }
        }

        public static RequestRefusalRpc CreateRefusal(Message message, string reason)
        {
            MessageType type = message.GetMessageType();
            MessageOperations operations = GreyHack.Binding.GetMessage(type);
            string key =
                Enumerable
                    .Range(0, type.Fields.Count)
                    .Where(index => KeyFields.Contains(type.Fields[index].Name))
                    .Select(index => operations.GetField(message, index))
                    .FirstOrDefault() as string
                ?? "";

            return new RequestRefusalRpc((int)type.Id, key, reason);
        }
    }
}
