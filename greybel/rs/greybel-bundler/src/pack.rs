use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Cursor;

use greybel_documents::{AsyncResourceProvider, FilePattern, PathResolution, Uri};
use greybel_terminal_extension::{Command, CommandBatch, Compression, Point, SceneModel};

use crate::assets::AssetFile;
use crate::output::BuildOutput;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackEntry {
    pub files: Vec<String>,
    pub palette: String,
    pub output: String,
    pub module: String,
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackSelection {
    pub entries: Vec<PackEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackBundle {
    pub parts: Vec<AssetFile>,
    pub modules: Vec<PackModule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackModule {
    pub source: Uri,
    pub path: String,
    pub content: String,
    pub output: String,
    pub image_count: usize,
    pub part_count: usize,
    pub character_count: usize,
    pub is_current: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PackError {
    #[error("The build.pack pattern `{0}` matches no file.")]
    UnmatchedPattern(String),
    #[error("The build.pack pattern `{0}` is not a valid glob.")]
    InvalidPattern(String),
    #[error("The build.pack file {0} can't be read: {1}")]
    Unreadable(String, String),
    #[error("{path} isn't a PNG image Greybel can read: {reason}")]
    Image { path: String, reason: String },
    #[error("{path} is {width} × {height} pixels; images are 1 to 1024 pixels per side.")]
    Size {
        path: String,
        width: u32,
        height: u32,
    },
    #[error("{path}: the grAb offset {x},{y} is outside -65536 to 65536 pixels.")]
    Pivot { path: String, x: i32, y: i32 },
    #[error("The palette {path} has {reason}.")]
    Palette { path: String, reason: String },
    #[error("{path}: pixel {x},{y} is #{color:08x}, which isn't in the palette {palette}.")]
    MissingColor {
        path: String,
        x: u32,
        y: u32,
        color: u32,
        palette: String,
    },
    #[error(
        "{path}: pixel {x},{y} is transparent, and the palette {palette} has no transparent color (alpha 00)."
    )]
    Transparent {
        path: String,
        x: u32,
        y: u32,
        palette: String,
    },
    #[error(
        "{path} alone needs a line of {characters} characters; an upload line has at most {} characters. Split the image.",
        PackSelection::LINE_LIMIT
    )]
    LineLimit { path: String, characters: usize },
    #[error(
        "{0} exists without the generated mark on its first line; build.pack replaces only the module it generated. Move the file or change `module`."
    )]
    UnmarkedModule(String),
    #[error("The build.pack upload file {0} is also an asset; rename `output`.")]
    Collision(String),
}

struct PackImage {
    path: String,
    command: Command,
}

impl PackImage {
    /// ZDoom's `grAb` chunk stores x and y as big-endian `i32` values.
    const PIVOT_CHUNK: &[u8; 4] = b"grAb";
    const SIGNATURE_LENGTH: usize = 8;

    fn read_pivot(path: &str, bytes: &[u8]) -> Result<Option<Point>, PackError> {
        let mut offset = Self::SIGNATURE_LENGTH;

        while let Some(header) = bytes.get(offset..offset + 8) {
            let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
            let data = offset + 8;

            if &header[4..8] == Self::PIVOT_CHUNK
                && let Some(data) = bytes.get(data..data + 8)
            {
                let x = i32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                let y = i32::from_be_bytes([data[4], data[5], data[6], data[7]]);

                if [x, y]
                    .iter()
                    .any(|&value| f64::from(value).abs() > SceneModel::POSITION_LIMIT)
                {
                    return Err(PackError::Pivot {
                        path: path.to_owned(),
                        x,
                        y,
                    });
                }

                return Ok(Some(Point {
                    x: f64::from(x),
                    y: f64::from(y),
                }));
            }

            if &header[4..8] == b"IDAT" {
                break;
            }

            offset = data.saturating_add(length).saturating_add(4);
        }

        Ok(None)
    }
}

