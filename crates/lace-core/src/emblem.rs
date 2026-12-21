//! Curated original mathematical Bézier lace emblems (5 Rabbit crests + celestial & botanical motifs).
//!
//! Designed natively for `fill-rule="evenodd"` so pierced inner eyelets, eyes, and fluffy tails
//! render identically across filled embroidery, stroked bobbin thread, and CSS mask silhouettes.

use std::f64::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::path::{Affine2, BezierPath, Vec2};

/// Built-in original Bézier emblem kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum EmblemKind {
	/// Seated upright-ear rabbit crest with pierced eye & fluffy round tail (`立ち耳兎`).
	#[default]
	RabbitUpright,
	/// Sweet lop-ear rabbit silhouette (`垂れ耳兎`).
	RabbitLop,
	/// Plump short round-ear rabbit silhouette (`丸耳兎`).
	RabbitRound,
	/// Dynamic leaping side-profile rabbit (`跳び兎`).
	RabbitLeap,
	/// Rear-facing seated rabbit showing twin ears & pierced cotton tail (`後ろ姿と丸尾`).
	RabbitTail,
	/// Crescent moon cradling a 4-point star pearl (`月相と星`).
	MoonPhase,
	/// Baroque scalloped acanthus leaf with central vein eyelet (`アカンサス唐草`).
	AcanthusLeaf,
	/// Three-lobed fleur-de-lis lace petal (`百合花弁`).
	FleurPetal,
	/// Layered scalloped camellia rosette (`椿ロゼット`).
	CamelliaRosette,
}

impl EmblemKind {
	pub const ALL: [Self; 9] = [
		Self::RabbitUpright,
		Self::RabbitLop,
		Self::RabbitRound,
		Self::RabbitLeap,
		Self::RabbitTail,
		Self::MoonPhase,
		Self::AcanthusLeaf,
		Self::FleurPetal,
		Self::CamelliaRosette,
	];

	/// Generates the canonical centered ~100-unit Bézier contour for this emblem.
	#[must_use]
	pub fn build_path(self) -> BezierPath {
		let raw = match self {
			Self::RabbitUpright => build_rabbit_upright(),
			Self::RabbitLop => build_rabbit_lop(),
			Self::RabbitRound => build_rabbit_round(),
			Self::RabbitLeap => build_rabbit_leap(),
			Self::RabbitTail => build_rabbit_tail(),
			Self::MoonPhase => build_moon_phase(),
			Self::AcanthusLeaf => build_acanthus_leaf(),
			Self::FleurPetal => build_fleur_petal(),
			Self::CamelliaRosette => build_camellia_rosette(),
		};
		raw.centered_and_fitted(96.0)
	}
}

fn build_rabbit_upright() -> BezierPath {
	let mut p = BezierPath::new();
	// Outer silhouette: seated side-profile rabbit facing right, twin upright ears & round tail
	p.move_to(14.0, -14.0);
	// Front upright ear
	p.cubic_to(18.0, -34.0, 14.0, -54.0, 6.0, -56.0);
	p.cubic_to(0.0, -57.0, -3.0, -40.0, 1.0, -22.0);
	// Back slightly tilted ear
	p.cubic_to(-6.0, -38.0, -15.0, -51.0, -21.0, -49.0);
	p.cubic_to(-26.0, -47.0, -21.0, -30.0, -10.0, -15.0);
	// Nape & rounded back
	p.cubic_to(-24.0, -6.0, -34.0, 12.0, -30.0, 28.0);
	// Fluffy round tail on left
	p.cubic_to(-41.0, 26.0, -46.0, 37.0, -38.0, 44.0);
	p.cubic_to(-32.0, 48.0, -24.0, 46.0, -20.0, 45.0);
	// Base & tucked front paws
	p.line_to(20.0, 45.0);
	p.cubic_to(27.0, 45.0, 29.0, 39.0, 22.0, 36.0);
	// Chest & cheek/nose
	p.cubic_to(25.0, 24.0, 22.0, 12.0, 17.0, 6.0);
	p.cubic_to(27.0, 4.0, 31.0, -4.0, 26.0, -10.0);
	p.cubic_to(23.0, -14.0, 18.0, -15.0, 14.0, -14.0);
	p.close();

	// Pierced lace eye + inner ear + tail pearl (evenodd holes)
	p.add_circle(18.5, -6.5, 2.8);
	p.add_ellipse(7.0, -38.0, 2.2, 9.0);
	p.add_circle(-34.5, 36.0, 3.6);
	p
}

