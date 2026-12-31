using System;
using System.Collections.Generic;
using System.Linq;

namespace GreyHackMessageHook
{
    /// <summary>Unity's main thread only.</summary>
    public static class HookDesktop
    {
        private static readonly Dictionary<string, RunMonitor> Monitors =
            new Dictionary<string, RunMonitor>();
        private static TrayIcon tray;
        private static TrayPanel panel;

        public static void ShowTray(IconBarChat chat)
        {
            if (tray != null)
            {
                HookStyle.Destroy(tray.gameObject);
            }
            tray = TrayIcon.Create(chat);
        }

        public static TrayIcon GetTray()
        {
            return tray;
        }

        /// <summary>The ongoing runs and deploys, queued deploys included.</summary>
        public static int GetActivityCount()
        {
            return ContextRegistry.GetCount() + DeployRegistry.GetCount();
        }

        public static List<TrayJob> GetJobs()
        {
            List<RunSummary> runs = ContextRegistry
                .GetContexts()
                .OrderBy(process => process.ContextId, StringComparer.Ordinal)
                .Select(process => new RunSummary(
                    process.ContextId,
                    process.ProgramName,
                    RunStateLine.Create(
                        process.GetPhase(),
                        process.PauseLine,
                        process.GetDuration()
                    )
                ))
                .ToList();
            List<DeploySummary> deploys = DeployRegistry
                .GetSessions()
                .Select(session => new DeploySummary(
                    session.GetId(),
                    session.GetTitle(),
                    session.DescribeProgress(),
                    session.GetFraction()
                ))
                .ToList();
            return TrayJob.Create(runs, deploys);
        }

        public static TrayPanel GetPanel()
        {
            return panel != null && panel.IsOpen() ? panel : null;
        }

        public static void TogglePanel()
        {
            if (tray == null)
            {
                return;
            }
            if (GetPanel() != null)
            {
                panel.Close();
                panel = null;
                return;
            }
            panel = TrayPanel.Create(tray.GetRect());
            // As NetworksUI.OnShowNetworks, so that the panel shows above the windows.
            NetworksUI networks = NetworksUI.Singleton;
            if (networks != null && networks.barraSupDesktop != null)
            {
                networks.barraSupDesktop.SetAsLastSibling();
            }
        }

        public static void OpenJob(TrayJobKind kind, string id)
        {
            switch (kind)
            {
                case TrayJobKind.Run:
                    OpenRunMonitor(id);
                    break;
                case TrayJobKind.Deploy:
                    DeployRegistry.Find(id)?.FocusInstaller();
                    break;
            }
        }

        public static void OpenRunMonitor(string contextId)
        {
            if (Monitors.TryGetValue(contextId, out RunMonitor monitor) && monitor.IsOpen())
            {
                monitor.Focus();
                return;
            }
            ContextRegistry.ContextProcess process = ContextRegistry.GetContext(contextId);
            if (process?.Terminal == null)
            {
                return;
            }
            foreach (
                string id in Monitors
                    .Where(item => !item.Value.IsOpen())
                    .Select(item => item.Key)
                    .ToList()
            )
            {
                Monitors.Remove(id);
            }
            Monitors[contextId] = new RunMonitor(process);
        }
    }
}
