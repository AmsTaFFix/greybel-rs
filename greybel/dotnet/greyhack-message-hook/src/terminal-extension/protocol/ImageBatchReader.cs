#nullable enable
using System;
using System.Buffers.Binary;
using System.Collections.Generic;
using System.Globalization;
using Typeport.Typecast.Binary.Errors;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Reads the inflated bytes of compression 1: <c>Image</c> commands in typeport's binary encoding revision 0.
    /// <c>greybel pack</c> 1.0.0 to 1.0.3 wrote them into upload files that players still have in the game, and
    /// typeport 1.0 has no codec for that revision.
    /// </summary>
    internal sealed class ImageBatchReader
    {
        private const byte Continuation = 0x80;
        private const uint ImageVariant = 15;
        private const byte PivotFlag = 1;
        private const int NumberBits = 35;

        private readonly byte[] bytes;
        private int offset;

        public ImageBatchReader(byte[] bytes)
        {
            this.bytes = bytes;
        }

        private int UnreadBytes => bytes.Length - offset;

        /// <summary>Little-endian groups of 7 bits, each byte but the last with its high bit set.</summary>
        public uint ReadU32()
        {
            ulong value = 0;
            for (int shift = 0; shift < NumberBits; shift += 7)
            {
                byte group = ReadByte();
                value |= (ulong)(group & ~Continuation) << shift;
                if ((group & Continuation) == 0)
                {
                    return value <= uint.MaxValue ? (uint)value : throw CreateNumberError();
                }
            }
            throw CreateNumberError();
        }

        public Command.Image ReadImage()
        {
            uint variant = ReadU32();
            if (variant != ImageVariant)
            {
                throw new DecodeException(
                    $"command variant {variant.ToString(CultureInfo.InvariantCulture)} isn't an image"
                );
            }

            byte flags = ReadByte();
            uint image = ReadU32();
            uint width = ReadU32();
            uint height = ReadU32();
            double pivotX = ReadF64();
            double pivotY = ReadF64();
            uint pixelCount = ReadU32();
            var pixels = new List<ushort>((int)Math.Min(pixelCount, (uint)UnreadBytes));
            for (uint index = 0; index < pixelCount; index++)
            {
                uint pixel = ReadU32();
                if (pixel > ushort.MaxValue)
                {
                    throw new DecodeException("a pixel is too large");
                }
                pixels.Add((ushort)pixel);
            }
            return new Command.Image(
                image,
                width,
                height,
                (flags & PivotFlag) != 0,
                new Point(pivotX, pivotY),
                pixels
            );
        }

        public void VerifyEnd()
        {
            if (UnreadBytes > 0)
            {
                throw new DecodeException("trailing input");
            }
        }

        private byte ReadByte()
        {
            return bytes[Skip(1)];
        }

        private double ReadF64()
        {
            return BitConverter.Int64BitsToDouble(
                BinaryPrimitives.ReadInt64LittleEndian(bytes.AsSpan(Skip(sizeof(double))))
            );
        }

        /// <summary>The offset of the skipped bytes.</summary>
        private int Skip(int count)
        {
            if (UnreadBytes < count)
            {
                throw new DecodeException("unexpected end of input");
            }
            int start = offset;
            offset += count;
            return start;
        }

        private static DecodeException CreateNumberError()
        {
            return new DecodeException("a number is too large");
        }
    }
}
