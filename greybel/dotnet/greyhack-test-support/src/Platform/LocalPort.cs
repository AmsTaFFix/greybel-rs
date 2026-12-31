using System.Net;
using System.Net.Sockets;

namespace GreyHackTestSupport.Platform;

internal static class LocalPort
{
    public static int Resolve(int port) => port == 0 ? GetAvailable() : port;

    public static bool Listens(int port)
    {
        try
        {
            using var client = new TcpClient();
            client.Connect(IPAddress.Loopback, port);
            return true;
        }
        catch (SocketException)
        {
            return false;
        }
    }

    private static int GetAvailable()
    {
        var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        int port = ((IPEndPoint)listener.LocalEndpoint).Port;
        listener.Stop();
        return port;
    }
}