fn build_rabbit_lop() -> BezierPath {
	let mut p = BezierPath::new();
	// Front-three-quarter sweet lop-eared rabbit with draping ears
	p.move_to(0.0, -34.0);
	// Crown to right cheek & right draping lop ear
	p.cubic_to(13.0, -34.0, 22.0, -25.0, 23.0, -14.0);
	p.cubic_to(33.0, -8.0, 38.0, 10.0, 32.0, 22.0);
	p.cubic_to(28.0, 28.0, 22.0, 23.0, 21.0, 11.0);
	// Right body & paw
	p.cubic_to(25.0, 24.0, 24.0, 40.0, 15.0, 44.0);
	p.line_to(-15.0, 44.0);
	p.cubic_to(-24.0, 40.0, -25.0, 24.0, -21.0, 11.0);
	// Left draping lop ear
	p.cubic_to(-22.0, 23.0, -28.0, 28.0, -32.0, 22.0);
	p.cubic_to(-38.0, 10.0, -33.0, -8.0, -23.0, -14.0);
	p.cubic_to(-22.0, -25.0, -13.0, -34.0, 0.0, -34.0);
	p.close();

	// Pierced eyes & heart-shaped chest eyelet
	p.add_circle(-8.0, -16.0, 2.7);
	p.add_circle(8.0, -16.0, 2.7);
	p.add_ellipse(0.0, 18.0, 6.0, 9.0);
	p
}

fn build_rabbit_round() -> BezierPath {
	let mut p = BezierPath::new();
	// Plump Netherland-style round rabbit with short rounded twin ears
	p.move_to(0.0, -26.0);
	// Right short rounded ear
	p.cubic_to(3.0, -42.0, 14.0, -45.0, 17.0, -36.0);
	p.cubic_to(19.0, -30.0, 16.0, -22.0, 13.0, -18.0);
	// Chubby right cheek & round body
	p.cubic_to(26.0, -11.0, 34.0, 8.0, 30.0, 27.0);
	p.cubic_to(26.0, 40.0, 14.0, 45.0, 0.0, 45.0);
	p.cubic_to(-14.0, 45.0, -26.0, 40.0, -30.0, 27.0);
	p.cubic_to(-34.0, 8.0, -26.0, -11.0, -13.0, -18.0);
	// Left short rounded ear
	p.cubic_to(-16.0, -22.0, -19.0, -30.0, -17.0, -36.0);
	p.cubic_to(-14.0, -45.0, -3.0, -42.0, 0.0, -26.0);
	p.close();

	p.add_circle(-8.5, -6.0, 2.8);
	p.add_circle(8.5, -6.0, 2.8);
	p.add_circle(0.0, 22.0, 6.5);
	p
}

fn build_rabbit_leap() -> BezierPath {
	let mut p = BezierPath::new();
	// Dynamic leaping rabbit bounding right-upward
	p.move_to(22.0, -14.0);
	// Swept-back ears
	p.cubic_to(8.0, -24.0, -8.0, -36.0, -14.0, -33.0);
	p.cubic_to(-18.0, -30.0, -6.0, -18.0, 7.0, -11.0);
	// Arched back
	p.cubic_to(-10.0, -12.0, -28.0, -4.0, -36.0, 10.0);
	// Tail
	p.cubic_to(-46.0, 8.0, -49.0, 18.0, -40.0, 22.0);
	// Outstretched hind leg
	p.cubic_to(-44.0, 31.0, -48.0, 40.0, -42.0, 43.0);
	p.cubic_to(-36.0, 45.0, -25.0, 33.0, -18.0, 23.0);
	// Belly & extended forepaws
	p.cubic_to(-4.0, 22.0, 10.0, 18.0, 19.0, 12.0);
	p.cubic_to(30.0, 18.0, 42.0, 22.0, 45.0, 17.0);
	p.cubic_to(47.0, 13.0, 36.0, 6.0, 26.0, 3.0);
	// Nose & head
	p.cubic_to(36.0, 0.0, 40.0, -8.0, 33.0, -13.0);
	p.cubic_to(29.0, -16.0, 25.0, -15.0, 22.0, -14.0);
	p.close();

	p.add_circle(27.0, -7.5, 2.5);
	p.add_ellipse(-10.0, 5.0, 8.0, 4.5);
	p
}

fn build_rabbit_tail() -> BezierPath {
	let mut p = BezierPath::new();
	// Rear-view seated rabbit with twin upright ears and prominent pierced cotton tail
	p.move_to(0.0, -24.0);
	// Right ear
	p.cubic_to(4.0, -44.0, 13.0, -55.0, 18.0, -52.0);
	p.cubic_to(23.0, -49.0, 18.0, -30.0, 11.0, -16.0);
	// Head & plump pear-shaped back
	p.cubic_to(18.0, -10.0, 20.0, -1.0, 16.0, 6.0);
	p.cubic_to(30.0, 15.0, 34.0, 35.0, 22.0, 45.0);
	p.line_to(-22.0, 45.0);
	p.cubic_to(-34.0, 35.0, -30.0, 15.0, -16.0, 6.0);
	p.cubic_to(-20.0, -1.0, -18.0, -10.0, -11.0, -16.0);
	// Left ear
	p.cubic_to(-18.0, -30.0, -23.0, -49.0, -18.0, -52.0);
	p.cubic_to(-13.0, -55.0, -4.0, -44.0, 0.0, -24.0);
	p.close();

	// Fluffy cotton tail cutout + central pearl ring (creates white/lacy tail medallion!)
	p.add_circle(0.0, 31.0, 11.5);
	p.add_circle(0.0, 31.0, 5.2);
	p
}

