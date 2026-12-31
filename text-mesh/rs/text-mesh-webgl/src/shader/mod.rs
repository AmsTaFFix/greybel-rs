mod projection;
mod samples;
mod uniforms;

pub use projection::Projection;
pub use samples::SamplePattern;
pub use uniforms::SdfUniforms;

#[derive(Debug, Clone, Copy)]
pub struct SdfShader;

impl SdfShader {
    pub const FRAGMENT: &'static str =
        include_str!(concat!(env!("TEXT_MESH_SHADERS"), "/sdf.frag"));
    pub const VERTEX: &'static str = include_str!(concat!(env!("TEXT_MESH_SHADERS"), "/sdf.vert"));
}

#[derive(Debug, Clone, Copy)]
pub struct SpriteShader;

impl SpriteShader {
    pub const FRAGMENT: &'static str =
        include_str!(concat!(env!("TEXT_MESH_SHADERS"), "/sprite.frag"));
    pub const VERTEX: &'static str =
        include_str!(concat!(env!("TEXT_MESH_SHADERS"), "/sprite.vert"));
}

#[derive(Debug, Clone, Copy)]
pub struct ResolveShader;

impl ResolveShader {
    pub const FRAGMENT: &'static str =
        include_str!(concat!(env!("TEXT_MESH_SHADERS"), "/resolve.frag"));
    pub const VERTEX: &'static str =
        include_str!(concat!(env!("TEXT_MESH_SHADERS"), "/resolve.vert"));
}
