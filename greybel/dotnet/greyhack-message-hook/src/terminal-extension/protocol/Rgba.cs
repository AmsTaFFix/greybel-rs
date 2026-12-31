using System.Runtime.InteropServices;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>A color in the byte order of <c>TextureFormat.RGBA32</c>, so pixel arrays upload unchanged.</summary>
    [StructLayout(LayoutKind.Sequential)]
    public readonly struct Rgba
    {
        public readonly byte R;
        public readonly byte G;
        public readonly byte B;
        public readonly byte A;

        public Rgba(byte r, byte g, byte b, byte a)
        {
            R = r;
            G = g;
            B = b;
            A = a;
        }

        public static Rgba FromRgba(uint color)
        {
            return new Rgba(
                (byte)(color >> 24),
                (byte)(color >> 16),
                (byte)(color >> 8),
                (byte)color
            );
        }

        public static bool TryParseHex(string text, int start, int length, out Rgba color)
        {
            color = default;
            if (length != 6 && length != 8)
            {
                return false;
            }
            var channels = new byte[] { 0, 0, 0, byte.MaxValue };
            for (int index = 0; index < length / 2; index++)
            {
                int high = ReadHexDigit(text[start + index * 2]);
                int low = ReadHexDigit(text[start + index * 2 + 1]);
                if (high < 0 || low < 0)
                {
                    return false;
                }
                channels[index] = (byte)(high * 16 + low);
            }
            color = new Rgba(channels[0], channels[1], channels[2], channels[3]);
            return true;
        }

        public Rgba BlendOver(Rgba below)
        {
            int alpha = A;
            int belowAlpha = below.A * (255 - alpha) / 255;
            int resultAlpha = alpha + belowAlpha;
            if (resultAlpha == 0)
            {
                return default;
            }
            return new Rgba(
                Mix(R, below.R, alpha, belowAlpha, resultAlpha),
                Mix(G, below.G, alpha, belowAlpha, resultAlpha),
                Mix(B, below.B, alpha, belowAlpha, resultAlpha),
                (byte)resultAlpha
            );
        }

        public Rgba Darken(int shade)
        {
            if (shade == byte.MaxValue)
            {
                return this;
            }
            return new Rgba(Scale(R, shade), Scale(G, shade), Scale(B, shade), A);
        }

        private static int ReadHexDigit(char digit)
        {
            if (digit >= '0' && digit <= '9')
            {
                return digit - '0';
            }
            if (digit >= 'a' && digit <= 'f')
            {
                return digit - 'a' + 10;
            }
            if (digit >= 'A' && digit <= 'F')
            {
                return digit - 'A' + 10;
            }
            return -1;
        }

        private static byte Mix(byte top, byte bottom, int alpha, int belowAlpha, int resultAlpha)
        {
            return (byte)((top * alpha + bottom * belowAlpha) / resultAlpha);
        }

        private static byte Scale(byte channel, int shade)
        {
            return (byte)((channel * shade + 127) / 255);
        }
    }
}
