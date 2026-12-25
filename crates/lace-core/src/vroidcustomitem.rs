//! Pure-safe-Rust `VRoid` Studio `.vroidcustomitem` (ZIP + `v1customitem` protobuf + 2048×2048 RGBA PNG) builder.
//!
//! Verified against `VRoid` Studio 2.18.0 (`N00` base model) for `Socks`, `InnerTop`, and `InnerBottom`
//! `Common.Editable.SkinOverlay` items over `MergeKey.Texture.N00_Body_Skin`.

use std::io::Write;

use flate2::Compression;
use flate2::write::DeflateEncoder;
use serde::{Deserialize, Serialize};

use crate::unitypackage::{crc32_ieee, encode_png_rgba};

const VROID_CANVAS_SIZE: u32 = 2048;
const VROID_THUMB_SIZE: u32 = 256;
const THUMB_BG: [u8; 4] = [0x10, 0x18, 0x29, 0xff];

/// `VRoid` Studio `N00` clothing overlay category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VroidClothingSlot {
	#[default]
	Socks,
	InnerTop,
	InnerBottom,
}

/// Ready-to-wear UV placement preset on the 2048×2048 `N00_Body_Skin` texture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VroidPlacementPreset {
	#[default]
	SocksThigh,
	SocksKnee,
	SocksCalf,
	SocksAnkle,
	#[serde(rename = "innertop-collar")]
	InnerTopCollar,
	#[serde(rename = "innertop-waist")]
	InnerTopWaist,
	#[serde(rename = "innertop-chest-medallion")]
	InnerTopChestMedallion,
	#[serde(rename = "innerbottom-waist")]
	InnerBottomWaist,
}

impl VroidPlacementPreset {
	/// Target `VRoid` Studio clothing slot.
	#[must_use]
	pub const fn slot(self) -> VroidClothingSlot {
		match self {
			Self::SocksThigh | Self::SocksKnee | Self::SocksCalf | Self::SocksAnkle => VroidClothingSlot::Socks,
			Self::InnerTopCollar | Self::InnerTopWaist | Self::InnerTopChestMedallion => VroidClothingSlot::InnerTop,
			Self::InnerBottomWaist => VroidClothingSlot::InnerBottom,
		}
	}

	/// Whether this preset places a single centered motif instead of a horizontal tiled band.
	#[must_use]
	pub const fn is_medallion(self) -> bool {
		matches!(self, Self::InnerTopChestMedallion)
	}

	/// Default target rectangle `(x0, y0, width, height)` in 2048×2048 UV space.
	#[must_use]
	pub const fn default_band(self) -> (u32, u32, u32, u32) {
		match self {
			Self::SocksThigh => (0, 1220, 2048, 200),
			Self::SocksKnee => (0, 1410, 2048, 180),
			Self::SocksCalf => (0, 1560, 2048, 200),
			Self::SocksAnkle => (0, 1800, 2048, 150),
			Self::InnerTopCollar => (0, 220, 2048, 200),
			Self::InnerTopWaist => (0, 620, 2048, 200),
			Self::InnerTopChestMedallion => (794, 280, 460, 460),
			Self::InnerBottomWaist => (0, 990, 2048, 240),
		}
	}
}

/// Options controlling `.vroidcustomitem` generation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VroidCustomItemOptions {
	pub slug: String,
	pub display_name: String,
	#[serde(default)]
	pub placement: VroidPlacementPreset,
	#[serde(default = "default_repeat_x")]
	pub repeat_x: u32,
	#[serde(default)]
	pub y_offset_px: i32,
	#[serde(default)]
	pub x_offset_px: i32,
	#[serde(default = "default_band_scale")]
	pub band_scale: f32,
}

const fn default_repeat_x() -> u32 {
	6
}

const fn default_band_scale() -> f32 {
	1.0
}

#[derive(Clone, Copy)]
struct SlotDescriptor {
	group_type_id: &'static str,
	group_label_key: &'static str,
	group_display: &'static str,
	item_type_id: &'static str,
	item_tag: Option<&'static str>,
	orig_group_res: &'static str,
	orig_group_init_id: &'static str,
	orig_group_rev: &'static str,
	orig_item_res: &'static str,
	orig_item_init_id: &'static str,
	orig_item_rev: &'static str,
	template_id: &'static str,
	z_order: u64,
	include_foot_override: bool,
	include_flag_4: bool,
	layer_name: &'static str,
}

const fn slot_descriptor(slot: VroidClothingSlot) -> SlotDescriptor {
	match slot {
		VroidClothingSlot::Socks => SlotDescriptor {
			group_type_id: "TransferableGroupType.N00.Level1.Socks",
			group_label_key: "Model.N00.TransferableGroup.Level1.Socks",
			group_display: "Socks",
			item_type_id: "TransferableType.N00.Socks",
			item_tag: Some("socks"),
			orig_group_res: "pixiv/VRoid/Clothing/Socks/N00/Initial_001/TransferableGroupType.N00.Level1.Socks.transferablegroup",
			orig_group_init_id: "InitialId-8d1031d758e34b9c82596551b70a7829",
			orig_group_rev: "5dcc5867cca2405586a46c72e640aa59",
			orig_item_res: "pixiv/VRoid/Clothing/Socks/N00/Initial_001/TransferableType.N00.Socks.transferable",
			orig_item_init_id: "InitialId-c86920d5fae14fffaf354c5101a2e5ef",
			orig_item_rev: "7cc0d6c24245443d9fc74f91cbe9e501",
			template_id: "Template_a6b3cc7706c4e150bbab7cfe3942deabcadb6a35",
			z_order: 1000,
			include_foot_override: true,
			include_flag_4: true,
			layer_name: "UNLace Socks Overlay",
		},
		VroidClothingSlot::InnerTop => SlotDescriptor {
			group_type_id: "TransferableGroupType.N00.Level1.InnerTop",
			group_label_key: "Model.N00.TransferableGroup.Level1.InnerTop",
			group_display: "InnerTop",
			item_type_id: "TransferableType.N00.InnerTop",
			item_tag: None,
			orig_group_res: "pixiv/VRoid/Clothing/InnerTop/N00/Preset_F/TransferableGroupType.N00.Level1.InnerTop.transferablegroup",
			orig_group_init_id: "InitialId-35619a332f19434abd47ff37be782aa7",
			orig_group_rev: "5f4a17a1f13f4374bb2ed26866a9eeea",
			orig_item_res: "pixiv/VRoid/Clothing/InnerTop/N00/Preset_F/TransferableType.N00.InnerTop.transferable",
			orig_item_init_id: "InitialId-e9264da7aabe486dab47e14dd2ec3bd7",
			orig_item_rev: "ee766e5ffd574641be3e91d90dc610ec",
			template_id: "Template_b437a20b523288e19855271dac8b9e10960286bf",
			z_order: 750,
			include_foot_override: false,
			include_flag_4: false,
			layer_name: "UNLace InnerTop Overlay",
		},
		VroidClothingSlot::InnerBottom => SlotDescriptor {
			group_type_id: "TransferableGroupType.N00.Level1.InnerBottom",
			group_label_key: "Model.N00.TransferableGroup.Level1.InnerBottom",
			group_display: "InnerBottom",
			item_type_id: "TransferableType.N00.InnerBottom",
			item_tag: Some("lingule"),
			orig_group_res: "pixiv/VRoid/Clothing/InnerBottom/N00/Default/TransferableGroupType.N00.Level1.InnerBottom.transferablegroup",
			orig_group_init_id: "InitialId-383f02eaf954455ca8da44a1f6023110",
			orig_group_rev: "d46789aba9d641eabce2036178ba5a77",
			orig_item_res: "pixiv/VRoid/Clothing/InnerBottom/N00/Default/TransferableType.N00.InnerBottom.transferable",
			orig_item_init_id: "InitialId-802f2827323c41e9bfed7f1214ea8c0d",
			orig_item_rev: "bbf5b684926f4c1f891fd5fcc8dbfe14",
			template_id: "Template_9b6eaf9c8644a1ba3ef6f69aded8909d6aa3f81d",
			z_order: 600,
			include_foot_override: false,
			include_flag_4: true,
			layer_name: "UNLace InnerBottom Overlay",
		},
	}
}

