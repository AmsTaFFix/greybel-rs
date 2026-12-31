using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook
{
    public interface ITerminalView
    {
        void AddText(string text, bool replace);

        void ClearScreen();

        void RemoveLines(int count);

        void ReplaceLine(int index, string text);

        void ShowRegion(RegionLayout regionLayout);

        void SetScrollLock(bool lockScroll);

        /// <summary>The terminal ended with its program; no output follows.</summary>
        void Detach();
    }
}
