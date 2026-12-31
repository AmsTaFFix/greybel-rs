#nullable disable

using System.Collections.Generic;
using System.Text.RegularExpressions;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>
    /// A command is authorized only for a <c>.btn.btn-primary</c> element in the plugin-loaded HTML of a page
    /// with game button listeners, during a trusted left mouse press. Page scripts cannot authorize a press.
    /// </summary>
    internal sealed class ButtonPressGate
    {
        public const double PressTimeoutSeconds = 0.5;

        /// <summary>Captures built-in functions before page scripts can replace them.</summary>
        public const string Bootstrap =
            @"(function (send) {
    'use strict';
    var call = Function.prototype.call;
    var uncurry = function (method) { return call.bind(method); };
    var getter = function (type, name) {
        return uncurry(Object.getOwnPropertyDescriptor(type.prototype, name).get);
    };
    var addListener = uncurry(EventTarget.prototype.addEventListener);
    var targetOf = getter(Event, 'target');
    var idOf = getter(Element, 'id');
    var closest = uncurry(Element.prototype.closest);

    addListener(window, 'mousedown', function (event) {
        if (event.isTrusted !== true)
            return;

        var button = null;

        try {
            button = closest(targetOf(event), '.btn.btn-primary');
        } catch (error) {
            return;
        }

        if (button !== null)
            send('button', idOf(button));
    }, true);
})";

        private static readonly Regex StartTag = new Regex(
            @"<[a-zA-Z][^\s/>]*([^>]*)>",
            RegexOptions.Compiled
        );
        private static readonly Regex Attribute = new Regex(
            @"([^\s=/>""']+)(?:\s*=\s*(?:""([^""]*)""|'([^']*)'|([^\s>]+)))?",
            RegexOptions.Compiled
        );

        private readonly HashSet<string> ids = new HashSet<string>();
        private double? pressTime;

        public IReadOnlyCollection<string> Ids => ids;

        public void Load(string html, bool hasListeners)
        {
            ids.Clear();
            pressTime = null;

            if (hasListeners)
                ids.UnionWith(FindButtonIds(html));
        }

        public void RecordPress(double time) => pressTime = time;

        public bool Accept(string id, bool isTrusted, double time)
        {
            bool hasRecentPress =
                pressTime.HasValue && time - pressTime.Value <= PressTimeoutSeconds;

            if (!isTrusted || !hasRecentPress || !ids.Contains(id))
                return false;

            pressTime = null;
            return true;
        }

        public static IEnumerable<string> FindButtonIds(string html)
        {
            foreach (Match tag in StartTag.Matches(html))
            {
                string id = null;
                string classes = null;

                foreach (Match attribute in Attribute.Matches(tag.Groups[1].Value))
                {
                    string name = attribute.Groups[1].Value.ToLowerInvariant();
                    string value =
                        attribute.Groups[2].Success ? attribute.Groups[2].Value
                        : attribute.Groups[3].Success ? attribute.Groups[3].Value
                        : attribute.Groups[4].Value;

                    // HTML takes an attribute's first occurrence.
                    if (name == "id" && id == null)
                        id = value;
                    else if (name == "class" && classes == null)
                        classes = value;
                }

                if (classes != null && HasButtonClasses(classes) && !string.IsNullOrEmpty(id))
                    yield return id;
            }
        }

        private static bool HasButtonClasses(string classes)
        {
            bool isButton = false;
            bool isPrimary = false;

            foreach (string name in classes.Split(new[] { ' ', '\t', '\n', '\r', '\f' }))
            {
                isButton |= name == "btn";
                isPrimary |= name == "btn-primary";
            }

            return isButton && isPrimary;
        }
    }
}