fn fnv1a_64_bytes(prefix: &str, data: &[u8]) -> u64 {
	let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
	for byte in prefix.bytes().chain(data.iter().copied()) {
		hash ^= u64::from(byte);
		hash = hash.wrapping_mul(0x0100_0000_01b3);
	}
	hash
}

fn fnv1a_64(prefix: &str, key: &str) -> u64 {
	fnv1a_64_bytes(prefix, key.as_bytes())
}

fn det_hex32(key: &str) -> String {
	let hi = fnv1a_64("unlace:vroid:hi:", key);
	let lo = fnv1a_64("unlace:vroid:lo:", key);
	format!("{hi:016x}{lo:016x}")
}

fn det_hex40(key: &str) -> String {
	let part_a = fnv1a_64("unlace:vroid:p0:", key);
	let part_b = fnv1a_64("unlace:vroid:p1:", key);
	let part_c = fnv1a_64("unlace:vroid:p2:", key);
	format!("{part_a:016x}{part_b:016x}{:08x}", part_c as u32)
}

fn sanitize_slug(raw: &str) -> String {
	let mut out = String::new();
	let mut prev_dash = false;
	for ch in raw.chars() {
		let lower = ch.to_ascii_lowercase();
		if lower.is_ascii_alphanumeric() {
			out.push(lower);
			prev_dash = false;
		} else if !prev_dash && !out.is_empty() {
			out.push('-');
			prev_dash = true;
		}
	}
	let trimmed = out.trim_end_matches('-');
	if trimmed.is_empty() {
		"lace-design".to_string()
	} else {
		trimmed.chars().take(48).collect()
	}
}

/// Minimal protobuf wire-format buffer writer.
struct PbBuf {
	buf: Vec<u8>,
}

impl PbBuf {
	const fn new() -> Self {
		Self { buf: Vec::new() }
	}

	fn push_varint_raw(&mut self, mut value: u64) {
		loop {
			let low = (value & 0x7f) as u8;
			value >>= 7;
			if value == 0 {
				self.buf.push(low);
				break;
			}
			self.buf.push(low | 0x80);
		}
	}

	fn varint(&mut self, field: u32, value: u64) {
		self.push_varint_raw(u64::from(field) << 3);
		self.push_varint_raw(value);
	}

	fn bytes(&mut self, field: u32, data: &[u8]) {
		self.push_varint_raw((u64::from(field) << 3) | 2);
		self.push_varint_raw(data.len() as u64);
		self.buf.extend_from_slice(data);
	}

	fn str(&mut self, field: u32, text: &str) {
		self.bytes(field, text.as_bytes());
	}

	fn empty(&mut self, field: u32) {
		self.bytes(field, &[]);
	}

	fn f32(&mut self, field: u32, value: f32) {
		self.push_varint_raw((u64::from(field) << 3) | 5);
		self.buf.extend_from_slice(&value.to_le_bytes());
	}

	fn msg(&mut self, field: u32, build: impl FnOnce(&mut Self)) {
		let mut child = Self::new();
		build(&mut child);
		self.bytes(field, &child.buf);
	}

	fn finish(self) -> Vec<u8> {
		self.buf
	}
}

fn push_global_settings(pb: &mut PbBuf, is_base: bool) {
	pb.msg(5, |global| {
		global.msg(4, |sizes| {
			sizes.f32(1, 8.0);
			sizes.f32(2, 12.0);
			sizes.f32(3, 10.0);
			sizes.f32(4, 10.0);
		});
		global.msg(5, |sliders| {
			if is_base {
				sliders.msg(1, |s1| {
					s1.f32(2, 0.6);
					s1.f32(5, 25.0);
					s1.f32(6, 100.0);
				});
				sliders.msg(2, |s2| {
					s2.f32(1, -0.8);
					s2.f32(2, 0.9);
					s2.f32(3, 0.08);
					s2.f32(5, 25.0);
					s2.f32(6, 100.0);
				});
				sliders.msg(3, |s3| {
					s3.f32(2, 0.9);
					s3.f32(3, 0.08);
					s3.f32(5, 25.0);
					s3.f32(6, 100.0);
				});
				sliders.msg(4, |s4| {
					s4.f32(2, 0.9);
					s4.f32(5, 25.0);
					s4.f32(6, 100.0);
				});
			} else {
				sliders.msg(1, |s1| {
					s1.f32(1, -0.3);
				});
				sliders.msg(2, |s2| {
					s2.f32(1, -0.9);
					s2.f32(3, 0.08);
				});
				sliders.msg(3, |s3| {
					s3.f32(1, -0.6);
					s3.f32(3, 0.08);
				});
				sliders.msg(4, |s4| {
					s4.f32(2, 0.9);
					s4.f32(5, 25.0);
					s4.f32(6, 100.0);
				});
			}
		});
		// IMPORTANT: VRoidCore.Common.SpecificTypes.Global.FromProtobuf expects field 2 here (not 1).
		global.msg(6, |scale| {
			scale.varint(1, 1);
			scale.msg(2, |f2| f2.f32(1, 100.0));
			scale.msg(3, |f3| f3.f32(1, 100.0));
		});
		global.msg(8, |extra| {
			extra.empty(1);
			extra.empty(2);
		});
		global.empty(10);
	});
}

fn build_basetransferable() -> Vec<u8> {
	let base_uuid = det_hex32("unlace:vroid:base");
	let base_id = format!("{base_uuid}.basetransferable");
	let base_res = format!("Base_{base_id}");
	let init_id = "InitialId-d1ea5d1e3647440ba03af6f353807ace";
	let init_rev = "InitialRevision-ec8cbfe756224699b2a4dd77a768e620";

	let mut pb = PbBuf::new();
	pb.msg(1, |header| {
		header.varint(1, 5);
		header.str(2, &base_id);
		header.str(4, &base_res);
		header.msg(6, |meta| meta.str(4, "Base"));
		header.msg(7, |origin| {
			origin.str(1, &base_res);
			origin.str(2, init_id);
			origin.str(3, init_rev);
		});
	});
	pb.str(2, "TransferableType.Common.Base");
	pb.msg(3, |body| {
		body.empty(1);
		body.empty(2);
		body.empty(3);
		body.msg(4, |f4| {
			f4.msg(1, |inner| inner.empty(2));
			f4.empty(2);
		});
		push_global_settings(body, true);
		body.empty(6);
	});
	pb.varint(4, 2);
	pb.varint(5, 2);
	pb.finish()
}

