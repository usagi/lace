//! Procedural 3D try-on meshes and pure-Rust matrix math (zero `unsafe`, zero `bytemuck`).

use std::f32::consts::TAU;

/// 3D garment try-on mesh shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeshShape {
	#[default]
	Cylinder,
	Frill,
	Plane,
}

impl MeshShape {
	/// Parses a UI shape key (`"cylinder"`, `"frill"`, or `"plane"`).
	#[must_use]
	pub fn parse(raw: &str) -> Self {
		match raw {
			"frill" => Self::Frill,
			"plane" => Self::Plane,
			_ => Self::Cylinder,
		}
	}
}

/// Matte tone for the lightweight procedural try-on mannequin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MannequinTone {
	#[default]
	Torso,
	Skin,
}

fn srgb_to_linear(c: f32) -> f32 {
	if c <= 0.040_45 {
		c / 12.92
	} else {
		((c + 0.055) / 1.055).powf(2.4)
	}
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
	let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

impl MannequinTone {
	/// Parses a UI tone key (`"torso"` or `"skin"`).
	#[must_use]
	pub fn parse(raw: &str) -> Self {
		match raw {
			"skin" => Self::Skin,
			_ => Self::Torso,
		}
	}

	/// Returns linear-space RGB for sRGB-target WebGPU rendering.
	#[must_use]
	pub fn linear_rgb(self) -> [f32; 3] {
		let srgb = match self {
			Self::Torso => [0x3f_u8, 0x3a_u8, 0x47_u8],
			Self::Skin => [0xd4_u8, 0xb3_u8, 0xa3_u8],
		};
		[
			srgb_to_linear(f32::from(srgb[0]) / 255.0),
			srgb_to_linear(f32::from(srgb[1]) / 255.0),
			srgb_to_linear(f32::from(srgb[2]) / 255.0),
		]
	}
}

/// Raw vertex and index byte buffers ready for GPU upload (`pos3, norm3, tan3, uv2`).
pub struct MeshData {
	pub vertex_bytes: Vec<u8>,
	pub index_bytes: Vec<u8>,
	pub index_count: u32,
}

/// Byte stride of a single interleaved vertex (`11 × f32 = 44` bytes).
pub const VERTEX_STRIDE: u64 = 11 * 4;

fn push_vertex(out: &mut Vec<u8>, vals: [f32; 11]) {
	for v in vals {
		out.extend_from_slice(&v.to_le_bytes());
	}
}

fn push_indices(out: &mut Vec<u8>, indices: &[u16]) {
	for &idx in indices {
		out.extend_from_slice(&idx.to_le_bytes());
	}
}

/// Builds an open vertical cylinder (sleeve / thigh-high sock) with seamless U wrap.
#[must_use]
pub fn build_cylinder_mesh() -> MeshData {
	let segs_u: u16 = 72;
	let segs_v: u16 = 12;
	let radius = 0.85_f32;
	let height = 1.05_f32;

	let mut vertex_bytes = Vec::with_capacity(usize::from(segs_u + 1) * usize::from(segs_v + 1) * (VERTEX_STRIDE as usize));
	let mut indices = Vec::with_capacity(usize::from(segs_u) * usize::from(segs_v) * 6);

	for iv in 0..=segs_v {
		let v = f32::from(iv) / f32::from(segs_v);
		let y = (0.5 - v) * height;
		for iu in 0..=segs_u {
			let u = f32::from(iu) / f32::from(segs_u);
			let theta = u * TAU;
			let (sin_t, cos_t) = theta.sin_cos();
			push_vertex(
				&mut vertex_bytes,
				[radius * sin_t, y, radius * cos_t, sin_t, 0.0, cos_t, cos_t, 0.0, -sin_t, u, v],
			);
		}
	}

	let row = segs_u + 1;
	for iv in 0..segs_v {
		for iu in 0..segs_u {
			let a = iv * row + iu;
			let b = a + 1;
			let c = a + row;
			let d = c + 1;
			indices.extend_from_slice(&[a, c, b, b, c, d]);
		}
	}

	let mut index_bytes = Vec::with_capacity(indices.len() * 2);
	push_indices(&mut index_bytes, &indices);
	let index_count = u32::try_from(indices.len()).unwrap_or(0);
	MeshData {
		vertex_bytes,
		index_bytes,
		index_count,
	}
}

/// Builds a flared sinusoidal pleated skirt-hem frill mesh.
#[must_use]
pub fn build_frill_mesh() -> MeshData {
	let segs_u: u16 = 96;
	let segs_v: u16 = 14;
	let waves = 10.0_f32;

	let mut vertex_bytes = Vec::with_capacity(usize::from(segs_u + 1) * usize::from(segs_v + 1) * (VERTEX_STRIDE as usize));
	let mut indices = Vec::with_capacity(usize::from(segs_u) * usize::from(segs_v) * 6);

	for iv in 0..=segs_v {
		let v = f32::from(iv) / f32::from(segs_v);
		let y = (0.5 - v) * 1.02;
		let flare = 0.62 + 0.42 * v;
		let amp = 0.02 + 0.14 * v * v;
		for iu in 0..=segs_u {
			let u = f32::from(iu) / f32::from(segs_u);
			let theta = u * TAU;
			let (sw, cw) = (waves * theta).sin_cos();
			let rad = flare + amp * sw;
			let dr_dtheta = amp * waves * cw;
			let (sin_t, cos_t) = theta.sin_cos();
			let tx = dr_dtheta * sin_t + rad * cos_t;
			let tz = dr_dtheta * cos_t - rad * sin_t;
			let t_len = tx.hypot(tz).max(1.0e-5);
			let nx = -tz / t_len;
			let nz = tx / t_len;
			push_vertex(
				&mut vertex_bytes,
				[rad * sin_t, y, rad * cos_t, nx, 0.25 * v, nz, tx / t_len, 0.0, tz / t_len, u, v],
			);
		}
	}

	let row = segs_u + 1;
	for iv in 0..segs_v {
		for iu in 0..segs_u {
			let a = iv * row + iu;
			let b = a + 1;
			let c = a + row;
			let d = c + 1;
			indices.extend_from_slice(&[a, c, b, b, c, d]);
		}
	}

	let mut index_bytes = Vec::with_capacity(indices.len() * 2);
	push_indices(&mut index_bytes, &indices);
	let index_count = u32::try_from(indices.len()).unwrap_or(0);
	MeshData {
		vertex_bytes,
		index_bytes,
		index_count,
	}
}

/// Builds a flat cloth/frame plane for Doily & Frame relief inspection.
#[must_use]
pub fn build_plane_mesh() -> MeshData {
	let hw = 0.95_f32;
	let hh = 0.95_f32;
	let mut vertex_bytes = Vec::with_capacity(4 * (VERTEX_STRIDE as usize));
	push_vertex(&mut vertex_bytes, [-hw, hh, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
	push_vertex(&mut vertex_bytes, [hw, hh, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0]);
	push_vertex(&mut vertex_bytes, [-hw, -hh, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
	push_vertex(&mut vertex_bytes, [hw, -hh, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0]);

	let indices: [u16; 6] = [0, 2, 1, 1, 2, 3];
	let mut index_bytes = Vec::with_capacity(indices.len() * 2);
	push_indices(&mut index_bytes, &indices);
	MeshData {
		vertex_bytes,
		index_bytes,
		index_count: 6,
	}
}

/// Builds a tapered inner limb mannequin inside the lace cylinder (`r = 0.815 -> 0.765`, soft edge fade).
#[must_use]
pub fn build_cylinder_mannequin_mesh() -> MeshData {
	let segs_u: u16 = 64;
	let segs_v: u16 = 18;
	let height = 1.52_f32;
	let r_top = 0.815_f32;
	let r_bot = 0.765_f32;
	let ny = (r_top - r_bot) / height;
	let n_norm = 1.0_f32.hypot(ny);
	let nr = 1.0 / n_norm;
	let ny = -ny / n_norm;

	let mut vertex_bytes = Vec::with_capacity(usize::from(segs_u + 1) * usize::from(segs_v + 1) * (VERTEX_STRIDE as usize));
	let mut indices = Vec::with_capacity(usize::from(segs_u) * usize::from(segs_v) * 6);

	for iv in 0..=segs_v {
		let v = f32::from(iv) / f32::from(segs_v);
		let y = (0.5 - v) * height;
		let radius = r_top + (r_bot - r_top) * v;
		let edge_fade = smoothstep(0.0, 0.16, v) * smoothstep(0.0, 0.16, 1.0 - v);
		for iu in 0..=segs_u {
			let u = f32::from(iu) / f32::from(segs_u);
			let (sin_t, cos_t) = (u * TAU).sin_cos();
			push_vertex(
				&mut vertex_bytes,
				[
					radius * sin_t,
					y,
					radius * cos_t,
					nr * sin_t,
					ny,
					nr * cos_t,
					cos_t,
					0.0,
					-sin_t,
					1.0,
					edge_fade,
				],
			);
		}
	}

	let row = segs_u + 1;
	for iv in 0..segs_v {
		for iu in 0..segs_u {
			let a = iv * row + iu;
			let b = a + 1;
			let c = a + row;
			let d = c + 1;
			indices.extend_from_slice(&[a, c, b, b, c, d]);
		}
	}

	let mut index_bytes = Vec::with_capacity(indices.len() * 2);
	push_indices(&mut index_bytes, &indices);
	let index_count = u32::try_from(indices.len()).unwrap_or(0);
	MeshData {
		vertex_bytes,
		index_bytes,
		index_count,
	}
}

/// Builds a smooth flared inner underskirt cone tucked strictly inside the frill troughs.
#[must_use]
pub fn build_frill_mannequin_mesh() -> MeshData {
	let segs_u: u16 = 64;
	let segs_v: u16 = 16;
	let y_top = 0.70_f32;
	let y_bot = -0.34_f32;
	let height = y_top - y_bot;
	let r_top = 0.50_f32;
	let r_bot = 0.78_f32;
	let slope = (r_bot - r_top) / height;
	let n_norm = 1.0_f32.hypot(slope);
	let nr = 1.0 / n_norm;
	let ny = slope / n_norm;

	let mut vertex_bytes = Vec::with_capacity(usize::from(segs_u + 1) * usize::from(segs_v + 1) * (VERTEX_STRIDE as usize));
	let mut indices = Vec::with_capacity(usize::from(segs_u) * usize::from(segs_v) * 6);

	for iv in 0..=segs_v {
		let v = f32::from(iv) / f32::from(segs_v);
		let y = y_top - v * height;
		let radius = r_top + (r_bot - r_top) * v;
		let edge_fade = smoothstep(0.0, 0.22, v) * smoothstep(0.0, 0.03, 1.0 - v);
		for iu in 0..=segs_u {
			let u = f32::from(iu) / f32::from(segs_u);
			let (sin_t, cos_t) = (u * TAU).sin_cos();
			push_vertex(
				&mut vertex_bytes,
				[
					radius * sin_t,
					y,
					radius * cos_t,
					nr * sin_t,
					ny,
					nr * cos_t,
					cos_t,
					0.0,
					-sin_t,
					1.0,
					edge_fade,
				],
			);
		}
	}

	let row = segs_u + 1;
	for iv in 0..segs_v {
		for iu in 0..segs_u {
			let a = iv * row + iu;
			let b = a + 1;
			let c = a + row;
			let d = c + 1;
			indices.extend_from_slice(&[a, c, b, b, c, d]);
		}
	}

	let mut index_bytes = Vec::with_capacity(indices.len() * 2);
	push_indices(&mut index_bytes, &indices);
	let index_count = u32::try_from(indices.len()).unwrap_or(0);
	MeshData {
		vertex_bytes,
		index_bytes,
		index_count,
	}
}

/// Builds a double-sided matte backing cloth slightly behind the lace plane (`z = -0.022 / -0.026`).
#[must_use]
pub fn build_plane_mannequin_mesh() -> MeshData {
	let hw = 1.04_f32;
	let hh = 1.04_f32;
	let mut vertex_bytes = Vec::with_capacity(8 * (VERTEX_STRIDE as usize));
	// Front (+Z)
	push_vertex(&mut vertex_bytes, [-hw, hh, -0.022, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0]);
	push_vertex(&mut vertex_bytes, [hw, hh, -0.022, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0]);
	push_vertex(&mut vertex_bytes, [-hw, -hh, -0.022, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0]);
	push_vertex(&mut vertex_bytes, [hw, -hh, -0.022, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0]);
	// Back (-Z)
	push_vertex(&mut vertex_bytes, [-hw, hh, -0.026, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, 1.0, 1.0]);
	push_vertex(&mut vertex_bytes, [hw, hh, -0.026, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, 1.0, 1.0]);
	push_vertex(&mut vertex_bytes, [-hw, -hh, -0.026, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, 1.0, 1.0]);
	push_vertex(&mut vertex_bytes, [hw, -hh, -0.026, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, 1.0, 1.0]);

	let indices: [u16; 12] = [0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6];
	let mut index_bytes = Vec::with_capacity(indices.len() * 2);
	push_indices(&mut index_bytes, &indices);
	MeshData {
		vertex_bytes,
		index_bytes,
		index_count: 12,
	}
}

/// Column-major 4×4 matrix multiplication.
#[must_use]
pub fn mat4_mul(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
	let mut out = [0.0_f32; 16];
	for col in 0..4 {
		for row in 0..4 {
			out[col * 4 + row] =
				a[row] * b[col * 4] + a[4 + row] * b[col * 4 + 1] + a[8 + row] * b[col * 4 + 2] + a[12 + row] * b[col * 4 + 3];
		}
	}
	out
}

/// Right-handed perspective matrix targeting WebGPU/wgpu `[0, 1]` clip Z.
#[must_use]
pub fn mat4_perspective(fov_rad: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
	let f = 1.0 / (fov_rad * 0.5).tan();
	let nf = 1.0 / (near - far);
	[
		f / aspect.max(0.1),
		0.0,
		0.0,
		0.0,
		0.0,
		f,
		0.0,
		0.0,
		0.0,
		0.0,
		far * nf,
		-1.0,
		0.0,
		0.0,
		far * near * nf,
		0.0,
	]
}

#[must_use]
pub fn mat4_rot_y(rad: f32) -> [f32; 16] {
	let (s, c) = rad.sin_cos();
	[c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}

#[must_use]
pub fn mat4_rot_x(rad: f32) -> [f32; 16] {
	let (s, c) = rad.sin_cos();
	[1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}

#[must_use]
pub const fn mat4_translate(x: f32, y: f32, z: f32) -> [f32; 16] {
	[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
}

/// Serializes uniform struct matching `shader.wgsl` (`192` bytes).
#[must_use]
pub fn uniforms_to_bytes(
	mvp: [f32; 16],
	model: [f32; 16],
	light_dir: [f32; 3],
	cam_pos: [f32; 3],
	uv_scale: [f32; 2],
	mannequin_rgba: [f32; 4],
) -> Vec<u8> {
	let mut out = Vec::with_capacity(192);
	for v in mvp {
		out.extend_from_slice(&v.to_le_bytes());
	}
	for v in model {
		out.extend_from_slice(&v.to_le_bytes());
	}
	for v in [light_dir[0], light_dir[1], light_dir[2], 0.0] {
		out.extend_from_slice(&v.to_le_bytes());
	}
	for v in [cam_pos[0], cam_pos[1], cam_pos[2], 0.0] {
		out.extend_from_slice(&v.to_le_bytes());
	}
	for v in [uv_scale[0], uv_scale[1], 0.0, 0.0] {
		out.extend_from_slice(&v.to_le_bytes());
	}
	for v in mannequin_rgba {
		out.extend_from_slice(&v.to_le_bytes());
	}
	out
}

/// Parses `#RRGGBB` into normalized `[r, g, b]` in `0.0..=1.0`.
#[must_use]
pub fn hex_to_rgb_f64(hex: &str) -> [f64; 3] {
	let clean = hex.trim().trim_start_matches('#');
	if clean.len() != 6 {
		return [0.063, 0.094, 0.161];
	}
	let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(0x10);
	let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(0x18);
	let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(0x29);
	[f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0]
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn procedural_meshes_have_valid_indices_and_finite_vertices() {
		for mesh in [
			build_cylinder_mesh(),
			build_frill_mesh(),
			build_plane_mesh(),
			build_cylinder_mannequin_mesh(),
			build_frill_mannequin_mesh(),
			build_plane_mannequin_mesh(),
		] {
			assert_eq!(mesh.vertex_bytes.len() % (VERTEX_STRIDE as usize), 0);
			assert_eq!(mesh.index_bytes.len(), (mesh.index_count as usize) * 2);
			assert!(mesh.index_count >= 6);
			let vert_count = mesh.vertex_bytes.len() / (VERTEX_STRIDE as usize);
			for chunk in mesh.vertex_bytes.as_chunks::<4>().0 {
				let val = f32::from_le_bytes(*chunk);
				assert!(val.is_finite(), "non-finite vertex component: {val}");
			}
			for chunk in mesh.index_bytes.as_chunks::<2>().0 {
				let idx = usize::from(u16::from_le_bytes(*chunk));
				assert!(idx < vert_count, "index out of bounds: {idx} >= {vert_count}");
			}
		}
	}

	#[test]
	fn matrix_and_uniform_serialization_match_wgsl_layout() {
		let proj = mat4_perspective(40.0_f32.to_radians(), 1.5, 0.1, 20.0);
		let model = mat4_mul(mat4_rot_x(0.2), mat4_rot_y(0.3));
		let mvp = mat4_mul(proj, mat4_mul(mat4_translate(0.0, 0.0, -3.15), model));
		let torso = MannequinTone::parse("torso").linear_rgb();
		let skin = MannequinTone::parse("skin").linear_rgb();
		assert!(skin[0] > torso[0] && skin.iter().all(|c| (0.0..=1.0).contains(c)));
		let bytes = uniforms_to_bytes(
			mvp,
			model,
			[0.5, 0.5, 0.7],
			[0.0, 0.0, 3.15],
			[4.0, 1.0],
			[torso[0], torso[1], torso[2], 0.55],
		);
		assert_eq!(bytes.len(), 192);
		let rgb = hex_to_rgb_f64("#101829");
		assert!((rgb[0] - 16.0 / 255.0).abs() < 1e-6);
	}
}
