namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Copies on mutation after frame capture, allowing displays to detect changes by reference. Mirrors Rust SceneObject.</summary>
    public sealed class SceneObject
    {
        public ObjectContent Content;

        /// <summary>Scene pixels or world units.</summary>
        public double X;
        public double Y;

        /// <summary>Degrees, clockwise on screen.</summary>
        public double Rotation;

        /// <summary>A negative scale mirrors.</summary>
        public double ScaleX;
        public double ScaleY;
        public int Order;
        public Rgba Tint = Rgba.FromRgba(uint.MaxValue);

        /// <summary>The light level of a wall, plane or billboard, 0 to 255.</summary>
        public byte Light = byte.MaxValue;
        public bool IsVisible = true;

        /// <summary>In a <c>Flat</c> scene's screen layer rather than its camera layer.</summary>
        public bool IsScreen;

        /// <summary>The factors of the camera's movement that move a camera-layer object.</summary>
        public double ScrollX = 1;
        public double ScrollY = 1;

        /// <summary>Whether a frame shows this instance, so a change needs a copy.</summary>
        public bool IsInFrame;

        public SceneObject(ObjectContent content, Placement placement, int order)
        {
            Content = content;
            X = placement.X;
            Y = placement.Y;
            Rotation = placement.Rotation;
            ScaleX = placement.ScaleX;
            ScaleY = placement.ScaleY;
            Order = order;
        }

        private SceneObject(SceneObject source)
        {
            Content = source.Content;
            X = source.X;
            Y = source.Y;
            Rotation = source.Rotation;
            ScaleX = source.ScaleX;
            ScaleY = source.ScaleY;
            Order = source.Order;
            Tint = source.Tint;
            Light = source.Light;
            IsVisible = source.IsVisible;
            IsScreen = source.IsScreen;
            ScrollX = source.ScrollX;
            ScrollY = source.ScrollY;
        }

        public SceneObject Copy()
        {
            return new SceneObject(this);
        }
    }
}