fn build_transferable_and_group(
	slug: &str,
	slot: VroidClothingSlot,
	canvas_png: &[u8],
) -> (String, Vec<u8>, String, String, String, Vec<u8>) {
	let desc = slot_descriptor(slot);

	let group_uuid = det_hex32(&format!("unlace:vroid:{slug}:group"));
	let group_res_uuid = det_hex32(&format!("unlace:vroid:{slug}:group-res"));
	let group_rev = det_hex32(&format!("unlace:vroid:{slug}:group-rev"));
	let item_uuid = det_hex32(&format!("unlace:vroid:{slug}:item"));
	let item_res_uuid = det_hex32(&format!("unlace:vroid:{slug}:item-res"));
	let layer_uuid = det_hex32(&format!("unlace:vroid:{slug}:layer"));

	let color_pid = det_hex40(&format!("unlace:vroid:{slug}:color"));
	let image_pid = det_hex40(&format!("unlace:vroid:{slug}:image"));
	let tex_pid = det_hex40(&format!("unlace:vroid:{slug}:tex"));
	let merge_pid = det_hex40(&format!("unlace:vroid:{slug}:merge"));
	let target_pid = det_hex40(&format!("unlace:vroid:{slug}:target"));
	let disable_pid = det_hex40(&format!("unlace:vroid:{slug}:disable"));
	let override_pid = det_hex40(&format!("unlace:vroid:{slug}:override"));

	let group_id = format!("user_VRoid_CustomItem_{group_uuid}.transferablegroup");
	let group_resource = format!("user/VRoid/CustomItem/{group_res_uuid}.transferablegroup");
	let item_id = format!("user_VRoid_CustomItem_{item_uuid}.transferable");
	let item_res = format!("user/VRoid/CustomItem/{item_res_uuid}.transferable");

	let mut item_pb = PbBuf::new();
	item_pb.msg(1, |header| {
		header.varint(1, 5);
		header.str(2, &item_id);
		header.str(4, &item_res);
		header.msg(6, |meta| {
			if let Some(tag) = desc.item_tag {
				meta.msg(1, |f1| f1.str(1, tag));
			}
			meta.msg(2, |f2| f2.str(1, "Common.Editable.SkinOverlay"));
			meta.str(4, "Skin Overlay");
		});
		header.msg(7, |origin| {
			origin.str(1, desc.orig_item_res);
			origin.str(2, desc.orig_item_init_id);
			origin.str(3, desc.orig_item_rev);
		});
	});
	item_pb.str(2, desc.item_type_id);
	item_pb.msg(3, |body| {
		body.empty(1);
		body.msg(2, |specifics| {
			specifics.msg(2, |color_def| {
				color_def.str(1, &color_pid);
				color_def.msg(3, |rgba| {
					rgba.f32(1, 0.5);
					rgba.f32(2, 0.5);
					rgba.f32(3, 0.5);
					rgba.f32(4, 1.0);
				});
			});
			specifics.msg(5, |img_def| {
				img_def.str(1, &image_pid);
				img_def.empty(2);
				img_def.msg(6, |canvas| {
					canvas.varint(1, u64::from(VROID_CANVAS_SIZE));
					canvas.varint(2, u64::from(VROID_CANVAS_SIZE));
					canvas.msg(3, |layers| {
						layers.msg(1, |layer| {
							layer.str(1, &layer_uuid);
							layer.str(2, desc.layer_name);
							layer.f32(3, 1.0);
							layer.varint(5, 1);
							layer.msg(7, |blob| blob.bytes(2, canvas_png));
						});
					});
					if desc.include_flag_4 {
						canvas.varint(4, 1);
					}
				});
			});
			specifics.msg(6, |merge_def| {
				merge_def.str(1, &tex_pid);
				merge_def.empty(2);
				merge_def.empty(3);
				merge_def.msg(7, |entry| {
					entry.str(1, &merge_pid);
					entry.varint(2, desc.z_order);
					entry.msg(4, |overlay| {
						overlay.str(1, &image_pid);
						overlay.str(2, &color_pid);
						overlay.varint(3, 12);
						overlay.varint(4, 1);
						overlay.msg(7, |uv| {
							uv.f32(3, 1.0);
							uv.f32(4, 1.0);
						});
						overlay.msg(8, |flag| flag.str(1, &disable_pid));
					});
					entry.msg(8, |tgt| tgt.str(1, &target_pid));
				});
				merge_def.msg(8, |key| key.str(1, "MergeKey.Texture.N00_Body_Skin"));
			});
			specifics.msg(9, |ref_tgt| ref_tgt.str(1, &target_pid));
			specifics.msg(9, |ref_dis| ref_dis.str(1, &disable_pid));
		});
		if desc.include_foot_override {
			body.msg(3, |ovr| {
				ovr.msg(2, |entry| {
					entry.str(1, &override_pid);
					entry.msg(2, |pair| {
						pair.str(1, "MeshOverrideKey.N00.Foot");
						pair.str(2, "MeshOverrideFlag.N00.Socks");
					});
				});
			});
		} else {
			body.empty(3);
		}
		body.msg(4, |f4| {
			f4.msg(1, |inner| inner.empty(2));
			f4.empty(2);
		});
		push_global_settings(body, false);
		body.empty(6);
	});
	item_pb.varint(4, 2);
	item_pb.varint(5, 2);

	let mut group_pb = PbBuf::new();
	group_pb.msg(1, |header| {
		header.varint(1, 5);
		header.str(2, &group_id);
		header.str(4, &group_resource);
		header.msg(6, |meta| {
			meta.msg(2, |label| label.str(1, desc.group_label_key));
			meta.str(4, desc.group_display);
		});
		header.msg(7, |origin| {
			origin.str(1, desc.orig_group_res);
			origin.str(2, desc.orig_group_init_id);
			origin.str(3, desc.orig_group_rev);
		});
	});
	group_pb.str(2, desc.group_type_id);
	group_pb.str(3, "TransferableGroupEditType.N00.Level1.Clothing");
	group_pb.msg(4, |member| member.str(2, &item_id));
	group_pb.msg(5, |bind| {
		bind.str(1, desc.template_id);
		bind.str(2, &item_id);
		bind.msg(9, |params| {
			params.varint(1, 1);
			params.msg(2, |entry| {
				entry.str(1, "Level1Clothing_Overlay_OverlayColor");
				entry.msg(4, |val| val.str(1, &color_pid));
			});
			params.msg(2, |entry| {
				entry.str(1, "Level1Clothing_Overlay_MainImage");
				entry.msg(6, |val| val.str(1, &image_pid));
			});
			params.msg(2, |entry| {
				entry.str(1, "Level1Clothing_Overlay_OverlayColorDisableFlag");
				entry.msg(7, |val| val.str(1, &disable_pid));
			});
		});
	});

	(item_id, item_pb.finish(), group_id, group_resource, group_rev, group_pb.finish())
}

/// Bilinear RGBA sampler (straight/unpremultiplied color blending using alpha weights to avoid dark fringes).
#[allow(clippy::cast_possible_wrap)]
fn sample_bilinear(src: &[u8], src_w: usize, src_h: usize, u_px: f32, v_px: f32, wrap_x: bool) -> [u8; 4] {
	let max_x = src_w.saturating_sub(1);
	let max_y = src_h.saturating_sub(1);

	let x0_f = u_px.floor();
	let y0_f = v_px.floor();
	let fx = u_px - x0_f;
	let fy = v_px - y0_f;

	let map_col = |ix: i32| -> usize {
		if wrap_x {
			ix.rem_euclid(src_w as i32) as usize
		} else {
			ix.clamp(0, max_x as i32) as usize
		}
	};
	let map_row = |iy: i32| -> usize { iy.clamp(0, max_y as i32) as usize };

	let ix0 = x0_f as i32;
	let iy0 = y0_f as i32;
	let xs = [map_col(ix0), map_col(ix0 + 1)];
	let ys = [map_row(iy0), map_row(iy0 + 1)];
	let weights = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];

	let mut acc_r = 0.0_f32;
	let mut acc_g = 0.0_f32;
	let mut acc_b = 0.0_f32;
	let mut acc_a = 0.0_f32;

	for (slot, weight) in weights.iter().enumerate() {
		let sx = xs[slot & 1];
		let sy = ys[slot >> 1];
		let off = (sy * src_w + sx) * 4;
		let sa = f32::from(src[off + 3]) / 255.0;
		let wa = weight * sa;
		acc_r += f32::from(src[off]) * wa;
		acc_g += f32::from(src[off + 1]) * wa;
		acc_b += f32::from(src[off + 2]) * wa;
		acc_a += wa;
	}

	if acc_a <= 1.0e-5 {
		return [0, 0, 0, 0];
	}
	[
		(acc_r / acc_a).round().clamp(0.0, 255.0) as u8,
		(acc_g / acc_a).round().clamp(0.0, 255.0) as u8,
		(acc_b / acc_a).round().clamp(0.0, 255.0) as u8,
		(acc_a * 255.0).round().clamp(0.0, 255.0) as u8,
	]
}