impl PackModule {
    #[must_use]
    pub fn describe_contents(&self) -> String {
        format!("{} images", self.image_count)
    }

    #[must_use]
    pub fn describe_difference(path: &str) -> String {
        format!(
            "The build.pack module {path} doesn't match its entry's files; the run used the module they generate \
             now, which a build writes to the project."
        )
    }

    /// FNV-1a, stable across processes.
    #[must_use]
    pub fn hash_content(&self) -> u64 {
        self.content
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            })
    }
}

struct PackPalette {
    path: String,
    colors: Vec<u32>,
    indexes: HashMap<u32, u16>,
    transparent: Option<u16>,
}

impl PackSelection {
    /// Terminal-update command-line limit in UTF-16 units.
    pub const LINE_LIMIT: usize = 140_000;
    pub const MARK: &str = "// Generated by greybel pack";

    pub async fn collect(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        asset_paths: &[String],
    ) -> Result<PackBundle, PackError> {
        let mut bundle = PackBundle::default();

        for entry in &self.entries {
            let palette = PackPalette::read(root, &entry.palette, provider).await?;
            let images = entry.read_images(root, provider, &palette).await?;
            let items: Vec<&PackImage> = images.iter().collect();
            let lines = entry.write_lines(&items)?;
            let parts = PackEntry::split_parts(&lines);
            let names = entry.name_parts(parts.len());
            let mut module = entry
                .write_module(root, provider, &palette, &images, &names)
                .await?;

            module.character_count = parts.iter().map(|part| part.encode_utf16().count()).sum();

            for (name, content) in names.into_iter().zip(parts) {
                if asset_paths.contains(&name) || bundle.parts.iter().any(|part| part.path == name)
                {
                    return Err(PackError::Collision(name));
                }

                bundle.parts.push(AssetFile {
                    source: module.source.clone(),
                    path: name,
                    content,
                });
            }

            bundle.modules.push(module);
        }

        Ok(bundle)
    }
}

impl PackEntry {
    async fn find_sources(
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        patterns: &[String],
    ) -> Result<BTreeMap<String, Uri>, PackError> {
        let mut sources = BTreeMap::new();

        for pattern in patterns {
            if FilePattern::new(pattern, None).is_none() {
                return Err(PackError::InvalidPattern(pattern.clone()));
            }

            let matches = provider
                .find_files(root, pattern, None)
                .await
                .map_err(|error| PackError::Unreadable(pattern.clone(), error.to_string()))?;
            let mut has_match = false;

            for source in matches {
                if let Some(path) =
                    PathResolution::strip_folder(root, &source).filter(|path| !path.is_empty())
                {
                    has_match = true;
                    sources.insert(path.to_owned(), source);
                }
            }

            if !has_match {
                return Err(PackError::UnmatchedPattern(pattern.clone()));
            }
        }

        Ok(sources)
    }

    async fn read_bytes(
        provider: &impl AsyncResourceProvider,
        path: &str,
        source: &Uri,
    ) -> Result<Vec<u8>, PackError> {
        provider
            .read_bytes(source)
            .await
            .map_err(|error| PackError::Unreadable(path.to_owned(), error.to_string()))?
            .ok_or_else(|| PackError::Unreadable(path.to_owned(), "the file is missing".to_owned()))
    }

    /// Numbers the images from 0 in sorted path order; `greybel:scene`'s `ImagePack` maps them to free terminal ids.
    async fn read_images(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        palette: &PackPalette,
    ) -> Result<Vec<PackImage>, PackError> {
        let sources = Self::find_sources(root, provider, &self.files).await?;
        let mut images = Vec::with_capacity(sources.len());

        for (image, (path, source)) in (0_u32..).zip(sources) {
            let bytes = Self::read_bytes(provider, &path, &source).await?;
            let (width, height, pixels) = palette.convert(&path, &bytes)?;
            let pivot = PackImage::read_pivot(&path, &bytes)?;

            images.push(PackImage {
                command: Command::Image {
                    image,
                    width,
                    height,
                    has_pivot: pivot.is_some(),
                    pivot: pivot.unwrap_or(Point { x: 0.0, y: 0.0 }),
                    pixels,
                },
                path,
            });
        }

        Ok(images)
    }

