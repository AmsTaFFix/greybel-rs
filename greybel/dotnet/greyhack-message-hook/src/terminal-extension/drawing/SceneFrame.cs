using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    public sealed class SceneFrame
    {
        public readonly long Version;
        public readonly SceneKind Kind;

        /// <summary>Position in UI pixels from the region's top left; size in scene pixels.</summary>
        public readonly SceneRectangle Area;

        /// <summary>UI pixels per scene pixel.</summary>
        public readonly float Scale;

        /// <summary>Always opaque.</summary>
        public readonly Rgba Background;
        public readonly SceneCamera Camera;
        public readonly LevelSettings Level;
        public readonly IReadOnlyList<FrameObject> Objects;
        public readonly IReadOnlyDictionary<uint, FrameImage> Images;

        public SceneFrame(
            long version,
            SceneKind kind,
            SceneRectangle area,
            float scale,
            Rgba background,
            SceneCamera camera,
            LevelSettings level,
            IReadOnlyList<FrameObject> objects,
            IReadOnlyDictionary<uint, FrameImage> images
        )
        {
            Version = version;
            Kind = kind;
            Area = area;
            Scale = scale;
            Background = background;
            Camera = camera;
            Level = level;
            Objects = objects;
            Images = images;
        }
    }

    public readonly struct FrameObject
    {
        public readonly uint Id;
        public readonly SceneObject Object;

        public FrameObject(uint id, SceneObject sceneObject)
        {
            Id = id;
            Object = sceneObject;
        }
    }

    public sealed class FrameImage
    {
        public readonly int Width;
        public readonly int Height;

        /// <summary>Sprite and billboard pivot in pixels from the top left.</summary>
        /// <summary>Sprite and billboard pivot in pixels from the top left.</summary>
        public readonly Point Pivot;

        /// <summary>SceneImage.Version for texture upload invalidation.</summary>
        public readonly long Version;

        /// <summary>Whether the source caches colors between shows.</summary>
        public readonly bool IsDynamic;

        private readonly SceneImage source;
        private readonly PaletteShadeTable palette;
        private Rgba[] colors;

        public FrameImage(SceneImage source, PaletteShadeTable palette, Rgba[] colors)
        {
            Width = source.Width;
            Height = source.Height;
            Pivot = source.Pivot;
            Version = source.Version;
            IsDynamic = colors != null;
            this.source = source;
            this.palette = palette;
            this.colors = colors;
        }

        public Rgba[] GetColors()
        {
            return colors ?? source.CreateColors(palette);
        }

        public unsafe void WriteColors(Rgba* target)
        {
            if (colors == null)
            {
                source.ResolveInto(target, palette);
                return;
            }
            fixed (Rgba* origin = colors)
            {
                long size = (long)colors.Length * sizeof(Rgba);
                Buffer.MemoryCopy(origin, target, size, size);
            }
        }

        internal void Restore()
        {
            colors ??= source.CreateColors(palette);
        }
    }

    public readonly struct SceneCamera
    {
        public readonly double X;
        public readonly double Y;
        public readonly double Zoom;

        public SceneCamera(double x, double y, double zoom)
        {
            X = x;
            Y = y;
            Zoom = zoom;
        }
    }

    public readonly struct LevelSettings
    {
        public static readonly LevelSettings Default = new LevelSettings(
            new LevelCamera(0, 0, 0, 0, 0, 90, 0),
            0,
            0,
            default
        );

        public readonly LevelCamera Camera;

        /// <summary>World units; 0 disables fading.</summary>
        public readonly double FadeDistance;
        public readonly byte FadeLevel;
        public readonly Rgba Flash;

        public LevelSettings(LevelCamera camera, double fadeDistance, byte fadeLevel, Rgba flash)
        {
            Camera = camera;
            FadeDistance = fadeDistance;
            FadeLevel = fadeLevel;
            Flash = flash;
        }
    }

    /// <summary>Coordinates use world units, angles use degrees, and Shift uses scene pixels for an off-centre projection.</summary>
    public readonly struct LevelCamera
    {
        public readonly double X;
        public readonly double Y;
        public readonly double Z;
        public readonly double Angle;
        public readonly double Pitch;
        public readonly double FieldOfView;
        public readonly double Shift;

        public LevelCamera(
            double x,
            double y,
            double z,
            double angle,
            double pitch,
            double fieldOfView,
            double shift
        )
        {
            X = x;
            Y = y;
            Z = z;
            Angle = angle;
            Pitch = pitch;
            FieldOfView = fieldOfView;
            Shift = shift;
        }
    }
}