fn blend_over(dst: &mut [u8], src: [u8; 4]) {
	let sa = f32::from(src[3]) / 255.0;
	if sa <= 0.0 {
		return;
	}
	let da = f32::from(dst[3]) / 255.0;
	let out_a = sa + da * (1.0 - sa);
	if out_a <= 1.0e-5 {
		dst.copy_from_slice(&[0, 0, 0, 0]);
		return;
	}
	let inv = out_a.recip();
	dst[0] = ((f32::from(src[0]) * sa + f32::from(dst[0]) * da * (1.0 - sa)) * inv)
		.round()
		.clamp(0.0, 255.0) as u8;
	dst[1] = ((f32::from(src[1]) * sa + f32::from(dst[1]) * da * (1.0 - sa)) * inv)
		.round()
		.clamp(0.0, 255.0) as u8;
	dst[2] = ((f32::from(src[2]) * sa + f32::from(dst[2]) * da * (1.0 - sa)) * inv)
		.round()
		.clamp(0.0, 255.0) as u8;
	dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// Composites source lace RGBA onto a transparent 2048×2048 `N00_Body_Skin` UV canvas
/// with optional horizontal offset (`x_offset_px`) and centered band thickness scaling (`band_scale`).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn composite_vroid_canvas_ex(
	src_rgba: &[u8],
	src_w: u32,
	src_h: u32,
	placement: VroidPlacementPreset,
	repeat_x: u32,
	y_offset_px: i32,
	x_offset_px: i32,
	band_scale: f32,
) -> Vec<u8> {
	let canvas_len = VROID_CANVAS_SIZE as usize;
	let mut dst = vec![0u8; canvas_len * canvas_len * 4];
	let (band_left, band_top, band_w, band_h) = placement.default_band();
	let sw = src_w as usize;
	let sh = src_h as usize;

	let scale_factor = if band_scale.is_finite() { band_scale.clamp(0.4, 2.2) } else { 1.0 };
	let clamped_y = y_offset_px.clamp(-240, 240);
	let clamped_x = x_offset_px.clamp(-512, 512);
	let canvas_i32 = VROID_CANVAS_SIZE.cast_signed();

	let scaled_h = ((band_h as f32 * scale_factor).round() as i32).clamp(24, canvas_i32);
	let y_center = band_top.cast_signed() + (band_h.cast_signed() / 2) + clamped_y;
	let y_origin = y_center - (scaled_h / 2);
	let y_start = y_origin.clamp(0, canvas_i32 - 1) as usize;
	let y_end = (y_origin + scaled_h).clamp(0, canvas_i32) as usize;
	let dst_h = scaled_h.max(1) as f32;

	if placement.is_medallion() {
		let scaled_w = ((band_w as f32 * scale_factor).round() as i32).clamp(24, canvas_i32);
		let x_center = band_left.cast_signed() + (band_w.cast_signed() / 2) + clamped_x;
		let x_origin = x_center - (scaled_w / 2);
		let x_start = x_origin.clamp(0, canvas_i32 - 1) as usize;
		let x_end = (x_origin + scaled_w).clamp(0, canvas_i32) as usize;
		let dst_w = scaled_w.max(1) as f32;

		let scale = (dst_w / src_w as f32).min(dst_h / src_h as f32);
		let fit_w = src_w as f32 * scale;
		let fit_h = src_h as f32 * scale;
		let ox = x_origin as f32 + (dst_w - fit_w) * 0.5;
		let oy = y_origin as f32 + (dst_h - fit_h) * 0.5;

		for dy in y_start..y_end {
			let v = (dy as f32 + 0.5 - oy) / fit_h * src_h as f32 - 0.5;
			if v < -0.5 || v > src_h as f32 - 0.5 {
				continue;
			}
			for dx in x_start..x_end {
				let u = (dx as f32 + 0.5 - ox) / fit_w * src_w as f32 - 0.5;
				if u < -0.5 || u > src_w as f32 - 0.5 {
					continue;
				}
				let px = sample_bilinear(src_rgba, sw, sh, u, v, false);
				if px[3] > 0 {
					let off = (dy * canvas_len + dx) * 4;
					dst[off..off + 4].copy_from_slice(&px);
				}
			}
		}
	} else {
		let x_start = band_left as usize;
		let x_end = (band_left + band_w).min(VROID_CANVAS_SIZE) as usize;
		let dst_w = band_w.max(1) as f32;
		let reps = repeat_x.clamp(1, 16) as f32;
		let x_shift = clamped_x as f32;
		for dy in y_start..y_end {
			let local_y = dy as f32 + 0.5 - y_origin as f32;
			let v = (local_y / dst_h) * src_h as f32 - 0.5;
			for dx in x_start..x_end {
				let local_x = (dx - x_start) as f32 + 0.5 - x_shift;
				let u = (local_x / dst_w) * reps * src_w as f32 - 0.5;
				let px = sample_bilinear(src_rgba, sw, sh, u, v, true);
				if px[3] > 0 {
					let off = (dy * canvas_len + dx) * 4;
					dst[off..off + 4].copy_from_slice(&px);
				}
			}
		}
	}

	dst
}

