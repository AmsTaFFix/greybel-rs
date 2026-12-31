using System.Text.Json;
using System.Text.RegularExpressions;

// StringExtensions.CensorAddress and IP.IsLanIp / IP.IsValidIP of Grey Hack 0.9.7442, verbatim but for the
// streaming-mode flags, which come from the case. Run as the Program.cs of a net10.0 console project; it prints
// censor.json.
static class Game
{
    public static string CensorAddress(string text, bool ip, bool url, bool email, bool bank)
    {
        if (ip)
        {
            foreach (
                Match item in Regex.Matches(text, "(\\d{1,3}\\.\\d{1,3}\\.\\d{1,3}\\.\\d{1,3})")
            )
            {
                if (!IsLanIp(item.Value))
                {
                    text = text.Replace(
                        item.Value,
                        Regex.Replace(
                            item.Value,
                            "(\\d)(\\d{0,2}\\.\\d{1,3}\\.\\d{1,3}\\.\\d{0,2})(\\d)",
                            "$1<mark=#534D4aFf>$2</mark>$3"
                        )
                    );
                }
            }
        }
        if (url)
        {
            text = Regex.Replace(
                text,
                "(ww\\.)([a-zA-Z]+)(\\.(?:co|inf|ne|or))",
                "$1<mark=#431D4aFf>$2</mark>$3"
            );
        }
        if (email)
        {
            text = Regex.Replace(
                text,
                "([a-zA-Z0-9])([a-zA-Z0-9]*)(@)([a-zA-Z]+)(\\.(?:co|inf|ne|or))",
                "$1<mark=#2310AaFf>$2</mark>$3<mark=#2310AaFf>$4</mark>$5"
            );
        }
        if (bank)
        {
            text = Regex.Replace(
                text,
                "(?<=\\W|^)([a-zA-Z0-9]{7,8}-)([a-zA-Z]+)(\\.(?:co|inf|ne|or))",
                "$1<mark=#33683AFf>$2</mark>$3"
            );
        }
        return text;
    }

    public static bool IsLanIp(string address)
    {
        if (!IsValidIP(address))
        {
            return false;
        }
        string[] partesIP = address.Split('.');
        int num = int.Parse(partesIP[0]);
        int num2 = int.Parse(partesIP[1]);
        if (num != 10 && (num != 172 || num2 < 16 || num2 > 31))
        {
            if (num == 192)
            {
                return num2 == 168;
            }
            return false;
        }
        return true;
    }

    public static bool IsValidIP(string dir)
    {
        if (dir == null || dir.Equals("0.0.0.0"))
        {
            return false;
        }
        string[] array = dir.Split('.');
        if (array.Length != 4)
        {
            return false;
        }
        for (int i = 0; i < 4; i++)
        {
            if (
                !int.TryParse(array[i], out var result)
                || result < 0
                || result > 255
                || result.ToString().Length != array[i].Length
            )
            {
                return false;
            }
        }
        return true;
    }
}

static class Program
{
    static void Main()
    {
        string[] texts =
        {
            "connect to 1.2.3.4 now",
            "1.2.3.4 and 11.2.3.45",
            "router 192.168.0.1 and 10.0.0.5 and 172.16.4.4 and 172.32.4.4",
            "999.1.1.1 is no address but 12.34.56.78 is",
            "01.2.3.4 has a leading zero",
            "0.0.0.0",
            "1.2.3.4.5.6.7.8",
            "two 8.8.8.8, 8.8.8.8 and 8.8.4.4",
            "Arabic-Indic \u0661\u0662.\u0663.\u0664.\u0665\u0666",
            "visit www.example.com or ww.site.net, www.Shop.info and www.x.org",
            "mail john.doe@mail.com, a@b.net and Bob42@Inbox.info",
            "bank abcd123-Bank.com or 1234567-mybank.org and xabcdefgh1-bank.com",
            " acct9999-safe.net",
            "plain text without addresses",
            "<b>1.2.3.4</b> in tags",
            "mixed 200.100.50.25 www.corp.net admin@corp.net acct1234-corp.net",
        };
        string[] modes = { "ip", "url", "email", "bank", "ip,url,email,bank" };
        var cases = new List<object>();
        foreach (string mode in modes)
        {
            var set = mode.Split(',');
            foreach (string text in texts)
            {
                cases.Add(
                    new
                    {
                        text,
                        modes = set,
                        censored = Game.CensorAddress(
                            text,
                            set.Contains("ip"),
                            set.Contains("url"),
                            set.Contains("email"),
                            set.Contains("bank")
                        ),
                    }
                );
            }
        }
        Console.WriteLine(
            JsonSerializer.Serialize(
                cases,
                new JsonSerializerOptions
                {
                    WriteIndented = true,
                    Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
                }
            )
        );
    }
}
