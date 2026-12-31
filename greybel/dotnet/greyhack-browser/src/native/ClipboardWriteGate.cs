namespace GreyHackBrowser.Native
{
    /// <summary>Authorizes one clipboard write for each Copy or Cut shortcut dispatched to a view.</summary>
    internal sealed class ClipboardWriteGate
    {
        public const double OperationTimeoutSeconds = 0.5;

        private ulong nextOperation;
        private ulong operation;
        private double operationTime;

        public ulong CreateOperation(double time)
        {
            operation = ++nextOperation;
            operationTime = time;
            return operation;
        }

        public bool Accept(ulong candidate, double time)
        {
            if (candidate == 0 || candidate != operation)
                return false;

            operation = 0;
            double age = time - operationTime;
            return age >= 0 && age <= OperationTimeoutSeconds;
        }
    }
}