/// Composites a compact RGBA preview (`preview_size × preview_size`) of the 2048×2048
/// `N00_Body_Skin` UV layout with grid, garment zone guides, live lace artwork, and gold border.
///
/// Returns `(rgba_bytes, summary_text)` using the exact same placement math as
/// [`composite_vroid_canvas_ex`] so JavaScript performs zero UV math.
///
/// # Errors
/// Returns an error if dimensions overflow or `src_rgba` length mismatches `src_w * src_h * 4`.
pub fn render_vroid_uv_preview_rgba(
	src_rgba: &[u8],
	src_w: u32,
	src_h: u32,
	opts: &VroidCustomItemOptions,
	preview_size: u32,
) -> Result<(Vec<u8>, String), String> {
	let expected = (src_w as usize)
		.checked_mul(src_h as usize)
		.and_then(|n| n.checked_mul(4))
		.ok_or("Source texture dimensions overflow.")?;
	if src_rgba.len() != expected || src_w == 0 || src_h == 0 {
		return Err(format!("Expected {expected} RGBA bytes, got {}.", src_rgba.len()));
	}

	let size = preview_size.clamp(128, 512) as usize;
	let mut dst = vec![0u8; size * size * 4];
	for px in dst.as_chunks_mut::<4>().0 {
		*px = THUMB_BG;
	}

	let scale_k = (size as f32) / (VROID_CANVAS_SIZE as f32);

	// Faint 8x8 UV grid
	for i in 1..8 {
		let pos = (size * i) / 8;
		for p in 0..size {
			blend_over(&mut dst[(p * size + pos) * 4..(p * size + pos) * 4 + 4], [184, 204, 240, 26]);
			blend_over(&mut dst[(pos * size + p) * 4..(pos * size + p) * 4 + 4], [184, 204, 240, 26]);
		}
	}

	// Reference N00 garment UV zone bands
	for (y0, y1) in [
		(220u32, 420u32),
		(620, 820),
		(990, 1230),
		(1220, 1420),
		(1410, 1590),
		(1560, 1760),
		(1800, 1950),
	] {
		let py0 = ((y0 as f32 * scale_k).floor() as usize).min(size);
		let py1 = ((y1 as f32 * scale_k).ceil() as usize).min(size);
		for y in py0..py1 {
			for x in 0..size {
				blend_over(&mut dst[(y * size + x) * 4..(y * size + x) * 4 + 4], [255, 255, 255, 9]);
			}
		}
	}

	// Chest medallion guide box (794, 280, 460, 460)
	draw_rect_outline(
		&mut dst,
		size,
		(794.0 * scale_k).round() as i32,
		(280.0 * scale_k).round() as i32,
		(460.0 * scale_k).round() as i32,
		(460.0 * scale_k).round() as i32,
		[184, 204, 240, 60],
		false,
	);

	// Exact placement rect matching composite_vroid_canvas_ex
	let (band_left, band_top, band_w, band_h) = opts.placement.default_band();
	let scale_factor = if opts.band_scale.is_finite() {
		opts.band_scale.clamp(0.4, 2.2)
	} else {
		1.0
	};
	let clamped_y = opts.y_offset_px.clamp(-240, 240);
	let clamped_x = opts.x_offset_px.clamp(-512, 512);
	let canvas_i32 = VROID_CANVAS_SIZE.cast_signed();
	let scaled_h = ((band_h as f32 * scale_factor).round() as i32).clamp(24, canvas_i32);
	let y_center = band_top.cast_signed() + (band_h.cast_signed() / 2) + clamped_y;
	let y_origin = y_center - (scaled_h / 2);

	let (rect_x, rect_w) = if opts.placement.is_medallion() {
		let scaled_w = ((band_w as f32 * scale_factor).round() as i32).clamp(24, canvas_i32);
		let x_center = band_left.cast_signed() + (band_w.cast_signed() / 2) + clamped_x;
		(x_center - (scaled_w / 2), scaled_w)
	} else {
		(band_left.cast_signed(), band_w.cast_signed())
	};

	let size_i32 = i32::try_from(size).unwrap_or(512);
	let dx0 = ((rect_x as f32 * scale_k).round() as i32).max(0) as usize;
	let dx1 = (((rect_x + rect_w) as f32 * scale_k).round() as i32).clamp(0, size_i32) as usize;
	let dy0 = ((y_origin as f32 * scale_k).round() as i32).max(0) as usize;
	let dy1 = (((y_origin + scaled_h) as f32 * scale_k).round() as i32).clamp(0, size_i32) as usize;
	let sw = src_w as usize;
	let sh = src_h as usize;

	if opts.placement.is_medallion() {
		let dw = (rect_w as f32) * scale_k;
		let dh = (scaled_h as f32) * scale_k;
		let fit = (dw / src_w as f32).min(dh / src_h as f32);
		let fit_w = src_w as f32 * fit;
		let fit_h = src_h as f32 * fit;
		let ox = (rect_x as f32) * scale_k + (dw - fit_w) * 0.5;
		let oy = (y_origin as f32) * scale_k + (dh - fit_h) * 0.5;
		for py in dy0..dy1 {
			let v = (py as f32 + 0.5 - oy) / fit_h * src_h as f32 - 0.5;
			if v < -0.5 || v > src_h as f32 - 0.5 {
				continue;
			}
			for px in dx0..dx1 {
				let u = (px as f32 + 0.5 - ox) / fit_w * src_w as f32 - 0.5;
				if u < -0.5 || u > src_w as f32 - 0.5 {
					continue;
				}
				let sample = sample_bilinear(src_rgba, sw, sh, u, v, false);
				if sample[3] > 0 {
					let off = (py * size + px) * 4;
					blend_over(&mut dst[off..off + 4], sample);
				}
			}
		}
	} else {
		let reps = opts.repeat_x.clamp(1, 16) as f32;
		let dst_h = (scaled_h.max(1) as f32) * scale_k;
		let dst_w = (rect_w.max(1) as f32) * scale_k;
		let y_orig_px = (y_origin as f32) * scale_k;
		let x_shift_px = (clamped_x as f32) * scale_k;
		for py in dy0..dy1 {
			let v = ((py as f32 + 0.5 - y_orig_px) / dst_h) * src_h as f32 - 0.5;
			for px in dx0..dx1 {
				let local_x = (px as f32 + 0.5) - x_shift_px;
				let u = (local_x / dst_w) * reps * src_w as f32 - 0.5;
				let sample = sample_bilinear(src_rgba, sw, sh, u, v, true);
				if sample[3] > 0 {
					let off = (py * size + px) * 4;
					blend_over(&mut dst[off..off + 4], sample);
				}
			}
		}
	}

	// Gold dashed highlight frame
	draw_rect_outline(
		&mut dst,
		size,
		(rect_x as f32 * scale_k).round() as i32,
		(y_origin as f32 * scale_k).round() as i32,
		(rect_w as f32 * scale_k).round() as i32,
		(scaled_h as f32 * scale_k).round() as i32,
		[0xe6, 0xc2, 0x6b, 0xff],
		true,
	);

	let y_start = y_origin.clamp(0, canvas_i32);
	let y_end = (y_origin + scaled_h).clamp(0, canvas_i32);
	let summary = if opts.placement.is_medallion() {
		format!("x:{rect_x}..{} · y:{y_start}..{y_end} ({rect_w}×{scaled_h} px)", rect_x + rect_w)
	} else {
		let sign = if clamped_x >= 0 { "+" } else { "" };
		format!("y:{y_start}..{y_end} (h:{scaled_h} px) · shift:{sign}{clamped_x} px")
	};
	Ok((dst, summary))
}

#[allow(clippy::too_many_arguments)]
fn draw_rect_outline(dst: &mut [u8], size: usize, x0: i32, y0: i32, w: i32, h: i32, color: [u8; 4], dashed: bool) {
	let x1 = x0 + w.max(1) - 1;
	let y1 = y0 + h.max(1) - 1;
	let size_i = i32::try_from(size).unwrap_or(512);
	let plot = |buf: &mut [u8], x: i32, y: i32, step: i32| {
		if dashed && (step / 6) % 2 != 0 {
			return;
		}
		if x >= 0 && y >= 0 && x < size_i && y < size_i {
			let off = (y as usize * size + x as usize) * 4;
			blend_over(&mut buf[off..off + 4], color);
		}
	};
	for (i, x) in (x0..=x1).enumerate() {
		let s = i32::try_from(i).unwrap_or(0);
		plot(dst, x, y0, s);
		plot(dst, x, y0 + 1, s);
		plot(dst, x, y1, s);
		plot(dst, x, y1 - 1, s);
	}
	for (i, y) in (y0..=y1).enumerate() {
		let s = i32::try_from(i).unwrap_or(0);
		plot(dst, x0, y, s);
		plot(dst, x0 + 1, y, s);
		plot(dst, x1, y, s);
		plot(dst, x1 - 1, y, s);
	}
}

/// Composites source lace RGBA onto a transparent 2048×2048 `N00_Body_Skin` UV canvas.
#[must_use]
pub fn composite_vroid_canvas(
	src_rgba: &[u8],
	src_w: u32,
	src_h: u32,
	placement: VroidPlacementPreset,
	repeat_x: u32,
	y_offset_px: i32,
) -> Vec<u8> {
	composite_vroid_canvas_ex(src_rgba, src_w, src_h, placement, repeat_x, y_offset_px, 0, 1.0)
}

