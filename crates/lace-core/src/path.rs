//! Pure 2D Bézier path geometry, affine transforms, exact bounding boxes, and safe SVG `<path d>` codec.

use std::f64::consts::{PI, TAU};
use std::fmt::Write as _;

/// Maximum allowed commands when parsing user-supplied SVG `<path d>` strings.
pub const MAX_CUSTOM_PATH_COMMANDS: usize = 8192;

/// 2D point or vector in canonical SVG coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec2 {
	pub x: f64,
	pub y: f64,
}

impl Vec2 {
	#[must_use]
	pub const fn new(x: f64, y: f64) -> Self {
		Self { x, y }
	}

	#[must_use]
	pub fn lerp(self, other: Self, t: f64) -> Self {
		Self {
			x: self.x + (other.x - self.x) * t,
			y: self.y + (other.y - self.y) * t,
		}
	}

	#[must_use]
	pub fn is_finite(self) -> bool {
		self.x.is_finite() && self.y.is_finite()
	}
}

/// Axis-aligned 2D bounding box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BBox {
	pub min_x: f64,
	pub min_y: f64,
	pub max_x: f64,
	pub max_y: f64,
}

impl BBox {
	#[must_use]
	pub const fn from_point(p: Vec2) -> Self {
		Self {
			min_x: p.x,
			min_y: p.y,
			max_x: p.x,
			max_y: p.y,
		}
	}

	pub fn include(&mut self, p: Vec2) {
		if p.is_finite() {
			self.min_x = self.min_x.min(p.x);
			self.min_y = self.min_y.min(p.y);
			self.max_x = self.max_x.max(p.x);
			self.max_y = self.max_y.max(p.y);
		}
	}

	#[must_use]
	pub fn union(mut self, other: Self) -> Self {
		self.min_x = self.min_x.min(other.min_x);
		self.min_y = self.min_y.min(other.min_y);
		self.max_x = self.max_x.max(other.max_x);
		self.max_y = self.max_y.max(other.max_y);
		self
	}

	#[must_use]
	pub fn width(self) -> f64 {
		(self.max_x - self.min_x).max(0.0)
	}

	#[must_use]
	pub fn height(self) -> f64 {
		(self.max_y - self.min_y).max(0.0)
	}

	#[must_use]
	pub fn center(self) -> Vec2 {
		Vec2::new(f64::midpoint(self.min_x, self.max_x), f64::midpoint(self.min_y, self.max_y))
	}
}

/// 2D affine transform `[a, b, c, d, tx, ty]` mapping `(x, y) -> (a*x + c*y + tx, b*x + d*y + ty)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine2 {
	pub a: f64,
	pub b: f64,
	pub c: f64,
	pub d: f64,
	pub tx: f64,
	pub ty: f64,
}

impl Default for Affine2 {
	fn default() -> Self {
		Self::IDENTITY
	}
}

impl Affine2 {
	pub const IDENTITY: Self = Self {
		a: 1.0,
		b: 0.0,
		c: 0.0,
		d: 1.0,
		tx: 0.0,
		ty: 0.0,
	};

	#[must_use]
	pub const fn translate(tx: f64, ty: f64) -> Self {
		Self {
			a: 1.0,
			b: 0.0,
			c: 0.0,
			d: 1.0,
			tx,
			ty,
		}
	}

	#[must_use]
	pub const fn scale(sx: f64, sy: f64) -> Self {
		Self {
			a: sx,
			b: 0.0,
			c: 0.0,
			d: sy,
			tx: 0.0,
			ty: 0.0,
		}
	}

	#[must_use]
	pub fn rotate(rad: f64) -> Self {
		let (s, c) = rad.sin_cos();
		Self {
			a: c,
			b: s,
			c: -s,
			d: c,
			tx: 0.0,
			ty: 0.0,
		}
	}

	#[must_use]
	pub fn skew_x(deg: f64) -> Self {
		let t = deg.to_radians().tan();
		Self {
			a: 1.0,
			b: 0.0,
			c: t,
			d: 1.0,
			tx: 0.0,
			ty: 0.0,
		}
	}

