using GreyHackBrowser.Native;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

namespace GreyHackBrowser.GameBrowser
{
    internal class GameBrowserInput
        : MonoBehaviour,
            IPointerDownHandler,
            IPointerUpHandler,
            IPointerMoveHandler,
            IDragHandler,
            ISelectHandler,
            IDeselectHandler
    {
        private const float ScrollPixelsPerUnit = 400f;

        private GameBrowserView view;
        private RectTransform rectangle;
        private Camera canvasCamera;
        private bool isDragActive;
        private bool hasFocus;

        public void Initialize(GameBrowserView browserView)
        {
            view = browserView;
            rectangle = GetComponent<RectTransform>();

            var canvas = GetComponentInParent<Canvas>();

            canvasCamera =
                canvas == null || canvas.renderMode == RenderMode.ScreenSpaceOverlay
                    ? null
                    : canvas.worldCamera;

            var graphic = GetComponent<Graphic>();

            if (graphic != null)
                graphic.raycastTarget = true;
        }

        public void OnPointerDown(PointerEventData eventData)
        {
            if (view == null)
                return;

            view.SetFocus(true);
            hasFocus = true;
            EventSystem.current.SetSelectedGameObject(gameObject);
            view.FireMouse(
                ToPagePosition(eventData),
                BrowserMouseAction.Press,
                ToButton(eventData.button)
            );
            isDragActive = true;
        }

        public void OnPointerUp(PointerEventData eventData)
        {
            if (view == null)
                return;

            view.FireMouse(
                ToPagePosition(eventData),
                BrowserMouseAction.Release,
                ToButton(eventData.button)
            );
            isDragActive = false;
        }

        public void OnPointerMove(PointerEventData eventData)
        {
            if (view == null || isDragActive)
                return;

            view.FireMouse(
                ToPagePosition(eventData),
                BrowserMouseAction.Move,
                BrowserMouseButton.None
            );
        }

        public void OnDrag(PointerEventData eventData)
        {
            view?.FireMouse(
                ToPagePosition(eventData),
                BrowserMouseAction.Move,
                BrowserMouseButton.Left
            );
        }

        public void OnSelect(BaseEventData eventData)
        {
            hasFocus = true;
            view?.SetFocus(true);
        }

        public void OnDeselect(BaseEventData eventData)
        {
            hasFocus = false;
            view?.SetFocus(false);
        }

        private void Update()
        {
            if (view == null || view.IsDisposalComplete)
                return;

            float scroll = Input.GetAxis("Mouse ScrollWheel");

            if (
                !Mathf.Approximately(scroll, 0f)
                && RectTransformUtility.RectangleContainsScreenPoint(
                    rectangle,
                    Input.mousePosition,
                    canvasCamera
                )
            )
            {
                view.Scroll(0, Mathf.RoundToInt(scroll * ScrollPixelsPerUnit));
            }
        }

        private void OnGUI()
        {
            if (view == null || !hasFocus)
                return;

            var keyEvent = Event.current;

            if (keyEvent.type != EventType.KeyDown && keyEvent.type != EventType.KeyUp)
                return;

            view.FireKey(keyEvent);

            keyEvent.Use();
        }

        private void OnDestroy()
        {
            view = null;
        }

        private Vector2 ToPagePosition(PointerEventData eventData)
        {
            RectTransformUtility.ScreenPointToLocalPointInRectangle(
                rectangle,
                eventData.position,
                eventData.pressEventCamera,
                out Vector2 localPoint
            );

            var size = rectangle.rect;

            return new Vector2(localPoint.x + size.width / 2, size.height / 2 - localPoint.y);
        }

        private static BrowserMouseButton ToButton(PointerEventData.InputButton button) =>
            button switch
            {
                PointerEventData.InputButton.Left => BrowserMouseButton.Left,
                PointerEventData.InputButton.Right => BrowserMouseButton.Right,
                PointerEventData.InputButton.Middle => BrowserMouseButton.Middle,
                _ => BrowserMouseButton.None,
            };
    }
}
