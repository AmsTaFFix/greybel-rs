using UnityEngine;

namespace GreyHackMessageHook.TerminalExtension
{
    public interface ITerminalDisplay
    {
        void AddText(string text, bool replace);

        void RemoveLines(int count);

        void ReplaceLine(int index, string text);

        void ClearLines();

        void SetScrollLock(bool lockScroll);

        void ShowRegion(RegionLayout regionLayout, bool hasNewFrame);

        Vector2Int GetSize();

        Vector2Int GetTextSize();

        void Resize(int width, int height);

        void SetMaximization(bool maximize);

        bool IsMaximizeAnimating();

        void Move(int x, int y);

        void SetTitle(string text);

        /// <summary>Removes what the terminal extension added; the terminal itself stays.</summary>
        void Release();
    }
}
