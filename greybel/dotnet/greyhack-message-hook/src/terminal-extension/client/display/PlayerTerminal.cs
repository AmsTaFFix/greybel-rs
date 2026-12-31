using System;
using GreyHackMessageHook.Game;
using HarmonyLib;
using NetworkMessages;
using TerminalPoolSystem;
using TMPro;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.UI;
using TerminalList = Com.TheFallenGames.OSA.Core.OSA<
    Com.TheFallenGames.OSA.CustomParams.BaseParamsWithPrefab,
    TerminalPoolSystem.TerminalListItemViewsHolder
>;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Uses the game's print pipeline; non-print commands require a window.</summary>
    public sealed class PlayerTerminal : ITerminalDisplay
    {
        /// <summary>Apply the new list size before scrolling so the newest line remains visible above the bottom padding.</summary>
        private static readonly Action<TerminalList> ApplyListSize = AccessTools.MethodDelegate<
            Action<TerminalList>
        >(AccessTools.Method(typeof(TerminalList), "MyUpdate"));

        private readonly int pid;
        private readonly PlayerClient playerClient;
        private readonly Terminal terminal;
        private readonly TerminalListAdapter adapter;
        private readonly uDialog dialog;
        private readonly TerminalLineTable lines;
        private readonly Action close;
        private RegionOverlay overlay;
        private RegionBar regionBar;
        private RegionLayout region = RegionLayout.Empty;
        private bool hasScrollLock;
        private bool isRegionCollapsed;
        private bool hasFrameUpdate;
        private bool? maximizeRequest;

        public PlayerTerminal(int pid, PlayerClient playerClient, Terminal terminal, Action close)
        {
            this.pid = pid;
            this.playerClient = playerClient;
            this.terminal = terminal;
            this.close = close;
            adapter =
                terminal == null ? null : terminal.GetComponentInChildren<TerminalListAdapter>();
            dialog = terminal == null ? null : terminal.GetComponentInParent<uDialog>();
            lines = adapter == null ? null : new TerminalLineTable(adapter);
        }

        public void AddText(string text, bool replace)
        {
            if (adapter == null)
            {
                Print(text, replace);
                return;
            }
            int previous = adapter.Data.Count;
            double position = adapter.GetNormalizedPosition();
            Print(text, replace);
            lines.Add(text, replace, previous);
            RestoreScroll(position);
        }

        public void RemoveLines(int count)
        {
            if (adapter == null)
            {
                return;
            }
            double position = adapter.GetNormalizedPosition();
            lines.Remove(count);
            PlaceCaret();
            RestoreScroll(position);
        }

        public void ReplaceLine(int index, string text)
        {
            if (adapter == null)
            {
                return;
            }
            double position = adapter.GetNormalizedPosition();
            lines.Replace(index, text);
            PlaceCaret();
            RestoreScroll(position);
        }

        public void ClearLines()
        {
            lines?.Clear();
        }

        public void SetScrollLock(bool lockScroll)
        {
            hasScrollLock = lockScroll;
        }

        public void ShowRegion(RegionLayout regionLayout, bool hasNewFrame)
        {
            region = regionLayout;
            if (adapter != null && overlay == null && !regionLayout.IsEmpty())
            {
                TMP_Text text = FindTextSource();
                TMP_FontAsset font = text != null ? text.font : TMP_Settings.defaultFontAsset;
                overlay = RegionOverlay.Create(adapter.transform.parent, font, close, PlaceRegion);
                regionBar = new RegionBar(adapter.transform.parent, ToggleRegion);
            }
            if (hasNewFrame && isRegionCollapsed && !regionLayout.IsEmpty())
            {
                hasFrameUpdate = true;
            }
            if (regionLayout.IsEmpty())
            {
                hasFrameUpdate = false;
            }
            PlaceRegion();
        }

        /// <summary>Include inactive pooled items and the input line because a new terminal has no active line item.</summary>
        private TMP_Text FindTextSource()
        {
            TMP_Text text = adapter.GetComponentInChildren<TMP_Text>(true);
            if (text == null && terminal != null)
            {
                text = terminal.GetComponentInChildren<TMP_Text>(true);
            }
            return text;
        }

        public Vector2Int GetSize()
        {
            if (adapter == null)
            {
                return Vector2Int.zero;
            }
            return Vector2Int.RoundToInt(((RectTransform)adapter.transform.parent).rect.size);
        }

        public Vector2Int GetTextSize()
        {
            if (adapter == null)
            {
                return Vector2Int.zero;
            }
            var content = (RectTransform)adapter.transform.parent;
            return Vector2Int.RoundToInt(
                new Vector2(content.rect.width, region.GetTextHeightPixels(content.rect.height))
            );
        }

        public void Resize(int width, int height)
        {
            if (adapter == null || dialog == null)
            {
                return;
            }
            RectTransform root = dialog.RectTransform;
            Vector2 frame = root.sizeDelta - ((RectTransform)adapter.transform.parent).rect.size;
            Vector2 desktop = GetDesktopSize(root);
            root.sizeDelta = new Vector2(
                Mathf.Clamp(width + frame.x, 1f, desktop.x),
                Mathf.Clamp(height + frame.y, 1f, desktop.y)
            );
            LayoutRebuilder.ForceRebuildLayoutImmediate(root);
            Canvas.ForceUpdateCanvases();
            LayoutRebuilder.ForceRebuildLayoutImmediate(root);
            WindowPlacementManager.OnWindowGeometryChanged(dialog);
            PlaceRegion();
        }

        public void SetMaximization(bool maximize)
        {
            if (dialog == null)
            {
                return;
            }
            bool current =
                RelevantGameMemberTable.DialogMaximizeState != null
                && (bool)RelevantGameMemberTable.DialogMaximizeState.GetValue(dialog);
            if (current != maximize)
            {
                maximizeRequest = maximize;
                dialog.Maximize();
                PlaceRegion();
            }
        }

        public bool IsMaximizeAnimating()
        {
            if (
                !maximizeRequest.HasValue
                || dialog == null
                || RelevantGameMemberTable.DialogMaximizeState == null
            )
            {
                return false;
            }
            bool current = (bool)RelevantGameMemberTable.DialogMaximizeState.GetValue(dialog);
            if (current != maximizeRequest.Value)
            {
                return true;
            }
            maximizeRequest = null;
            return false;
        }

        public void Move(int x, int y)
        {
            if (dialog == null)
            {
                return;
            }
            RectTransform root = dialog.RectTransform;
            float top = GetDesktopSize(root).y;
            root.localPosition = new Vector3(
                x + root.pivot.x * root.rect.width,
                top - y - (1f - root.pivot.y) * root.rect.height,
                root.localPosition.z
            );
            WindowPlacementManager.OnWindowGeometryChanged(dialog);
        }

        public void SetTitle(string text)
        {
            terminal?.SetWindowTitleText(text);
        }

        public void Release()
        {
            lines?.Clear();
            region = RegionLayout.Empty;
            PlaceRegion();
            RegionOverlay removal = overlay;
            overlay = null;
            removal?.Dispose();
            regionBar?.Dispose();
            regionBar = null;
        }

        private void Print(string text, bool replace)
        {
            GamePrint.Show(playerClient, StringCompressor.Zip(text), replace, pid);
        }

        private void PlaceRegion()
        {
            if (adapter == null)
            {
                return;
            }
            var text = (RectTransform)adapter.transform;
            float windowHeight = ((RectTransform)text.parent).rect.height;
            float height = region.GetRegionHeightPixels(windowHeight);
            float inset =
                region.IsEmpty() ? 0f
                : isRegionCollapsed ? RegionLayout.BarHeightPixels
                : region.GetTextInsetPixels(windowHeight);
            Vector2 offsetMin =
                region.Dock == DockSide.Bottom ? new Vector2(0f, inset) : Vector2.zero;
            Vector2 offsetMax =
                region.Dock == DockSide.Top ? new Vector2(0f, -inset) : Vector2.zero;
            overlay?.Show(region, height);
            if (overlay != null)
            {
                overlay.gameObject.SetActive(!isRegionCollapsed);
            }
            regionBar?.Show(region, height, isRegionCollapsed, hasFrameUpdate);
            if (text.offsetMin == offsetMin && text.offsetMax == offsetMax)
            {
                return;
            }
            text.offsetMin = offsetMin;
            text.offsetMax = offsetMax;
            Canvas.ForceUpdateCanvases();
            ApplyListSize(adapter);
            if (!hasScrollLock && adapter.Data.Count > 0)
            {
                adapter.SetNormalizedPosition(0);
            }
        }

        private void ToggleRegion()
        {
            isRegionCollapsed = !isRegionCollapsed;
            if (!isRegionCollapsed)
            {
                hasFrameUpdate = false;
            }
            PlaceRegion();
        }

        /// <summary>
        /// The list blinks its caret into the last line at the character a print left it after
        /// (<c>TerminalListAdapter.Update</c>), which is inside another line's text, and its markup, once lines are
        /// edited; the caret goes to the new last line's end, as after a print.
        /// </summary>
        private void PlaceCaret()
        {
            if (adapter.Data.Count > 0)
            {
                adapter.CursorToEnd();
            }
        }

        private void RestoreScroll(double position)
        {
            if (hasScrollLock)
            {
                adapter.SetNormalizedPosition(position);
            }
        }

        private static Vector2 GetDesktopSize(RectTransform root)
        {
            return root.parent is RectTransform desktop
                ? desktop.rect.size
                : new Vector2(Screen.width, Screen.height);
        }
    }
}