fn build_thumbnail_rgba(src_rgba: &[u8], src_w: u32, src_h: u32, is_medallion: bool) -> Vec<u8> {
	let size = VROID_THUMB_SIZE as usize;
	let mut dst = vec![0u8; size * size * 4];
	for pixel in dst.as_chunks_mut::<4>().0 {
		*pixel = THUMB_BG;
	}

	let sw = src_w as usize;
	let sh = src_h as usize;

	if is_medallion {
		let pad = 20.0_f32;
		let box_size = size as f32 - 2.0 * pad;
		let scale = (box_size / src_w as f32).min(box_size / src_h as f32);
		let fit_w = src_w as f32 * scale;
		let fit_h = src_h as f32 * scale;
		let ox = (size as f32 - fit_w) * 0.5;
		let oy = (size as f32 - fit_h) * 0.5;
		for dy in 0..size {
			let v = (dy as f32 + 0.5 - oy) / fit_h * src_h as f32 - 0.5;
			if v < -0.5 || v > src_h as f32 - 0.5 {
				continue;
			}
			for dx in 0..size {
				let u = (dx as f32 + 0.5 - ox) / fit_w * src_w as f32 - 0.5;
				if u < -0.5 || u > src_w as f32 - 0.5 {
					continue;
				}
				let px = sample_bilinear(src_rgba, sw, sh, u, v, false);
				let off = (dy * size + dx) * 4;
				blend_over(&mut dst[off..off + 4], px);
			}
		}
	} else {
		let band_h = 128.0_f32;
		let y0 = (size as f32 - band_h) * 0.5;
		let y1 = y0 + band_h;
		for dy in (y0 as usize)..(y1 as usize) {
			let v = ((dy as f32 + 0.5 - y0) / band_h) * src_h as f32 - 0.5;
			for dx in 0..size {
				let u = ((dx as f32 + 0.5) / size as f32) * 2.0 * src_w as f32 - 0.5;
				let px = sample_bilinear(src_rgba, sw, sh, u, v, true);
				let off = (dy * size + dx) * 4;
				blend_over(&mut dst[off..off + 4], px);
			}
		}
	}

	dst
}

struct ZipEntry {
	name: String,
	crc32: u32,
	comp_size: u32,
	uncomp_size: u32,
	offset: u32,
}

/// Minimal deterministic pure-safe-Rust ZIP writer (DEFLATE method 8).
struct ZipBuilder {
	data: Vec<u8>,
	entries: Vec<ZipEntry>,
}

impl ZipBuilder {
	const fn new() -> Self {
		Self {
			data: Vec::new(),
			entries: Vec::new(),
		}
	}

	fn add_deflated(&mut self, name: &str, raw: &[u8]) -> Result<(), String> {
		let offset = u32::try_from(self.data.len()).map_err(|_| "ZIP archive exceeded 4 GiB limit.")?;
		let crc = crc32_ieee(raw);
		let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
		enc.write_all(raw).map_err(|e| format!("ZIP deflate error: {e}"))?;
		let compressed = enc.finish().map_err(|e| format!("ZIP finalize error: {e}"))?;

		let name_bytes = name.as_bytes();
		let name_len = u16::try_from(name_bytes.len()).map_err(|_| "ZIP entry filename too long.")?;
		let comp_size = u32::try_from(compressed.len()).map_err(|_| "ZIP entry too large.")?;
		let uncomp_size = u32::try_from(raw.len()).map_err(|_| "ZIP uncompressed entry too large.")?;

		// Local File Header (0x04034b50)
		self.data.extend_from_slice(&0x0403_4b50_u32.to_le_bytes());
		self.data.extend_from_slice(&20u16.to_le_bytes()); // version needed
		self.data.extend_from_slice(&0x0800_u16.to_le_bytes()); // UTF-8 filename flag
		self.data.extend_from_slice(&8u16.to_le_bytes()); // DEFLATE
		self.data.extend_from_slice(&0u16.to_le_bytes()); // mod time
		self.data.extend_from_slice(&0x0021_u16.to_le_bytes()); // mod date (1980-01-01)
		self.data.extend_from_slice(&crc.to_le_bytes());
		self.data.extend_from_slice(&comp_size.to_le_bytes());
		self.data.extend_from_slice(&uncomp_size.to_le_bytes());
		self.data.extend_from_slice(&name_len.to_le_bytes());
		self.data.extend_from_slice(&0u16.to_le_bytes()); // extra len
		self.data.extend_from_slice(name_bytes);
		self.data.extend_from_slice(&compressed);

		self.entries.push(ZipEntry {
			name: name.to_string(),
			crc32: crc,
			comp_size,
			uncomp_size,
			offset,
		});
		Ok(())
	}

	fn finish(mut self) -> Result<Vec<u8>, String> {
		let cd_offset = u32::try_from(self.data.len()).map_err(|_| "ZIP central directory overflow.")?;
		for entry in &self.entries {
			let name_bytes = entry.name.as_bytes();
			let name_len = name_bytes.len() as u16;
			// Central Directory File Header (0x02014b50)
			self.data.extend_from_slice(&0x0201_4b50_u32.to_le_bytes());
			self.data.extend_from_slice(&20u16.to_le_bytes()); // version made by
			self.data.extend_from_slice(&20u16.to_le_bytes()); // version needed
			self.data.extend_from_slice(&0x0800_u16.to_le_bytes()); // UTF-8
			self.data.extend_from_slice(&8u16.to_le_bytes()); // DEFLATE
			self.data.extend_from_slice(&0u16.to_le_bytes());
			self.data.extend_from_slice(&0x0021_u16.to_le_bytes());
			self.data.extend_from_slice(&entry.crc32.to_le_bytes());
			self.data.extend_from_slice(&entry.comp_size.to_le_bytes());
			self.data.extend_from_slice(&entry.uncomp_size.to_le_bytes());
			self.data.extend_from_slice(&name_len.to_le_bytes());
			self.data.extend_from_slice(&0u16.to_le_bytes()); // extra len
			self.data.extend_from_slice(&0u16.to_le_bytes()); // comment len
			self.data.extend_from_slice(&0u16.to_le_bytes()); // disk start
			self.data.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
			self.data.extend_from_slice(&0u32.to_le_bytes()); // external attrs
			self.data.extend_from_slice(&entry.offset.to_le_bytes());
			self.data.extend_from_slice(name_bytes);
		}
		let cd_size = u32::try_from(self.data.len()).map_err(|_| "ZIP size overflow.")? - cd_offset;
		let count = u16::try_from(self.entries.len()).map_err(|_| "Too many ZIP entries.")?;

		// End of Central Directory (0x06054b50)
		self.data.extend_from_slice(&0x0605_4b50_u32.to_le_bytes());
		self.data.extend_from_slice(&0u16.to_le_bytes());
		self.data.extend_from_slice(&0u16.to_le_bytes());
		self.data.extend_from_slice(&count.to_le_bytes());
		self.data.extend_from_slice(&count.to_le_bytes());
		self.data.extend_from_slice(&cd_size.to_le_bytes());
		self.data.extend_from_slice(&cd_offset.to_le_bytes());
		self.data.extend_from_slice(&0u16.to_le_bytes());
		Ok(self.data)
	}
}