	/// Returns `self * rhs` (apply `rhs` first, then `self`).
	#[must_use]
	pub fn then(self, after: Self) -> Self {
		Self {
			a: after.a * self.a + after.c * self.b,
			b: after.b * self.a + after.d * self.b,
			c: after.a * self.c + after.c * self.d,
			d: after.b * self.c + after.d * self.d,
			tx: after.a * self.tx + after.c * self.ty + after.tx,
			ty: after.b * self.tx + after.d * self.ty + after.ty,
		}
	}

	#[must_use]
	pub fn apply(self, p: Vec2) -> Vec2 {
		Vec2::new(self.a * p.x + self.c * p.y + self.tx, self.b * p.x + self.d * p.y + self.ty)
	}
}

/// 2D Bézier contour command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCmd {
	MoveTo(Vec2),
	LineTo(Vec2),
	QuadTo(Vec2, Vec2),
	CubicTo(Vec2, Vec2, Vec2),
	Close,
}

/// Multi-contour 2D Bézier path.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BezierPath {
	pub cmds: Vec<PathCmd>,
}

impl BezierPath {
	#[must_use]
	pub const fn new() -> Self {
		Self { cmds: Vec::new() }
	}

	#[must_use]
	pub fn with_capacity(cap: usize) -> Self {
		Self {
			cmds: Vec::with_capacity(cap),
		}
	}

	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.cmds.is_empty()
	}

	pub fn move_to(&mut self, x: f64, y: f64) {
		self.cmds.push(PathCmd::MoveTo(Vec2::new(x, y)));
	}

	pub fn line_to(&mut self, x: f64, y: f64) {
		self.cmds.push(PathCmd::LineTo(Vec2::new(x, y)));
	}

	pub fn quad_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
		self.cmds.push(PathCmd::QuadTo(Vec2::new(cx, cy), Vec2::new(x, y)));
	}

	pub fn cubic_to(&mut self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) {
		self.cmds
			.push(PathCmd::CubicTo(Vec2::new(c1x, c1y), Vec2::new(c2x, c2y), Vec2::new(x, y)));
	}

	pub fn close(&mut self) {
		self.cmds.push(PathCmd::Close);
	}

	pub fn append(&mut self, other: &Self) {
		self.cmds.extend_from_slice(&other.cmds);
	}

	pub fn append_transformed(&mut self, other: &Self, m: Affine2) {
		self.cmds.reserve(other.cmds.len());
		for &cmd in &other.cmds {
			let mapped = match cmd {
				PathCmd::MoveTo(p) => PathCmd::MoveTo(m.apply(p)),
				PathCmd::LineTo(p) => PathCmd::LineTo(m.apply(p)),
				PathCmd::QuadTo(c, p) => PathCmd::QuadTo(m.apply(c), m.apply(p)),
				PathCmd::CubicTo(c1, c2, p) => PathCmd::CubicTo(m.apply(c1), m.apply(c2), m.apply(p)),
				PathCmd::Close => PathCmd::Close,
			};
			self.cmds.push(mapped);
		}
	}

	#[must_use]
	pub fn transformed(&self, m: Affine2) -> Self {
		let mut out = Self::with_capacity(self.cmds.len());
		out.append_transformed(self, m);
		out
	}

	/// Computes the exact analytical bounding box of all Bézier segments.
	#[must_use]
	pub fn bounds(&self) -> Option<BBox> {
		let mut bbox: Option<BBox> = None;
		let mut cur = Vec2::default();
		let mut start = Vec2::default();
		let mut has_cur = false;

		let mut include = |p: Vec2| {
			if let Some(b) = &mut bbox {
				b.include(p);
			} else if p.is_finite() {
				bbox = Some(BBox::from_point(p));
			}
		};

		for &cmd in &self.cmds {
			match cmd {
				PathCmd::MoveTo(p) => {
					cur = p;
					start = p;
					has_cur = true;
					include(p);
				}
				PathCmd::LineTo(p) => {
					if !has_cur {
						cur = p;
						start = p;
						has_cur = true;
					}
					include(cur);
					include(p);
					cur = p;
				}
				PathCmd::QuadTo(c, p) => {
					if !has_cur {
						cur = c;
						start = c;
						has_cur = true;
					}
					include(cur);
					include(p);
					for t in quad_extrema_1d(cur.x, c.x, p.x) {
						include(eval_quad(cur, c, p, t));
					}
					for t in quad_extrema_1d(cur.y, c.y, p.y) {
						include(eval_quad(cur, c, p, t));
					}
					cur = p;
				}
				PathCmd::CubicTo(c1, c2, p) => {
					if !has_cur {
						cur = c1;
						start = c1;
						has_cur = true;
					}
					include(cur);
					include(p);
					for t in cubic_extrema_1d(cur.x, c1.x, c2.x, p.x) {
						include(eval_cubic(cur, c1, c2, p, t));
					}
					for t in cubic_extrema_1d(cur.y, c1.y, c2.y, p.y) {
						include(eval_cubic(cur, c1, c2, p, t));
					}
					cur = p;
				}
				PathCmd::Close => {
					cur = start;
				}
			}
		}
		bbox
	}

	/// Centers the path at `(0, 0)` and uniformly scales its largest dimension to `target_span`.
	#[must_use]
	pub fn centered_and_fitted(&self, target_span: f64) -> Self {
		let Some(b) = self.bounds() else {
			return self.clone();
		};
		let span = b.width().max(b.height());
		if span <= 1e-9 {
			return self.clone();
		}
		let c = b.center();
		let s = target_span / span;
		let m = Affine2::translate(-c.x, -c.y).then(Affine2::scale(s, s));
		self.transformed(m)
	}

	/// Adds an exact 4-segment cubic Bézier ellipse centered at `(cx, cy)`.
	pub fn add_ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64) {
		const K: f64 = 0.552_284_749_830_793_6;
		let kx = rx * K;
		let ky = ry * K;
		self.move_to(cx + rx, cy);
		self.cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
		self.cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
		self.cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
		self.cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
		self.close();
	}

	pub fn add_circle(&mut self, cx: f64, cy: f64, r: f64) {
		self.add_ellipse(cx, cy, r, r);
	}

	/// Appends a circular arc from `a0` to `a1` (radians) centered at `(cx, cy)`.
	pub fn add_arc(&mut self, cx: f64, cy: f64, r: f64, a0: f64, a1: f64, move_first: bool) {
		let total = a1 - a0;
		let segs = ((total.abs() / (PI * 0.5)).ceil() as usize).max(1);
		let step = total / (segs as f64);
		let k = (4.0 / 3.0) * (step * 0.25).tan();

		for i in 0..segs {
			let t0 = a0 + (i as f64) * step;
			let t1 = t0 + step;
			let (s0, c0) = t0.sin_cos();
			let (s1, c1) = t1.sin_cos();
			let p0 = Vec2::new(cx + r * c0, cy + r * s0);
			let p3 = Vec2::new(cx + r * c1, cy + r * s1);
			let p1 = Vec2::new(p0.x - k * r * s0, p0.y + k * r * c0);
			let p2 = Vec2::new(p3.x + k * r * s1, p3.y - k * r * c1);
			if i == 0 && move_first {
				self.move_to(p0.x, p0.y);
			}
			self.cubic_to(p1.x, p1.y, p2.x, p2.y, p3.x, p3.y);
		}
	}

	/// Converts a closed loop of sampled points into a smooth $C^1$ Catmull-Rom cubic Bézier contour.
	#[must_use]
	pub fn from_smooth_closed(pts: &[Vec2]) -> Self {
		let n = pts.len();
		if n < 3 {
			return Self::new();
		}
		let mut path = Self::with_capacity(n + 2);
		path.move_to(pts[0].x, pts[0].y);
		for i in 0..n {
			let p0 = pts[(i + n - 1) % n];
			let p1 = pts[i];
			let p2 = pts[(i + 1) % n];
			let p3 = pts[(i + 2) % n];
			let c1 = Vec2::new(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
			let c2 = Vec2::new(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
			path.cubic_to(c1.x, c1.y, c2.x, c2.y, p2.x, p2.y);
		}
		path.close();
		path
	}

	/// Converts an open sequence of sampled points into a smooth $C^1$ Catmull-Rom cubic Bézier path.
	#[must_use]
	pub fn from_smooth_open(pts: &[Vec2]) -> Self {
		let n = pts.len();
		if n < 2 {
			return Self::new();
		}
		let mut path = Self::with_capacity(n + 1);
		path.move_to(pts[0].x, pts[0].y);
		if n == 2 {
			path.line_to(pts[1].x, pts[1].y);
			return path;
		}
		for i in 0..(n - 1) {
			let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
			let p1 = pts[i];
			let p2 = pts[i + 1];
			let p3 = if i + 2 < n { pts[i + 2] } else { pts[n - 1] };
			let c1 = Vec2::new(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
			let c2 = Vec2::new(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
			path.cubic_to(c1.x, c1.y, c2.x, c2.y, p2.x, p2.y);
		}
		path
	}

	/// Serializes the path into compact, bounded-precision SVG `d` syntax.
	#[must_use]
	pub fn to_svg_d(&self, decimals: u8) -> String {
		let mut out = String::with_capacity(self.cmds.len() * 22);
		let prec = usize::from(decimals.min(4));
		for (idx, &cmd) in self.cmds.iter().enumerate() {
			if idx > 0 {
				out.push(' ');
			}
			match cmd {
				PathCmd::MoveTo(p) => {
					out.push('M');
					write_coord(&mut out, p.x, prec);
					out.push(' ');
					write_coord(&mut out, p.y, prec);
				}
				PathCmd::LineTo(p) => {
					out.push('L');
					write_coord(&mut out, p.x, prec);
					out.push(' ');
					write_coord(&mut out, p.y, prec);
				}
				PathCmd::QuadTo(c, p) => {
					out.push('Q');
					write_coord(&mut out, c.x, prec);
					out.push(' ');
					write_coord(&mut out, c.y, prec);
					out.push(' ');
					write_coord(&mut out, p.x, prec);
					out.push(' ');
					write_coord(&mut out, p.y, prec);
				}
				PathCmd::CubicTo(c1, c2, p) => {
					out.push('C');
					write_coord(&mut out, c1.x, prec);
					out.push(' ');
					write_coord(&mut out, c1.y, prec);
					out.push(' ');
					write_coord(&mut out, c2.x, prec);
					out.push(' ');
					write_coord(&mut out, c2.y, prec);
					out.push(' ');
					write_coord(&mut out, p.x, prec);
					out.push(' ');
					write_coord(&mut out, p.y, prec);
				}
				PathCmd::Close => out.push('Z'),
			}
		}
		out
	}

	/// Safely parses an SVG `<path d="...">` string (or extracts `d="..."` from a `<path>` tag)
	/// into validated finite 2D Bézier commands, stripping all external DOM/attributes/scripts.
	///
	/// # Errors
	/// Returns a human-readable validation error if syntax is invalid, command count exceeds
	/// [`MAX_CUSTOM_PATH_COMMANDS`], or coordinates are non-finite.
	pub fn parse_svg_d(raw: &str) -> Result<Self, String> {
		let trimmed = raw.trim();
		if trimmed.is_empty() {
			return Err("SVG path data is empty.".to_string());
		}
		if trimmed.len() > 262_144 {
			return Err("SVG path data exceeds 256 KB safety limit.".to_string());
		}
		let d_body = extract_d_attribute_if_tag(trimmed)?;
		let mut scanner = PathScanner::new(d_body);
		let mut path = Self::new();

		let mut cur = Vec2::default();
		let mut start = Vec2::default();
		let mut prev_cubic_ctrl: Option<Vec2> = None;
		let mut prev_quad_ctrl: Option<Vec2> = None;
		let mut cmd_char: Option<char> = None;

		while !scanner.is_eof() {
			if let Some(c) = scanner.next_command() {
				cmd_char = Some(c);
			} else if cmd_char.is_none() {
				return Err("Expected SVG path command letter (M, L, C, Q, A, Z...).".to_string());
			}
			let op = cmd_char.ok_or_else(|| "Missing SVG path command.".to_string())?;
			if path.cmds.len() >= MAX_CUSTOM_PATH_COMMANDS {
				return Err(format!("SVG path exceeds {MAX_CUSTOM_PATH_COMMANDS} commands."));
			}

			match op {
				'M' | 'm' => {
					let mut x = scanner.next_number()?;
					let mut y = scanner.next_number()?;
					if op == 'm' {
						x += cur.x;
						y += cur.y;
					}
					cur = checked_vec2(x, y)?;
					start = cur;
					path.cmds.push(PathCmd::MoveTo(cur));
					prev_cubic_ctrl = None;
					prev_quad_ctrl = None;
					cmd_char = Some(if op == 'm' { 'l' } else { 'L' });
				}
				'L' | 'l' => {
					let mut x = scanner.next_number()?;
					let mut y = scanner.next_number()?;
					if op == 'l' {
						x += cur.x;
						y += cur.y;
					}
					cur = checked_vec2(x, y)?;
					path.cmds.push(PathCmd::LineTo(cur));
					prev_cubic_ctrl = None;
					prev_quad_ctrl = None;
				}
				'H' | 'h' => {
					let mut x = scanner.next_number()?;
					if op == 'h' {
						x += cur.x;
					}
					cur = checked_vec2(x, cur.y)?;
					path.cmds.push(PathCmd::LineTo(cur));
					prev_cubic_ctrl = None;
					prev_quad_ctrl = None;
				}
				'V' | 'v' => {
					let mut y = scanner.next_number()?;
					if op == 'v' {
						y += cur.y;
					}
					cur = checked_vec2(cur.x, y)?;
					path.cmds.push(PathCmd::LineTo(cur));
					prev_cubic_ctrl = None;
					prev_quad_ctrl = None;
				}
				'Q' | 'q' => {
					let (mut cx, mut cy) = (scanner.next_number()?, scanner.next_number()?);
					let (mut x, mut y) = (scanner.next_number()?, scanner.next_number()?);
					if op == 'q' {
						cx += cur.x;
						cy += cur.y;
						x += cur.x;
						y += cur.y;
					}
					let ctrl = checked_vec2(cx, cy)?;
					let end = checked_vec2(x, y)?;
					path.cmds.push(PathCmd::QuadTo(ctrl, end));
					prev_quad_ctrl = Some(ctrl);
					prev_cubic_ctrl = None;
					cur = end;
				}
				'T' | 't' => {
					let (mut x, mut y) = (scanner.next_number()?, scanner.next_number()?);
					if op == 't' {
						x += cur.x;
						y += cur.y;
					}
					let ctrl = prev_quad_ctrl.map_or(cur, |p| Vec2::new(2.0 * cur.x - p.x, 2.0 * cur.y - p.y));
					let end = checked_vec2(x, y)?;
					path.cmds.push(PathCmd::QuadTo(ctrl, end));
					prev_quad_ctrl = Some(ctrl);
					prev_cubic_ctrl = None;
					cur = end;
				}
				'C' | 'c' => {
					let (mut c1x, mut c1y) = (scanner.next_number()?, scanner.next_number()?);
					let (mut c2x, mut c2y) = (scanner.next_number()?, scanner.next_number()?);
					let (mut x, mut y) = (scanner.next_number()?, scanner.next_number()?);
					if op == 'c' {
						c1x += cur.x;
						c1y += cur.y;
						c2x += cur.x;
						c2y += cur.y;
						x += cur.x;
						y += cur.y;
					}
					let c1 = checked_vec2(c1x, c1y)?;
					let c2 = checked_vec2(c2x, c2y)?;
					let end = checked_vec2(x, y)?;
					path.cmds.push(PathCmd::CubicTo(c1, c2, end));
					prev_cubic_ctrl = Some(c2);
					prev_quad_ctrl = None;
					cur = end;
				}
				'S' | 's' => {
					let (mut c2x, mut c2y) = (scanner.next_number()?, scanner.next_number()?);
					let (mut x, mut y) = (scanner.next_number()?, scanner.next_number()?);
					if op == 's' {
						c2x += cur.x;
						c2y += cur.y;
						x += cur.x;
						y += cur.y;
					}
					let c1 = prev_cubic_ctrl.map_or(cur, |p| Vec2::new(2.0 * cur.x - p.x, 2.0 * cur.y - p.y));
					let c2 = checked_vec2(c2x, c2y)?;
					let end = checked_vec2(x, y)?;
					path.cmds.push(PathCmd::CubicTo(c1, c2, end));
					prev_cubic_ctrl = Some(c2);
					prev_quad_ctrl = None;
					cur = end;
				}
				'A' | 'a' => {
					let rx = scanner.next_number()?.abs();
					let ry = scanner.next_number()?.abs();
					let x_rot = scanner.next_number()?;
					let large_arc = scanner.next_flag()?;
					let sweep = scanner.next_flag()?;
					let (mut x, mut y) = (scanner.next_number()?, scanner.next_number()?);
					if op == 'a' {
						x += cur.x;
						y += cur.y;
					}
					let end = checked_vec2(x, y)?;
					svg_arc_to_cubics(&mut path, cur, end, rx, ry, x_rot, large_arc, sweep);
					prev_cubic_ctrl = None;
					prev_quad_ctrl = None;
					cur = end;
				}
				'Z' | 'z' => {
					path.cmds.push(PathCmd::Close);
					cur = start;
					prev_cubic_ctrl = None;
					prev_quad_ctrl = None;
					cmd_char = None;
				}
				other => return Err(format!("Unsupported SVG path command: '{other}'.")),
			}
		}

		if path.is_empty() {
			return Err("SVG path produced zero geometry commands.".to_string());
		}
		Ok(path)
	}
}

fn checked_vec2(x: f64, y: f64) -> Result<Vec2, String> {
	if !x.is_finite() || !y.is_finite() || x.abs() > 1e7 || y.abs() > 1e7 {
		return Err("Coordinate out of finite bounds.".to_string());
	}
	Ok(Vec2::new(x, y))
}

fn extract_d_attribute_if_tag(s: &str) -> Result<&str, String> {
	if !s.contains('<') {
		return Ok(s);
	}
	let bytes = s.as_bytes();
	let mut i = 0;
	while i < bytes.len() {
		if bytes[i] == b'd' && i > 0 && bytes[i - 1].is_ascii_whitespace() {
			let mut j = i + 1;
			while j < bytes.len() && bytes[j].is_ascii_whitespace() {
				j += 1;
			}
			if j < bytes.len() && bytes[j] == b'=' {
				j += 1;
				while j < bytes.len() && bytes[j].is_ascii_whitespace() {
					j += 1;
				}
				if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
					let quote = bytes[j];
					let start = j + 1;
					if let Some(rel_end) = bytes[start..].iter().position(|&b| b == quote) {
						return Ok(&s[start..(start + rel_end)]);
					}
				}
			}
		}
		i += 1;
	}
	Err("Found XML/HTML markup without a valid `<path d=\"...\">` attribute.".to_string())
}

struct PathScanner<'a> {
	bytes: &'a [u8],
	pos: usize,
}

impl<'a> PathScanner<'a> {
	const fn new(src: &'a str) -> Self {
		Self {
			bytes: src.as_bytes(),
			pos: 0,
		}
	}

	fn skip_ws_and_commas(&mut self) {
		while self.pos < self.bytes.len() {
			let b = self.bytes[self.pos];
			if b.is_ascii_whitespace() || b == b',' {
				self.pos += 1;
			} else {
				break;
			}
		}
	}

	fn is_eof(&mut self) -> bool {
		self.skip_ws_and_commas();
		self.pos >= self.bytes.len()
	}

	fn next_command(&mut self) -> Option<char> {
		self.skip_ws_and_commas();
		if self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
			let c = self.bytes[self.pos] as char;
			self.pos += 1;
			Some(c)
		} else {
			None
		}
	}

	fn next_flag(&mut self) -> Result<bool, String> {
		self.skip_ws_and_commas();
		if self.pos >= self.bytes.len() {
			return Err("Unexpected end of path while reading arc flag.".to_string());
		}
		match self.bytes[self.pos] {
			b'0' => {
				self.pos += 1;
				Ok(false)
			}
			b'1' => {
				self.pos += 1;
				Ok(true)
			}
			_ => Err("Invalid SVG arc flag (expected 0 or 1).".to_string()),
		}
	}

	fn next_number(&mut self) -> Result<f64, String> {
		self.skip_ws_and_commas();
		let start = self.pos;
		if start >= self.bytes.len() {
			return Err("Unexpected end of SVG path number.".to_string());
		}
		if matches!(self.bytes[self.pos], b'+' | b'-') {
			self.pos += 1;
		}
		let mut saw_digit = false;
		while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
			self.pos += 1;
			saw_digit = true;
		}
		if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
			self.pos += 1;
			while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
				self.pos += 1;
				saw_digit = true;
			}
		}
		if !saw_digit {
			return Err("Invalid number in SVG path.".to_string());
		}
		if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
			self.pos += 1;
			if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
				self.pos += 1;
			}
			let exp_start = self.pos;
			while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
				self.pos += 1;
			}
			if self.pos == exp_start {
				return Err("Invalid exponent in SVG path number.".to_string());
			}
		}
		let token = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "Invalid UTF-8 in path.")?;
		token.parse::<f64>().map_err(|_| "Failed to parse SVG path number.".to_string())
	}
}