fn build_moon_phase() -> BezierPath {
	let mut p = BezierPath::new();
	// Outer crescent arc + inner offset crescent arc
	let r_out = 44.0;
	let r_in = 35.0;
	let a_start = -PI * 0.72;
	let a_end = PI * 0.72;
	p.add_arc(0.0, 0.0, r_out, a_start, a_end, true);
	let tip_low = Vec2::new(r_out * a_end.cos(), r_out * a_end.sin());
	let cx_in = 15.5;
	let in_end = (tip_low.y).atan2(tip_low.x - cx_in);
	let tip_high = Vec2::new(r_out * a_start.cos(), r_out * a_start.sin());
	let in_start = (tip_high.y).atan2(tip_high.x - cx_in);
	p.add_arc(cx_in, 0.0, r_in, in_end, in_start, false);
	p.close();

	// 4-point star pearl nestled inside the crescent
	let sx = 16.0;
	let sr_outer = 13.0;
	let sr_inner = 3.8;
	for i in 0..8 {
		let ang = f64::from(i) * PI * 0.25;
		let rad = if i % 2 == 0 { sr_outer } else { sr_inner };
		let x = sx + rad * ang.cos();
		let y = rad * ang.sin();
		if i == 0 {
			p.move_to(x, y);
		} else {
			p.line_to(x, y);
		}
	}
	p.close();
	p
}

fn build_acanthus_leaf() -> BezierPath {
	let mut p = BezierPath::new();
	p.move_to(0.0, -48.0);
	p.cubic_to(14.0, -38.0, 26.0, -24.0, 18.0, -14.0);
	p.cubic_to(32.0, -10.0, 36.0, 6.0, 22.0, 14.0);
	p.cubic_to(34.0, 22.0, 28.0, 38.0, 10.0, 42.0);
	p.cubic_to(4.0, 45.0, 2.0, 48.0, 0.0, 48.0);
	p.cubic_to(-2.0, 48.0, -4.0, 45.0, -10.0, 42.0);
	p.cubic_to(-28.0, 38.0, -34.0, 22.0, -22.0, 14.0);
	p.cubic_to(-36.0, 6.0, -32.0, -10.0, -18.0, -14.0);
	p.cubic_to(-26.0, -24.0, -14.0, -38.0, 0.0, -48.0);
	p.close();

	// Central midrib teardrop eyelets
	p.add_ellipse(0.0, -18.0, 3.6, 9.5);
	p.add_ellipse(0.0, 6.0, 4.5, 10.5);
	p.add_circle(0.0, 28.0, 4.0);
	p
}

fn build_fleur_petal() -> BezierPath {
	let mut p = BezierPath::new();
	// Central spear petal
	p.move_to(0.0, -48.0);
	p.cubic_to(16.0, -30.0, 18.0, -6.0, 6.0, 16.0);
	// Right curled side scroll
	p.cubic_to(18.0, -4.0, 38.0, -8.0, 42.0, 8.0);
	p.cubic_to(45.0, 22.0, 28.0, 30.0, 18.0, 22.0);
	p.cubic_to(12.0, 28.0, 10.0, 38.0, 14.0, 46.0);
	p.line_to(-14.0, 46.0);
	p.cubic_to(-10.0, 38.0, -12.0, 28.0, -18.0, 22.0);
	// Left curled side scroll
	p.cubic_to(-28.0, 30.0, -45.0, 22.0, -42.0, 8.0);
	p.cubic_to(-38.0, -8.0, -18.0, -4.0, -6.0, 16.0);
	p.cubic_to(-18.0, -6.0, -16.0, -30.0, 0.0, -48.0);
	p.close();

	// Collar band & eyelet
	p.add_ellipse(0.0, -16.0, 4.2, 12.0);
	p.add_circle(27.0, 12.0, 4.5);
	p.add_circle(-27.0, 12.0, 4.5);
	p
}

fn build_camellia_rosette() -> BezierPath {
	let mut p = BezierPath::new();
	let petals = 6_usize;
	let mut single = BezierPath::new();
	single.move_to(0.0, -8.0);
	single.cubic_to(16.0, -20.0, 22.0, -44.0, 0.0, -47.0);
	single.cubic_to(-22.0, -44.0, -16.0, -20.0, 0.0, -8.0);
	single.close();
	single.add_ellipse(0.0, -30.0, 3.8, 7.5);

	for i in 0..petals {
		let ang = (i as f64) * TAU / (petals as f64);
		p.append_transformed(&single, Affine2::rotate(ang));
	}
	p.add_circle(0.0, 0.0, 7.5);
	p
}