/// Builds a `VRoid` Studio 2.18.0-compatible `.vroidcustomitem` directly from RGBA lace pixels.
///
/// # Errors
/// Returns an error if source dimensions are invalid, the pixel buffer length mismatches,
/// or PNG / ZIP / JSON encoding fails.
pub fn build_vroid_custom_item(rgba: &[u8], width: u32, height: u32, opts: &VroidCustomItemOptions) -> Result<Vec<u8>, String> {
	if width < 16 || height < 16 {
		return Err("VRoid custom item source texture must be at least 16x16.".to_string());
	}
	let expected = (width as usize)
		.checked_mul(height as usize)
		.and_then(|n| n.checked_mul(4))
		.ok_or("Source texture dimensions overflow.")?;
	if rgba.len() != expected {
		return Err(format!("Expected {expected} RGBA bytes, got {}.", rgba.len()));
	}

	let slot = opts.placement.slot();
	let desc = slot_descriptor(slot);
	let slug = format!(
		"{}-{}",
		sanitize_slug(&opts.slug),
		match opts.placement {
			VroidPlacementPreset::SocksThigh => "socks-thigh",
			VroidPlacementPreset::SocksKnee => "socks-knee",
			VroidPlacementPreset::SocksCalf => "socks-calf",
			VroidPlacementPreset::SocksAnkle => "socks-ankle",
			VroidPlacementPreset::InnerTopCollar => "innertop-collar",
			VroidPlacementPreset::InnerTopWaist => "innertop-waist",
			VroidPlacementPreset::InnerTopChestMedallion => "innertop-chest",
			VroidPlacementPreset::InnerBottomWaist => "innerbottom-waist",
		}
	);

	let canvas_rgba = composite_vroid_canvas_ex(
		rgba,
		width,
		height,
		opts.placement,
		opts.repeat_x,
		opts.y_offset_px,
		opts.x_offset_px,
		opts.band_scale,
	);
	let canvas_png = encode_png_rgba(&canvas_rgba, VROID_CANVAS_SIZE, VROID_CANVAS_SIZE)?;

	let content_hash = fnv1a_64_bytes("unlace:vroid-content:", &canvas_png);
	let unique_slug = format!("{slug}-{:08x}", content_hash as u32);

	let thumb_rgba = build_thumbnail_rgba(rgba, width, height, opts.placement.is_medallion());
	let thumb_png = encode_png_rgba(&thumb_rgba, VROID_THUMB_SIZE, VROID_THUMB_SIZE)?;

	let (item_id, item_pb, group_id, group_resource, group_rev, group_pb) = build_transferable_and_group(&unique_slug, slot, &canvas_png);
	let base_pb = build_basetransferable();

	// Version 1.26.0 intentionally matches VRoid Studio 2.18.0's own v1customitem schema v2 header.
	let root_meta = serde_json::json!({
		"metaDataVersion": 2,
		"updateVroidVersionMajor": 1,
		"updateVroidVersionMinor": 26,
		"updateVroidVersionPatch": 0,
		"updateVroidVersionExtra": "",
		"baseModelId": "N00",
		"avatarCategory": "N00"
	});
	let v1_meta = serde_json::json!({
		"customItemMetaDataVersion": 2,
		"customItemSchemaVersion": 2,
		"customItemBinEncodingVersion": 1,
		"rootTransferableGroupResourceName": group_resource,
		"rootTransferableGroupId": group_id,
		"rootTransferableGroupRevision": group_rev,
		"rootTransferableGroupTypeId": desc.group_type_id,
		"displayName": opts.display_name.trim(),
	});

	let root_meta_bytes = serde_json::to_vec(&root_meta).map_err(|e| format!("meta.json encode error: {e}"))?;
	let v1_meta_bytes = serde_json::to_vec(&v1_meta).map_err(|e| format!("v1customitem/meta.json encode error: {e}"))?;

	let mut zip = ZipBuilder::new();
	zip.add_deflated("meta.json", &root_meta_bytes)?;
	zip.add_deflated("v1customitem/meta.json", &v1_meta_bytes)?;
	zip.add_deflated(&format!("v1customitem/transferables/{item_id}"), &item_pb)?;
	zip.add_deflated(&format!("v1customitem/transferablegroups/{group_id}"), &group_pb)?;
	zip.add_deflated("v1customitem/basetransferable.basetransferable", &base_pb)?;
	zip.add_deflated("thumbnails/thumbnail.png", &thumb_png)?;
	zip.finish()
}

#[cfg(test)]
mod tests {
	use std::collections::BTreeMap;
	use std::io::Read;

	use flate2::read::DeflateDecoder;

	use super::*;

	fn read_u16(bytes: &[u8], off: usize) -> u16 {
		u16::from_le_bytes([bytes[off], bytes[off + 1]])
	}

	fn read_u32(bytes: &[u8], off: usize) -> u32 {
		u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
	}

	fn parse_zip_entries(zip: &[u8]) -> BTreeMap<String, Vec<u8>> {
		let eocd = zip
			.windows(4)
			.rposition(|win| win == 0x0605_4b50_u32.to_le_bytes())
			.expect("ZIP EOCD present");
		let entry_count = usize::from(read_u16(zip, eocd + 10));
		let mut cd_pos = read_u32(zip, eocd + 16) as usize;
		let mut map = BTreeMap::new();

		for _ in 0..entry_count {
			assert_eq!(read_u32(zip, cd_pos), 0x0201_4b50);
			let crc = read_u32(zip, cd_pos + 16);
			let comp_size = read_u32(zip, cd_pos + 20) as usize;
			let uncomp_size = read_u32(zip, cd_pos + 24) as usize;
			let name_len = usize::from(read_u16(zip, cd_pos + 28));
			let extra_len = usize::from(read_u16(zip, cd_pos + 30));
			let comment_len = usize::from(read_u16(zip, cd_pos + 32));
			let local_off = read_u32(zip, cd_pos + 42) as usize;
			let name = std::str::from_utf8(&zip[cd_pos + 46..cd_pos + 46 + name_len]).unwrap().to_string();

			assert_eq!(read_u32(zip, local_off), 0x0403_4b50);
			let l_name_len = usize::from(read_u16(zip, local_off + 26));
			let l_extra_len = usize::from(read_u16(zip, local_off + 28));
			let data_start = local_off + 30 + l_name_len + l_extra_len;
			let comp = &zip[data_start..data_start + comp_size];

			let mut dec = DeflateDecoder::new(comp);
			let mut raw = Vec::new();
			dec.read_to_end(&mut raw).expect("inflate ZIP entry");
			assert_eq!(raw.len(), uncomp_size, "uncompressed size mismatch for {name}");
			assert_eq!(crc32_ieee(&raw), crc, "CRC32 mismatch for {name}");
			map.insert(name, raw);

			cd_pos += 46 + name_len + extra_len + comment_len;
		}
		map
	}

	fn decode_pb_fields(buf: &[u8]) -> Vec<(u32, u8, &[u8])> {
		let mut pos = 0usize;
		let mut out = Vec::new();
		while pos < buf.len() {
			let mut shift = 0u32;
			let mut key = 0u64;
			loop {
				let byte = buf[pos];
				pos += 1;
				key |= u64::from(byte & 0x7f) << shift;
				if (byte & 0x80) == 0 {
					break;
				}
				shift += 7;
			}
			let field = (key >> 3) as u32;
			let wire = (key & 7) as u8;
			match wire {
				0 => {
					let start = pos;
					while (buf[pos] & 0x80) != 0 {
						pos += 1;
					}
					pos += 1;
					out.push((field, wire, &buf[start..pos]));
				}
				2 => {
					let mut lshift = 0u32;
					let mut len = 0usize;
					loop {
						let byte = buf[pos];
						pos += 1;
						len |= usize::from(byte & 0x7f) << lshift;
						if (byte & 0x80) == 0 {
							break;
						}
						lshift += 7;
					}
					out.push((field, wire, &buf[pos..pos + len]));
					pos += len;
				}
				5 => {
					out.push((field, wire, &buf[pos..pos + 4]));
					pos += 4;
				}
				_ => panic!("unexpected wire type {wire}"),
			}
		}
		out
	}