#[allow(clippy::too_many_arguments)]
fn svg_arc_to_cubics(path: &mut BezierPath, p1: Vec2, p2: Vec2, mut rx: f64, mut ry: f64, phi_deg: f64, large_arc: bool, sweep: bool) {
	if (p1.x - p2.x).abs() < 1e-9 && (p1.y - p2.y).abs() < 1e-9 {
		return;
	}
	if rx < 1e-9 || ry < 1e-9 {
		path.cmds.push(PathCmd::LineTo(p2));
		return;
	}
	let phi = phi_deg.to_radians();
	let (sin_phi, cos_phi) = phi.sin_cos();
	let dx2 = (p1.x - p2.x) * 0.5;
	let dy2 = (p1.y - p2.y) * 0.5;
	let x1p = cos_phi * dx2 + sin_phi * dy2;
	let y1p = -sin_phi * dx2 + cos_phi * dy2;

	let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
	if lam > 1.0 {
		let s = lam.sqrt();
		rx *= s;
		ry *= s;
	}
	let rx2 = rx * rx;
	let ry2 = ry * ry;
	let x1p2 = x1p * x1p;
	let y1p2 = y1p * y1p;

	let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
	let den = rx2 * y1p2 + ry2 * x1p2;
	let sign = if large_arc == sweep { -1.0 } else { 1.0 };
	let coef = if den > 1e-12 { sign * (num / den).sqrt() } else { 0.0 };
	let cxp = coef * (rx * y1p / ry);
	let cyp = coef * (-ry * x1p / rx);

	let cx = cos_phi * cxp - sin_phi * cyp + f64::midpoint(p1.x, p2.x);
	let cy = sin_phi * cxp + cos_phi * cyp + f64::midpoint(p1.y, p2.y);

	let ux = (x1p - cxp) / rx;
	let uy = (y1p - cyp) / ry;
	let vx = (-x1p - cxp) / rx;
	let vy = (-y1p - cyp) / ry;

	let theta1 = uy.atan2(ux);
	let mut dtheta = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
	if !sweep && dtheta > 0.0 {
		dtheta -= TAU;
	} else if sweep && dtheta < 0.0 {
		dtheta += TAU;
	}

	let segs = ((dtheta.abs() / (PI * 0.5)).ceil() as usize).max(1);
	let step = dtheta / (segs as f64);
	let k = (4.0 / 3.0) * (step * 0.25).tan();

	let map_pt = |ex: f64, ey: f64| -> Vec2 {
		Vec2::new(
			cos_phi * rx * ex - sin_phi * ry * ey + cx,
			sin_phi * rx * ex + cos_phi * ry * ey + cy,
		)
	};
	let map_vec = |ex: f64, ey: f64| -> Vec2 { Vec2::new(cos_phi * rx * ex - sin_phi * ry * ey, sin_phi * rx * ex + cos_phi * ry * ey) };

	for i in 0..segs {
		let t0 = theta1 + (i as f64) * step;
		let t1 = t0 + step;
		let (s0, c0) = t0.sin_cos();
		let (s1, c1) = t1.sin_cos();
		let q0 = map_pt(c0, s0);
		let q3 = map_pt(c1, s1);
		let d0 = map_vec(-s0, c0);
		let d1 = map_vec(-s1, c1);
		let c1p = Vec2::new(q0.x + k * d0.x, q0.y + k * d0.y);
		let c2p = Vec2::new(q3.x - k * d1.x, q3.y - k * d1.y);
		path.cmds.push(PathCmd::CubicTo(c1p, c2p, q3));
	}
}

