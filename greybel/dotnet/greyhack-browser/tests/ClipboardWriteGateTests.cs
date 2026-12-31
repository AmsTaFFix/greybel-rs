using GreyHackBrowser.Native;

namespace GreyHackBrowser.Tests;

public class ClipboardWriteGateTests
{
    [Fact]
    public void ShouldAcceptOneOperation()
    {
        var gate = new ClipboardWriteGate();
        ulong operation = gate.CreateOperation(10);

        Assert.True(gate.Accept(operation, 10.1));
        Assert.False(gate.Accept(operation, 10.1));
    }

    [Fact]
    public void ShouldRefuseAnotherOperation()
    {
        var gate = new ClipboardWriteGate();

        gate.CreateOperation(10);
        ulong current = gate.CreateOperation(11);

        Assert.False(gate.Accept(current - 1, 11.1));
        Assert.True(gate.Accept(current, 11.1));
    }

    [Fact]
    public void ShouldRefuseZeroAndLateOperations()
    {
        var gate = new ClipboardWriteGate();
        ulong operation = gate.CreateOperation(10);

        Assert.False(gate.Accept(0, 10));
        Assert.False(gate.Accept(operation, 10 + ClipboardWriteGate.OperationTimeoutSeconds + 0.1));
        Assert.False(gate.Accept(operation, 10));
    }
}