	#[test]
	fn builds_valid_vroidcustomitem_for_all_three_n00_slots() {
		let src_w = 32u32;
		let src_h = 32u32;
		let mut src = vec![0u8; (src_w * src_h * 4) as usize];
		for y in 4..28 {
			for x in 0..32 {
				let off = ((y * src_w + x) * 4) as usize;
				src[off] = 255;
				src[off + 1] = 248;
				src[off + 2] = 230;
				src[off + 3] = 255;
			}
		}

		for (placement, expected_group_type) in [
			(VroidPlacementPreset::SocksThigh, "TransferableGroupType.N00.Level1.Socks"),
			(VroidPlacementPreset::SocksKnee, "TransferableGroupType.N00.Level1.Socks"),
			(VroidPlacementPreset::InnerTopCollar, "TransferableGroupType.N00.Level1.InnerTop"),
			(
				VroidPlacementPreset::InnerTopChestMedallion,
				"TransferableGroupType.N00.Level1.InnerTop",
			),
			(
				VroidPlacementPreset::InnerBottomWaist,
				"TransferableGroupType.N00.Level1.InnerBottom",
			),
		] {
			let bytes = build_vroid_custom_item(
				&src,
				src_w,
				src_h,
				&VroidCustomItemOptions {
					slug: "Rabbit Lace".to_string(),
					display_name: "Rabbit Lace".to_string(),
					placement,
					repeat_x: 6,
					y_offset_px: 0,
					x_offset_px: 0,
					band_scale: 1.0,
				},
			)
			.expect("build .vroidcustomitem");

			let entries = parse_zip_entries(&bytes);
			assert_eq!(entries.len(), 6);

			let v1_meta: serde_json::Value = serde_json::from_slice(&entries["v1customitem/meta.json"]).unwrap();
			assert_eq!(v1_meta["rootTransferableGroupTypeId"], expected_group_type);
			assert_eq!(v1_meta["displayName"], "Rabbit Lace");

			// Verify Global.f6 uses field 2 (not 1) inside basetransferable and transferable!
			let base = &entries["v1customitem/basetransferable.basetransferable"];
			assert_eq!(base.len(), 462, "basetransferable must match exact 462-byte verified shape");
			for pb_key in [
				"v1customitem/basetransferable.basetransferable".to_string(),
				entries
					.keys()
					.find(|k| k.starts_with("v1customitem/transferables/"))
					.unwrap()
					.clone(),
			] {
				let top = decode_pb_fields(&entries[&pb_key]);
				let f3 = top.iter().find(|(f, _, _)| *f == 3).unwrap().2;
				let f3_fields = decode_pb_fields(f3);
				let f5 = f3_fields.iter().find(|(f, _, _)| *f == 5).unwrap().2;
				let f5_fields = decode_pb_fields(f5);
				let f6 = f5_fields.iter().find(|(f, _, _)| *f == 6).unwrap().2;
				let f6_fields = decode_pb_fields(f6);
				assert!(
					f6_fields.iter().any(|(f, _, _)| *f == 2),
					"Global.f6 must contain field 2 for {pb_key}"
				);
			}

			// Check thumbnail PNG is 256x256
			let thumb = &entries["thumbnails/thumbnail.png"];
			assert!(thumb.starts_with(b"\x89PNG\r\n\x1a\n"));
			assert_eq!(u32::from_be_bytes([thumb[16], thumb[17], thumb[18], thumb[19]]), 256);
			assert_eq!(u32::from_be_bytes([thumb[20], thumb[21], thumb[22], thumb[23]]), 256);
		}
	}

	#[test]
	fn composited_canvas_places_pixels_inside_expected_uv_band() {
		let src = vec![255u8; 32 * 32 * 4];
		let canvas = composite_vroid_canvas(&src, 32, 32, VroidPlacementPreset::SocksThigh, 6, 0);
		let stride = VROID_CANVAS_SIZE as usize * 4;
		// Above band (y=100) must be fully transparent
		assert_eq!(canvas[100 * stride + 512 * 4 + 3], 0);
		// Inside SocksThigh band (y=1300) must be opaque
		assert_eq!(canvas[1300 * stride + 512 * 4 + 3], 255);
		// Below band (y=1700) must be fully transparent
		assert_eq!(canvas[1700 * stride + 512 * 4 + 3], 0);
	}

	#[test]
	fn distinct_artworks_with_same_slug_produce_distinct_ids() {
		let src_a = vec![255u8; 32 * 32 * 4];
		let mut src_b = src_a.clone();
		src_b[512 * 4] = 100;
		src_b[512 * 4 + 1] = 120;
		let opts = VroidCustomItemOptions {
			slug: "Same Slug".to_string(),
			display_name: "Same Slug".to_string(),
			placement: VroidPlacementPreset::SocksThigh,
			repeat_x: 6,
			y_offset_px: 0,
			x_offset_px: 0,
			band_scale: 1.0,
		};
		let zip_a = parse_zip_entries(&build_vroid_custom_item(&src_a, 32, 32, &opts).unwrap());
		let zip_b = parse_zip_entries(&build_vroid_custom_item(&src_b, 32, 32, &opts).unwrap());
		let item_a = zip_a.keys().find(|k| k.starts_with("v1customitem/transferables/")).unwrap();
		let item_b = zip_b.keys().find(|k| k.starts_with("v1customitem/transferables/")).unwrap();
		let grp_a = zip_a.keys().find(|k| k.starts_with("v1customitem/transferablegroups/")).unwrap();
		let grp_b = zip_b.keys().find(|k| k.starts_with("v1customitem/transferablegroups/")).unwrap();
		assert_ne!(item_a, item_b, "item IDs must differ for distinct artwork");
		assert_ne!(grp_a, grp_b, "group IDs must differ for distinct artwork");
	}

	#[test]
	fn band_scale_and_x_offset_transform_pixels_safely() {
		let src = vec![255u8; 32 * 32 * 4];
		let scaled = composite_vroid_canvas_ex(&src, 32, 32, VroidPlacementPreset::SocksKnee, 6, 0, 0, 1.5);
		let stride = VROID_CANVAS_SIZE as usize * 4;
		// SocksKnee default is y=1410..1590 (h=180, center=1500); at 1.5x -> h=270 (y=1365..1635)
		assert_eq!(scaled[1350 * stride + 512 * 4 + 3], 0);
		assert_eq!(scaled[1380 * stride + 512 * 4 + 3], 255);
		assert_eq!(scaled[1620 * stride + 512 * 4 + 3], 255);
		assert_eq!(scaled[1650 * stride + 512 * 4 + 3], 0);

		// Horizontal shift on medallion shifts center right by +120px
		let med_base = composite_vroid_canvas_ex(&src, 32, 32, VroidPlacementPreset::InnerTopChestMedallion, 1, 0, 0, 1.0);
		let med_shifted = composite_vroid_canvas_ex(&src, 32, 32, VroidPlacementPreset::InnerTopChestMedallion, 1, 0, 120, 1.0);
		assert_eq!(med_base[510 * stride + 820 * 4 + 3], 255);
		assert_eq!(med_shifted[510 * stride + 820 * 4 + 3], 0);
		assert_eq!(med_shifted[510 * stride + 1320 * 4 + 3], 255);
	}

	#[test]
	fn vroid_uv_preview_renders_exact_size_and_summary() {
		let src = vec![255u8; 32 * 32 * 4];
		let opts = VroidCustomItemOptions {
			slug: "Preview".to_string(),
			display_name: "Preview".to_string(),
			placement: VroidPlacementPreset::SocksKnee,
			repeat_x: 6,
			y_offset_px: 0,
			x_offset_px: 32,
			band_scale: 1.2,
		};
		let (rgba, summary) = render_vroid_uv_preview_rgba(&src, 32, 32, &opts, 256).expect("render UV preview");
		assert_eq!(rgba.len(), 256 * 256 * 4);
		assert!(
			summary.contains("y:1392..1608") && summary.contains("shift:+32"),
			"unexpected summary: {summary}"
		);
	}
}
