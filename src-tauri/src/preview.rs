//! Read-only, static LOD0 preview of SF6 loose meshes. No game runtime or material scripts.
use crate::library::{target, Mod};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

const MAX_INPUT: u64 = 96 * 1024 * 1024;
const MAX_MESHES: usize = 8;
const SIDE: usize = 800;

pub fn is_mesh(path: &str) -> bool {
    let name = path.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
    name.contains(".mesh.") || name.ends_with(".mesh")
}

pub fn preview(root: &Path, items: Vec<(String, String)>, angle: u32) -> Result<String> {
    ensure!((1..=MAX_MESHES).contains(&items.len()), "模型数量超限");
    let mut paths = Vec::new();
    for (id, rel) in items {
        let m = Mod::load(root, &id)?;
        ensure!(
            !m.pak() && !m.stage && is_mesh(&rel) && m.files.contains(&rel),
            "模型来源无效"
        );
        paths.push(target(&m.dir(root), &rel)?);
    }
    Ok(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(render(&paths, angle)?)
    ))
}

struct Mesh<'a>(&'a [u8]);
impl Mesh<'_> {
    fn bytes<const N: usize>(&self, at: usize) -> Result<[u8; N]> {
        Ok(self
            .0
            .get(at..at + N)
            .context("模型数据不完整")?
            .try_into()?)
    }
    fn u16(&self, p: usize) -> Result<usize> {
        Ok(u16::from_le_bytes(self.bytes(p)?) as usize)
    }
    fn u32(&self, p: usize) -> Result<usize> {
        Ok(u32::from_le_bytes(self.bytes(p)?) as usize)
    }
    fn ptr(&self, p: usize) -> Result<usize> {
        let v = self.u32(p)?;
        ensure!(
            v > 0 && v < self.0.len() && self.u32(p + 4)? == 0,
            "模型偏移无效"
        );
        Ok(v)
    }
    fn coord(&self, p: usize) -> Result<f32> {
        let v = f32::from_le_bytes(self.bytes(p)?);
        ensure!(v.abs() < 100., "坐标无效");
        Ok(v)
    }
    // The first detail level has a list of groups. Indices are local to each submesh.
    fn append(&self, scene: &mut Scene, angle: f32) -> Result<()> {
        ensure!(
            self.bytes::<4>(0)? == *b"MESH"
                && self.u32(4)? == 230403828
                && self.u32(8)? == self.0.len(),
            "不支持的模型版本"
        );
        let main = self.ptr(32)?;
        let lod = self.ptr(self.ptr(main + 56)?)?;
        let groups = self.ptr(lod + 8)?;
        let buffers = self.ptr(72)?;
        let layout = self.ptr(buffers)?;
        let data = self.ptr(buffers + 8)?;
        let faces = data + self.u32(buffers + 28)?;
        ensure!(
            self.u32(layout)? == 12 << 16
                && self.u32(layout + 4)? == 0
                && self.u32(layout + 8)? == (8 << 16) + 1,
            "不支持的顶点布局"
        );
        let normals = data + self.u32(layout + 12)?;
        let count = (normals - data) / 12;
        ensure!(
            count > 0 && normals + count * 8 <= faces && faces < self.0.len(),
            "模型缓冲区无效"
        );
        let uvs = if self.u32(layout + 16)? == (4 << 16) + 2 {
            let offset = data + self.u32(layout + 20)?;
            (offset >= normals + count * 8 && offset + count * 4 <= faces).then_some(offset)
        } else {
            None
        };
        let (sin, cos) = angle.sin_cos();
        for group in 0..self.bytes::<1>(lod)?[0] as usize {
            let g = self.ptr(groups + group * 8)?;
            for i in 0..self.bytes::<1>(g + 1)?[0] as usize {
                let part = g + 16 + i * 24;
                let n = self.u32(part + 4)?;
                let start = faces + self.u32(part + 8)? * 2;
                let base = self.u32(part + 12)?;
                ensure!(
                    n % 3 == 0
                        && start + n * 2 <= self.0.len()
                        && scene.triangles.len() + n / 3 <= 400_000,
                    "索引数据无效"
                );
                let mat = self.bytes::<1>(part)?[0] as usize;
                let index = self.u16(self.ptr(112)? + mat * 2)?;
                let name = self.ptr(self.ptr(144)? + index * 8)?;
                let color = match &self.bytes::<8>(name)? {
                    b"esf_Body" => [107., 122., 142.],
                    b"esf_Hair" => [156., 183., 208.],
                    _ => [[207., 222., 229.], [164., 204., 193.], [224., 224., 214.]][mat % 3],
                };
                if n == 0 {
                    continue;
                }
                ensure!(scene.parts.len() < 1024, "部件过多");
                let end = self.0.len().min(name + 96);
                let raw = &self.0[name..end];
                let material =
                    String::from_utf8_lossy(raw.split(|&b| b == 0).next().unwrap_or_default())
                        .to_ascii_lowercase();
                scene.parts.push(Piece {
                    name: material,
                    color,
                    first: scene.triangles.len() * 3,
                    count: n,
                    map: None,
                });
                let mut part_indices = std::collections::HashMap::new();
                for k in (0..n).step_by(3) {
                    let mut tri = [0; 3];
                    for (corner, v) in tri.iter_mut().enumerate() {
                        let ix = base + self.u16(start + (k + corner) * 2)?;
                        ensure!(ix < count, "顶点编号无效");
                        if let Some(cached) = part_indices.get(&ix) {
                            *v = *cached;
                            continue;
                        }
                        ensure!(scene.vertices.len() < 400_000, "顶点过多");
                        let p = data + ix * 12;
                        let (x, y, z) = (self.coord(p)?, self.coord(p + 4)?, self.coord(p + 8)?);
                        let [nx, ny, nz] = self
                            .bytes::<3>(normals + ix * 8)?
                            .map(|b| b as i8 as f32 / 127.);
                        let light =
                            0.55 * ny + 0.72 * (nz * cos - nx * sin) - 0.41 * (nx * cos + nz * sin);
                        *v = scene.vertices.len();
                        part_indices.insert(ix, *v);
                        scene.vertices.push(Vertex {
                            x: x * cos + z * sin,
                            y: -y,
                            z: z * cos - x * sin,
                            light: 0.49 + 0.58 * light.max(-0.35),
                            normal: self.bytes(normals + ix * 8)?,
                            uv: if let Some(at) = uvs {
                                self.bytes(at + ix * 4)?
                            } else {
                                [0; 4]
                            },
                        });
                    }
                    scene.triangles.push((tri, color));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    x: f32,
    y: f32,
    z: f32,
    light: f32,
    normal: [u8; 4],
    uv: [u8; 4],
}
fn tex_coords(v: Vertex) -> [f32; 2] {
    let [a, b, c, d] = v.uv;
    [[a, b], [c, d]].map(|pair| {
        let half = u16::from_le_bytes(pair);
        let sign = if half & 0x8000 == 0 { 1.0 } else { -1.0 };
        let mantissa = (half & 1023) as f32;
        match (half >> 10) & 31 {
            0 => sign * mantissa / 16777216.,
            31 => 0.,
            e => sign * (1. + mantissa / 1024.) * 2f32.powi(e as i32 - 15),
        }
    })
}
struct Piece {
    name: String,
    color: [f32; 3],
    first: usize,
    count: usize,
    map: Option<usize>,
}
#[derive(Default)]
struct Scene {
    parts: Vec<Piece>,
    textures: Vec<crate::material::Texture>,
    vertices: Vec<Vertex>,
    triangles: Vec<([usize; 3], [f32; 3])>,
}
impl Scene {
    fn rasterize(mut self) -> Result<Vec<u8>> {
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for v in &self.vertices {
            for (k, a) in [v.x, v.y].into_iter().enumerate() {
                min[k] = min[k].min(a);
                max[k] = max[k].max(a);
            }
        }
        let span = (max[0] - min[0]).max(max[1] - min[1]);
        ensure!(span > 0.001, "没有可见模型");
        let scale = SIDE as f32 * 0.94 / span;
        for v in &mut self.vertices {
            v.x = (v.x - (min[0] + max[0]) * 0.5) * scale + SIDE as f32 * 0.5;
            v.y = (v.y - (min[1] + max[1]) * 0.5) * scale + SIDE as f32 * 0.5;
        }
        let mut zbuffer = vec![f32::NEG_INFINITY; SIDE * SIDE];
        let mut pixels = vec![0u8; SIDE * SIDE * 4];
        // Limit overdraw for malformed or extremely overlapping geometry.
        let mut budget = 48_000_000usize;
        let mut drawn = false;
        let mut piece = 0;
        for (i, (tri, tint)) in self.triangles.into_iter().enumerate() {
            while self.parts[piece].first + self.parts[piece].count <= i * 3 {
                piece += 1
            }
            let map = self.parts[piece].map.map(|id| &self.textures[id]);
            let [a, b, c] = tri.map(|k| self.vertices[k]);
            let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
            if d.abs() < 0.001 {
                continue;
            }
            let coords = map.map(|_| [a, b, c].map(tex_coords));
            let x0 = (a.x.min(b.x).min(c.x) as usize).min(SIDE);
            let y0 = (a.y.min(b.y).min(c.y) as usize).min(SIDE);
            let x1 = (a.x.max(b.x).max(c.x).ceil() as usize).min(SIDE);
            let y1 = (a.y.max(b.y).max(c.y).ceil() as usize).min(SIDE);
            budget = budget
                .checked_sub((x1 - x0) * (y1 - y0))
                .context("模型过于复杂")?;
            for y in y0..y1 {
                for x in x0..x1 {
                    let dx = x as f32 + 0.5 - c.x;
                    let dy = y as f32 + 0.5 - c.y;
                    let u = ((b.y - c.y) * dx + (c.x - b.x) * dy) / d;
                    let v = ((c.y - a.y) * dx + (a.x - c.x) * dy) / d;
                    let w = 1. - u - v;
                    if u < 0. || v < 0. || w < 0. {
                        continue;
                    }
                    let offset = y * SIDE + x;
                    let z = u * a.z + v * b.z + w * c.z;
                    if z <= zbuffer[offset] {
                        continue;
                    }
                    zbuffer[offset] = z;
                    let intensity = u * a.light + v * b.light + w * c.light;
                    let rgb = if let (Some(tex), Some([s, t, r])) = (map, coords) {
                        let axis = |i: usize, n: usize| {
                            (((s[i] * u + t[i] * v + r[i] * w).rem_euclid(1.) * n as f32) as usize)
                                .min(n - 1)
                        };
                        let start = 4 * (axis(1, tex.height) * tex.width + axis(0, tex.width));
                        [0, 1, 2].map(|i| tex.rgba[start + i] as f32)
                    } else {
                        tint
                    };
                    let [r, g, b] = rgb.map(|ch| (ch * intensity) as u8);
                    pixels[offset * 4..offset * 4 + 4].copy_from_slice(&[r, g, b, 255]);
                    drawn = true;
                }
            }
        }
        ensure!(drawn, "模型为空");
        let mut png = vec![];
        let mut encoder = png::Encoder::new(&mut png, SIDE as u32, SIDE as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.write_header()?.write_image_data(&pixels)?;
        Ok(png)
    }
}

pub fn cover(paths: &[PathBuf], textures: &[PathBuf]) -> Result<Vec<u8>> {
    load_scene(paths, 0, textures)?.rasterize()
}
pub fn render(paths: &[PathBuf], angle: u32) -> Result<Vec<u8>> {
    load_scene(paths, angle, &[])?.rasterize()
}
// Standard SF6 names: esf_ClothA_Main -> esf028_001_01_clotha_albd.tex.*.
// Use a map only when there is one matching asset for this fighter and slot.
fn map_for(material: &str, mesh: &Path, textures: &[PathBuf]) -> Option<PathBuf> {
    let model = mesh
        .file_name()?
        .to_str()?
        .split('.')
        .next()?
        .to_ascii_lowercase();
    let fighter = model.split('_').next()?;
    let family = material.strip_prefix("esf_")?.split('_').next()?;
    let key = if family.starts_with("body") {
        "body"
    } else if family.starts_with("hair") {
        "hair"
    } else {
        family
    };
    let suffix = format!("_{key}_albd.tex.");
    let mut matches = textures.iter().filter(|path| {
        let Some(filename) = path.file_name().and_then(|x| x.to_str()) else {
            return false;
        };
        let name = filename.to_ascii_lowercase();
        name.starts_with(&format!("{fighter}_"))
            && name.contains(&suffix)
            && (name.starts_with(&format!("{model}_"))
                || name.starts_with(&format!("{fighter}_000_")))
    });
    let first = matches.next()?;
    if matches.any(|p| p.file_name() != first.file_name()) {
        return None;
    }
    Some(first.clone())
}

fn load_scene(paths: &[PathBuf], angle: u32, textures: &[PathBuf]) -> Result<Scene> {
    ensure!((1..=MAX_MESHES).contains(&paths.len()), "模型数量超限");
    let mut scene = Scene::default();
    let mut remaining = MAX_INPUT;
    let mut decoded = std::collections::HashMap::new();
    for path in paths {
        let f = File::open(path)?;
        let len = f.metadata()?.len();
        remaining = remaining.checked_sub(len).context("模型过大")?;
        let mut bytes = Vec::with_capacity(len as usize);
        f.take(len).read_to_end(&mut bytes)?;
        let start = scene.parts.len();
        Mesh(&bytes).append(&mut scene, (angle % 8) as f32 * std::f32::consts::FRAC_PI_4)?;
        for piece in &mut scene.parts[start..] {
            if let Some(p) = map_for(&piece.name, path, textures) {
                piece.map = *decoded.entry(p.clone()).or_insert_with(|| {
                    if scene.textures.len() >= 8 {
                        return None;
                    }
                    let texture = crate::material::decode(&p).ok()?;
                    scene.textures.push(texture);
                    Some(scene.textures.len() - 1)
                })
            }
        }
    }
    ensure!(!scene.triangles.is_empty(), "模型为空");
    Ok(scene)
}

pub fn interactive(
    root: &Path,
    items: Vec<(String, String)>,
    maps: Vec<(String, String)>,
) -> Result<serde_json::Value> {
    use serde_json::json;
    ensure!(
        (1..=MAX_MESHES).contains(&items.len()) && maps.len() <= 32,
        "模型数量超限"
    );
    let mut textures = vec![];
    let mut paths = vec![];
    let mut mods = std::collections::HashMap::new();
    for (list, output, is_model) in [(items, &mut paths, true), (maps, &mut textures, false)] {
        for (id, rel) in list {
            let m = match mods.entry(id) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let m = Mod::load(root, e.key())?;
                    e.insert(m)
                }
            };
            ensure!(
                !m.pak()
                    && !m.stage
                    && m.files.contains(&rel)
                    && if is_model {
                        is_mesh(&rel)
                    } else {
                        crate::material::albedo(&rel)
                    },
                "来源无效"
            );
            output.push(target(&m.dir(root), &rel)?);
        }
    }
    let scene = load_scene(&paths, 0, &textures)?;
    let mut vertices = Vec::with_capacity(scene.vertices.len() * 20);
    for v in &scene.vertices {
        for f in [v.x, -v.y, v.z] {
            vertices.extend(f.to_le_bytes())
        }
        vertices.extend(v.normal);
        vertices.extend(v.uv);
    }
    let mut indices = Vec::with_capacity(scene.triangles.len() * 12);
    for (tri, _) in &scene.triangles {
        for i in tri {
            indices.extend((*i as u32).to_le_bytes())
        }
    }
    let parts = scene
        .parts
        .iter()
        .map(|p| json!({"first":p.first,"count":p.count,"color":p.color,"map":p.map}))
        .collect::<Vec<_>>();
    let maps = scene
        .textures
        .into_iter()
        .map(|t| json!({"width":t.width,"height":t.height,"pixels":STANDARD.encode(t.rgba)}))
        .collect::<Vec<_>>();
    Ok(
        json!({"vertices":STANDARD.encode(vertices),"indices":STANDARD.encode(indices),"parts":parts,"maps":maps}),
    )
}

#[test]
fn synthetic_lod_and_invalid_indices() -> Result<()> {
    // A standalone triangle, no game assets needed in CI.
    let mut b = vec![0u8; 704];
    for (at, value) in [
        (0, u32::from_le_bytes(*b"MESH")),
        (4, 230403828),
        (8, 704),
        (32, 168),
        (72, 400),
        (112, 500),
        (144, 512),
        (224, 240),
        (240, 256),
        (256, 1),
        (264, 288),
        (288, 304),
        (304, 256),
        (324, 3),
        (400, 464),
        (408, 576),
        (428, 60),
        (464, 12 << 16),
        (472, (8 << 16) + 1),
        (476, 36),
        (512, 528),
        (576, (-1f32).to_bits()),
        (588, 1f32.to_bits()),
        (604, 1f32.to_bits()),
        (636, 1 << 16),
        (640, 2),
    ] {
        b[at..at + 4].copy_from_slice(&value.to_le_bytes())
    }
    let mut scene = Scene::default();
    Mesh(&b).append(&mut scene, 0.)?;
    assert_eq!(scene.triangles.len(), 1);
    assert!(scene.rasterize()?.starts_with(b"\x89PNG"));
    b[640] = 3;
    assert!(Mesh(&b).append(&mut Scene::default(), 0.).is_err());
    b[400..404].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Mesh(&b).append(&mut Scene::default(), 0.).is_err());
    Ok(())
}