    fn write_lines(&self, images: &[&PackImage]) -> Result<Vec<String>, PackError> {
        let commands: Vec<Command> = images.iter().map(|image| image.command.clone()).collect();
        let line = CommandBatch::new().with_compression(Compression::Deflate {
            level: self.level.min(9),
        });
        let fit = |start: usize, end: usize| {
            let text = line.write(&commands[start..end]);

            (text.encode_utf16().count() <= PackSelection::LINE_LIMIT).then_some(text)
        };
        let mut lines = Vec::new();
        let mut start = 0;

        while start < commands.len() {
            let Some(mut text) = fit(start, start + 1) else {
                return Err(PackError::LineLimit {
                    path: images[start].path.clone(),
                    characters: line.write(&commands[start..=start]).encode_utf16().count(),
                });
            };
            let mut fit_end = start + 1;
            let mut overflow_end = commands.len() + 1;
            let mut step = 1;

            while fit_end + step <= commands.len() {
                match fit(start, fit_end + step) {
                    Some(longer) => {
                        fit_end += step;
                        text = longer;
                        step *= 2;
                    }
                    None => {
                        overflow_end = fit_end + step;
                        break;
                    }
                }
            }

            overflow_end = overflow_end.min(commands.len() + 1);

            while overflow_end - fit_end > 1 {
                let middle = fit_end + (overflow_end - fit_end) / 2;

                match fit(start, middle) {
                    Some(longer) => {
                        fit_end = middle;
                        text = longer;
                    }
                    None => overflow_end = middle,
                }
            }

            lines.push(text);
            start = fit_end;
        }

        Ok(lines)
    }

    fn split_parts(lines: &[String]) -> Vec<String> {
        let mut parts: Vec<String> = Vec::new();
        let mut length = 0;

        for line in lines {
            let line_length = line.encode_utf16().count();

            match parts.last_mut() {
                Some(part) if length + 1 + line_length <= BuildOutput::GAME_FILE_LIMIT => {
                    part.push('\n');
                    part.push_str(line);
                    length += 1 + line_length;
                }
                _ => {
                    parts.push(line.clone());
                    length = line_length;
                }
            }
        }

        if parts.is_empty() {
            parts.push(String::new());
        }

        parts
    }

    fn name_parts(&self, count: usize) -> Vec<String> {
        let (stem, extension) = match self.output.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
            _ => (self.output.as_str(), String::new()),
        };

        (1..=count)
            .map(|number| {
                if number == 1 {
                    self.output.clone()
                } else {
                    format!("{stem}.{number}{extension}")
                }
            })
            .collect()
    }

    async fn write_module(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
        palette: &PackPalette,
        images: &[PackImage],
        names: &[String],
    ) -> Result<PackModule, PackError> {
        let source = root
            .join_path(&[self.module.as_str()])
            .map_err(|error| PackError::Unreadable(self.module.clone(), error.to_string()))?;
        let current = provider
            .read(&source)
            .await
            .map_err(|error| PackError::Unreadable(self.module.clone(), error.to_string()))?;

        if current
            .as_deref()
            .is_some_and(|text| !text.starts_with(PackSelection::MARK))
        {
            return Err(PackError::UnmarkedModule(self.module.clone()));
        }

        let mut content = format!(
            "{} from build.pack \"{}\"; edit greybel.json instead.\n#import scene from \"greybel:scene\"\n\nexport const FILES = [\n",
            PackSelection::MARK,
            self.output
        );

        for name in names {
            let _ = writeln!(content, "\t#envar ASSET_FOLDER + \"{name}\",");
        }

        let _ = writeln!(
            content,
            "]\nexport const PALETTE = [{}]",
            palette.describe_colors()
        );

        content.push_str("export const PACK = scene.ImagePack.create(FILES, [\n");

        for image in images {
            if let Command::Image {
                width,
                height,
                has_pivot,
                pivot,
                ..
            } = image.command
            {
                let pivot = if has_pivot {
                    format!(", {}, {}", pivot.x, pivot.y)
                } else {
                    String::new()
                };
                let _ = writeln!(content, "\t[{width}, {height}{pivot}],");
            }
        }

        content.push_str("])\nexport const IMAGES = {\n");

        for (index, image) in images.iter().enumerate() {
            let _ = writeln!(content, "\t\"{}\": PACK.images[{index}],", image.path);
        }

        content.push_str("}\n");

        let is_current = current.as_deref() == Some(content.as_str());

        Ok(PackModule {
            source,
            path: self.module.clone(),
            content,
            output: self.output.clone(),
            image_count: images.len(),
            part_count: names.len(),
            character_count: 0,
            is_current,
        })
    }
}

