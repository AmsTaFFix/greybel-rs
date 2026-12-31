public class Ventana
{
    protected int PID = -1;

    public virtual int GetPID()
    {
        return PID;
    }
}

public class Chat : Ventana { }

public class Panel
{
    private int chatPID;

    private int count;

    public void Configure(Chat chat, int number)
    {
        chatPID = chat.GetPID();
        count = number;
    }

    public void SendWindowPidField() => Sink.Send(chatPID);

    public void SendNumberField() => Sink.Send(count);
}

public class Finder : Ventana
{
    private Chat chat = new Chat();

    public void SendOwnPid() => Sink.Send(GetPID());

    public void SendOwnPidField() => Sink.Send(PID);

    public void SendOwnPidLocal()
    {
        int pid = GetPID();
        Sink.Send(pid);
    }

    public void SendOtherWindowPid() => Sink.Send(chat.GetPID());

    public void SendNumber() => Sink.Send(3);

    public void CallSenders()
    {
        SendPidParameter(GetPID());
        SendPidParameter(chat.GetPID());
        SendNumberParameter(GetPID());
        SendNumberParameter(7);
        Sink.Register(SendCallbackPid);
        SendCallbackPid(GetPID());
    }

    private void SendPidParameter(int pid) => Sink.Send(pid);

    private void SendNumberParameter(int pid) => Sink.Send(pid);

    private void SendCallbackPid(int pid) => Sink.Send(pid);
}

public static class Sink
{
    public static void Send(int value) { }

    public static void Register(System.Action<int> callback) { }
}
