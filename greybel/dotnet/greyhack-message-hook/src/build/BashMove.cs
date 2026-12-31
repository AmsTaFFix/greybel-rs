using System;
using System.Threading.Tasks;

namespace GreyHackMessageHook
{
    /// <summary>Restores /bin/bash after every outcome, including a failed move away.</summary>
    public sealed class BashMove
    {
        public const string Folder = "/bin";
        public const string Name = "bash";

        private readonly Func<string, string, string, Task> moveFile;
        private readonly Action<string> reportFailure;

        public BashMove(Func<string, string, string, Task> moveFile, Action<string> reportFailure)
        {
            this.moveFile = moveFile;
            this.reportFailure = reportFailure;
        }

        public async Task<T> Run<T>(string temporaryName, Func<Task<T>> step)
        {
            T result;
            try
            {
                await moveFile(Folder + "/" + Name, Folder, temporaryName);
                result = await step();
            }
            catch (Exception)
            {
                try
                {
                    await Restore(temporaryName);
                }
                catch (Exception failure)
                {
                    reportFailure(failure.Message);
                }
                throw;
            }

            await Restore(temporaryName);
            return result;
        }

        private async Task Restore(string temporaryName)
        {
            string path = Folder + "/" + temporaryName;
            try
            {
                await moveFile(path, Folder, Name);
            }
            catch (Exception error)
            {
                throw new Exception(
                    $"can't move {path} back to {Folder}/{Name}: {error.Message}",
                    error
                );
            }
        }
    }
}