impl PackPalette {
    async fn read(
        root: &Uri,
        path: &str,
        provider: &impl AsyncResourceProvider,
    ) -> Result<Self, PackError> {
        let source = root
            .join_path(&[path])
            .map_err(|error| PackError::Unreadable(path.to_owned(), error.to_string()))?;
        let text = provider
            .read(&source)
            .await
            .map_err(|error| PackError::Unreadable(path.to_owned(), error.to_string()))?
            .ok_or_else(|| {
                PackError::Unreadable(path.to_owned(), "the file is missing".to_owned())
            })?;

        Self::parse(path, &text)
    }

    fn parse(path: &str, text: &str) -> Result<Self, PackError> {
        let mut palette = Self {
            path: path.to_owned(),
            colors: Vec::new(),
            indexes: HashMap::new(),
            transparent: None,
        };
        let create_error = |reason: String| PackError::Palette {
            path: path.to_owned(),
            reason,
        };

        for (index, word) in text.split_whitespace().enumerate() {
            let color = match word.len() {
                6 => u32::from_str_radix(word, 16).map(|color| (color << 8) | 0xff),
                8 => u32::from_str_radix(word, 16),
                _ => {
                    return Err(create_error(format!(
                        "`{word}`, which isn't RRGGBB or RRGGBBAA"
                    )));
                }
            }
            .map_err(|_| create_error(format!("`{word}`, which isn't hexadecimal")))?;

            if index >= SceneModel::PALETTE_LIMIT {
                return Err(create_error(format!(
                    "more than {} colors",
                    SceneModel::PALETTE_LIMIT
                )));
            }

            let index = u16::try_from(index).unwrap_or(u16::MAX);

            palette.indexes.entry(color).or_insert(index);

            if Self::is_transparent(color) && palette.transparent.is_none() {
                palette.transparent = Some(index);
            }

            palette.colors.push(color);
        }

        if palette.indexes.is_empty() {
            return Err(create_error("no colors".to_owned()));
        }

        Ok(palette)
    }

