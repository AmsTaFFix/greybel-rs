#nullable enable
using System.Globalization;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Applies <c>ImageOffset</c> as printed command lines are read, before transactions collect their commands: an
    /// offset shifts the <c>Image</c> ids of the next command line, then expires. The Rust crate reads offsets the
    /// same way.
    /// </summary>
    public sealed class ImageOffsetReader
    {
        private uint? next;
        private uint? current;

        /// <summary>Call before the commands of each printed command line, also a line without commands.</summary>
        public void StartBatch()
        {
            current = next;
            next = null;
        }

        /// <summary>
        /// The command to execute, an <c>Image</c> with the line's offset added to its id; null for an
        /// <c>ImageOffset</c>, which the reader stores for the next line.
        /// </summary>
        public Command? Read(Command command)
        {
            switch (command)
            {
                case Command.ImageOffset offset:
                    next = offset.First;
                    return null;
                case Command.Image image when current.HasValue:
                    ulong id = (ulong)image.ImageField + current.Value;
                    if (id > uint.MaxValue)
                    {
                        throw new TerminalCommandException(
                            $"image {image.ImageField.ToString(CultureInfo.InvariantCulture)} with offset {current.Value.ToString(CultureInfo.InvariantCulture)} is past image id 4294967295"
                        );
                    }
                    return new Command.Image(
                        (uint)id,
                        image.Width,
                        image.Height,
                        image.HasPivot,
                        image.Pivot,
                        image.Pixels
                    );
                default:
                    return command;
            }
        }

        public void Clear()
        {
            next = null;
            current = null;
        }
    }
}
