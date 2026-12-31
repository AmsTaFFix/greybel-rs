using NetworkMessages;

namespace GreyHackMessageHook
{
    public static class GamePrint
    {
        /// <summary>On Unity's main thread.</summary>
        public static void Show(PlayerClient playerClient, byte[] zipOutput, bool replace, int pid)
        {
            var message = new MessageClient(IdClient.PrintSentClientRpc, zipOutput, replace, pid);
            RelevantGameMemberTable.PlayerClientProcessReceivedData.Invoke(
                playerClient,
                new object[] { message }
            );
        }
    }
}