fn write_coord(buf: &mut String, val: f64, prec: usize) {
	let exp = i32::try_from(prec).unwrap_or(2);
	let scale = 10_f64.powi(exp);
	let rounded = (val * scale).round() / scale;
	let clean = if rounded.abs() < 0.5 / scale { 0.0 } else { rounded };
	if prec == 0 || (clean - clean.round()).abs() < 1e-9 {
		let _ = write!(buf, "{clean:.0}");
	} else {
		let s = format!("{clean:.prec$}");
		let trimmed = s.trim_end_matches('0').trim_end_matches('.');
		buf.push_str(trimmed);
	}
}

fn eval_quad(p0: Vec2, p1: Vec2, p2: Vec2, t: f64) -> Vec2 {
	let u = 1.0 - t;
	Vec2::new(
		u * u * p0.x + 2.0 * u * t * p1.x + t * t * p2.x,
		u * u * p0.y + 2.0 * u * t * p1.y + t * t * p2.y,
	)
}

fn eval_cubic(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f64) -> Vec2 {
	let u = 1.0 - t;
	let u2 = u * u;
	let t2 = t * t;
	Vec2::new(
		u2 * u * p0.x + 3.0 * u2 * t * p1.x + 3.0 * u * t2 * p2.x + t2 * t * p3.x,
		u2 * u * p0.y + 3.0 * u2 * t * p1.y + 3.0 * u * t2 * p2.y + t2 * t * p3.y,
	)
}

fn quad_extrema_1d(p0: f64, p1: f64, p2: f64) -> Vec<f64> {
	let denom = p0 - 2.0 * p1 + p2;
	if denom.abs() < 1e-12 {
		return Vec::new();
	}
	let t = (p0 - p1) / denom;
	if t > 0.0 && t < 1.0 { vec![t] } else { Vec::new() }
}

fn cubic_extrema_1d(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
	let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
	let b = 2.0 * (p0 - 2.0 * p1 + p2);
	let c = p1 - p0;
	let mut roots = Vec::new();
	if a.abs() < 1e-12 {
		if b.abs() > 1e-12 {
			let t = -c / b;
			if t > 0.0 && t < 1.0 {
				roots.push(t);
			}
		}
		return roots;
	}
	let disc = b * b - 4.0 * a * c;
	if disc >= 0.0 {
		let sq = disc.sqrt();
		for t in [(-b - sq) / (2.0 * a), (-b + sq) / (2.0 * a)] {
			if t > 0.0 && t < 1.0 {
				roots.push(t);
			}
		}
	}
	roots
}
