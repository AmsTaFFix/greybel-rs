using System;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// A scene's flash: its color blended over the entire view with <c>UI/Default</c>, the depth test off, as the Rust
    /// <c>LevelRender</c> blends it. <see cref="LevelView"/> draws it after a level's billboards, <see cref="SceneView"/>
    /// after a <c>Flat</c> scene's camera layer; both draw the screen layer over it.
    /// </summary>
    public sealed class FlashView : IDisposable
    {
        /// <summary><c>CompareFunction.Always</c>, for <c>UI/Default</c>'s <c>unity_GUIZTestMode</c>.</summary>
        private const int AlwaysTest = 8;

        private static readonly int MainTexture = Shader.PropertyToID("_MainTex");
        private static readonly int TintColor = Shader.PropertyToID("_Color");
        private static readonly int[] Triangles = { 0, 1, 2, 0, 2, 3 };

        private readonly Material material;
        private readonly Mesh mesh = new Mesh();
        private readonly Vector3[] corners = new Vector3[4];
        private readonly MaterialPropertyBlock properties = new MaterialPropertyBlock();
        private bool hasTriangles;

        public FlashView()
        {
            material = new Material(Shader.Find("UI/Default"));
            material.SetInt("unity_GUIZTestMode", AlwaysTest);
            mesh.MarkDynamic();
        }

        public void Draw(CommandBuffer buffer, SceneFrame frame)
        {
            Rgba flash = frame.Level.Flash;
            if (flash.A == 0)
            {
                return;
            }
            float width = frame.Area.Width;
            float height = frame.Area.Height;
            buffer.SetViewProjectionMatrices(
                Matrix4x4.identity,
                Matrix4x4.Ortho(0f, width, height, 0f, -1f, 1f)
            );
            corners[0] = new Vector3(0f, 0f, 0f);
            corners[1] = new Vector3(width, 0f, 0f);
            corners[2] = new Vector3(width, height, 0f);
            corners[3] = new Vector3(0f, height, 0f);
            mesh.vertices = corners;
            if (!hasTriangles)
            {
                mesh.triangles = Triangles;
                hasTriangles = true;
            }
            mesh.RecalculateBounds();
            properties.Clear();
            properties.SetTexture(MainTexture, Texture2D.whiteTexture);
            properties.SetColor(TintColor, new Color32(flash.R, flash.G, flash.B, flash.A));
            buffer.DrawMesh(mesh, Matrix4x4.identity, material, 0, 0, properties);
        }

        public void Dispose()
        {
            Object.Destroy(mesh);
            Object.Destroy(material);
        }
    }
}