    fn convert(&self, path: &str, bytes: &[u8]) -> Result<(u32, u32, Vec<u16>), PackError> {
        let create_error = |error: png::DecodingError| PackError::Image {
            path: path.to_owned(),
            reason: error.to_string(),
        };
        let mut decoder = png::Decoder::new(Cursor::new(bytes));

        decoder.set_transformations(png::Transformations::normalize_to_color8());

        let mut reader = decoder.read_info().map_err(create_error)?;
        let mut buffer = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or_else(|| PackError::Image {
                    path: path.to_owned(),
                    reason: "the image is too large".to_owned(),
                })?
        ];
        let info = reader.next_frame(&mut buffer).map_err(create_error)?;
        let channels = match info.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            png::ColorType::Indexed => {
                return Err(PackError::Image {
                    path: path.to_owned(),
                    reason: "its palette didn't expand".to_owned(),
                });
            }
        };

        if info.width == 0
            || info.height == 0
            || info.width > SceneModel::SIZE_LIMIT
            || info.height > SceneModel::SIZE_LIMIT
        {
            return Err(PackError::Size {
                path: path.to_owned(),
                width: info.width,
                height: info.height,
            });
        }

        let mut pixels = Vec::with_capacity(info.width as usize * info.height as usize);

        for y in 0..info.height {
            let row = &buffer[y as usize * info.line_size..];

            for x in 0..info.width {
                let pixel = &row[x as usize * channels..(x as usize + 1) * channels];
                let [r, g, b, a] = match *pixel {
                    [gray] => [gray, gray, gray, u8::MAX],
                    [gray, alpha] => [gray, gray, gray, alpha],
                    [r, g, b] => [r, g, b, u8::MAX],
                    [r, g, b, a] => [r, g, b, a],
                    _ => unreachable!("1 to 4 channels"),
                };

                pixels.push(self.find(path, x, y, u32::from_be_bytes([r, g, b, a]))?);
            }
        }

        Ok((info.width, info.height, pixels))
    }

    /// The colors as `scene.palette` takes them: quoted "rrggbb", or "rrggbbaa" below full alpha.
    fn describe_colors(&self) -> String {
        self.colors
            .iter()
            .map(|&color| {
                if color & 0xff == 0xff {
                    format!("\"{:06x}\"", color >> 8)
                } else {
                    format!("\"{color:08x}\"")
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    const fn is_transparent(color: u32) -> bool {
        color.to_be_bytes()[3] == 0
    }

    fn find(&self, path: &str, x: u32, y: u32, color: u32) -> Result<u16, PackError> {
        if Self::is_transparent(color) {
            return self.transparent.ok_or_else(|| PackError::Transparent {
                path: path.to_owned(),
                x,
                y,
                palette: self.path.clone(),
            });
        }

        self.indexes
            .get(&color)
            .copied()
            .ok_or_else(|| PackError::MissingColor {
                path: path.to_owned(),
                x,
                y,
                color,
                palette: self.path.clone(),
            })
    }
}

/// Serves generated modules so builds cannot read stale image lists.
pub struct PackOverlay<P> {
    inner: P,
    modules: HashMap<Uri, String>,
}

impl<P: AsyncResourceProvider> PackOverlay<P> {
    #[must_use]
    pub fn new(inner: P, bundle: &PackBundle) -> Self {
        let mut overlay = Self {
            inner,
            modules: HashMap::new(),
        };

        overlay.extend(bundle);

        overlay
    }

    pub fn insert(&mut self, source: Uri, content: String) {
        self.modules.insert(source, content);
    }

    pub fn extend(&mut self, bundle: &PackBundle) {
        self.modules.extend(
            bundle
                .modules
                .iter()
                .map(|module| (module.source.clone(), module.content.clone())),
        );
    }
}

impl<P: AsyncResourceProvider> AsyncResourceProvider for PackOverlay<P> {
    async fn resolve(&self, target: &str) -> std::io::Result<Uri> {
        self.inner.resolve(target).await
    }

    async fn resolve_relative(&self, source: &Uri, target: &str) -> std::io::Result<Uri> {
        self.inner.resolve_relative(source, target).await
    }

    async fn read(&self, uri: &Uri) -> std::io::Result<Option<String>> {
        match self.modules.get(uri) {
            Some(content) => Ok(Some(content.clone())),
            None => self.inner.read(uri).await,
        }
    }

    async fn find_files(
        &self,
        folder: &Uri,
        include: &str,
        exclude: Option<&str>,
    ) -> std::io::Result<Vec<Uri>> {
        self.inner.find_files(folder, include, exclude).await
    }

    async fn read_bytes(&self, uri: &Uri) -> std::io::Result<Option<Vec<u8>>> {
        self.inner.read_bytes(uri).await
    }
}
