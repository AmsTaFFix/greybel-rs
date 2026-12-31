using System;
using UnityEngine;
using Object = UnityEngine.Object;

namespace GreyHackTestSupport.Plugin.Bridge.Windows;

/// <summary>
/// Screen-overlay canvases have no camera and batch-mode games have no screen, so render through a camera into a
/// texture. Match the texture and canvas scales to preserve layout.
/// </summary>
internal sealed class CanvasRender : IDisposable
{
    /// <summary>
    /// Far from the world's objects, so the camera sees only the canvas; a world unit is a pixel there, so float
    /// precision places the canvas's vertices on their pixels.
    /// </summary>
    private static readonly Vector3 CameraPosition = new Vector3(-100000f, -100000f, -100000f);

    private const float PlaneDistance = 10f;

    private readonly Canvas canvas;
    private readonly RenderMode renderMode;
    private readonly Camera worldCamera;
    private readonly float planeDistance;
    private readonly float scaleFactor;
    private readonly GameObject owner;
    private readonly Camera camera;
    private readonly RenderTexture target;

    public CanvasRender(Canvas canvas)
    {
        this.canvas = canvas;
        renderMode = canvas.renderMode;
        worldCamera = canvas.worldCamera;
        planeDistance = canvas.planeDistance;
        scaleFactor = canvas.scaleFactor;
        Vector2 size = canvas.pixelRect.size / scaleFactor;
        target = new RenderTexture(
            Mathf.RoundToInt(size.x),
            Mathf.RoundToInt(size.y),
            24,
            RenderTextureFormat.ARGB32
        );
        target.Create();
        owner = new GameObject("GreybelTestCamera", typeof(Camera));
        owner.transform.position = CameraPosition;
        camera = owner.GetComponent<Camera>();
        camera.enabled = false;
        camera.orthographic = true;
        camera.orthographicSize = target.height / 2f;
        camera.clearFlags = CameraClearFlags.SolidColor;
        camera.backgroundColor = Color.black;
        camera.cullingMask = 1 << canvas.gameObject.layer;
        camera.nearClipPlane = 0.1f;
        camera.farClipPlane = PlaneDistance * 2f;
        camera.targetTexture = target;
        canvas.renderMode = RenderMode.ScreenSpaceCamera;
        canvas.worldCamera = camera;
        canvas.planeDistance = PlaneDistance;
        canvas.scaleFactor = 1f;
        Canvas.ForceUpdateCanvases();
        camera.Render();
        Canvas.ForceUpdateCanvases();
        camera.Render();
    }

    public int ScreenHeight => target.height;

    /// <summary>
    /// Unity screen space starts at the bottom left. Round sizes independently because windows can sit at half pixels.
    /// </summary>
    public RectInt GetScreenArea(RectTransform rect)
    {
        Vector3[] corners = new Vector3[4];
        rect.GetWorldCorners(corners);
        Vector2 bottomLeft = RectTransformUtility.WorldToScreenPoint(camera, corners[0]);
        Vector2 size = RectTransformUtility.WorldToScreenPoint(camera, corners[2]) - bottomLeft;
        int left = Mathf.Clamp(Mathf.RoundToInt(bottomLeft.x), 0, target.width);
        int bottom = Mathf.Clamp(Mathf.RoundToInt(bottomLeft.y), 0, target.height);
        return new RectInt(
            left,
            bottom,
            Mathf.Clamp(Mathf.RoundToInt(size.x), 0, target.width - left),
            Mathf.Clamp(Mathf.RoundToInt(size.y), 0, target.height - bottom)
        );
    }

    public byte[] Read(RectInt area)
    {
        RenderTexture previous = RenderTexture.active;
        Texture2D pixels = new Texture2D(area.width, area.height, TextureFormat.RGB24, false);
        try
        {
            RenderTexture.active = target;
            pixels.ReadPixels(new Rect(area.x, area.y, area.width, area.height), 0, 0);
            pixels.Apply(false, false);
            return pixels.EncodeToPNG();
        }
        finally
        {
            RenderTexture.active = previous;
            Object.Destroy(pixels);
        }
    }

    public void Dispose()
    {
        canvas.renderMode = renderMode;
        canvas.worldCamera = worldCamera;
        canvas.planeDistance = planeDistance;
        canvas.scaleFactor = scaleFactor;
        Canvas.ForceUpdateCanvases();
        target.Release();
        Object.Destroy(target);
        Object.Destroy(owner);
    }
}
