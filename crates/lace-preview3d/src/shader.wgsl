struct Uniforms {
	mvp: mat4x4<f32>,
	model: mat4x4<f32>,
	light_dir: vec4<f32>,
	cam_pos: vec4<f32>,
	uv_scale: vec4<f32>,
	mannequin_rgba: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;
@group(0) @binding(1)
var albedo_tex: texture_2d<f32>;
@group(0) @binding(2)
var normal_tex: texture_2d<f32>;
@group(0) @binding(3)
var tex_sampler: sampler;

struct VsIn {
	@location(0) pos: vec3<f32>,
	@location(1) norm: vec3<f32>,
	@location(2) tan: vec3<f32>,
	@location(3) uv: vec2<f32>,
};

struct VsOut {
	@builtin(position) clip_pos: vec4<f32>,
	@location(0) uv: vec2<f32>,
	@location(1) world_pos: vec3<f32>,
	@location(2) world_norm: vec3<f32>,
	@location(3) world_tan: vec3<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
	let world = u.model * vec4<f32>(in.pos, 1.0);
	let model3 = mat3x3<f32>(u.model[0].xyz, u.model[1].xyz, u.model[2].xyz);
	var out: VsOut;
	out.clip_pos = u.mvp * vec4<f32>(in.pos, 1.0);
	out.uv = in.uv;
	out.world_pos = world.xyz;
	out.world_norm = normalize(model3 * in.norm);
	out.world_tan = normalize(model3 * in.tan);
	return out;
}

fn shade_lace(in: VsOut, is_front: bool, tex: vec4<f32>, n_map: vec3<f32>) -> vec3<f32> {
	let n = normalize(in.world_norm);
	let t = normalize(in.world_tan - n * dot(n, in.world_tan));
	let b = normalize(cross(n, t));
	var bumped = normalize(t * n_map.x + b * n_map.y + n * n_map.z);
	if (!is_front) {
		bumped = -bumped;
	}

	let l = normalize(u.light_dir.xyz);
	let fill_dir = normalize(vec3<f32>(-l.x, 0.65, -l.z * 0.5 + 0.35));
	let v = normalize(u.cam_pos.xyz - in.world_pos);
	let h = normalize(l + v);

	let diff = max(dot(bumped, l), 0.0);
	let fill = max(dot(bumped, fill_dir), 0.0) * 0.24;
	let crest = pow(max(dot(bumped, h), 0.0), 40.0) * 0.44;
	let sheen = pow(max(dot(bumped, h), 0.0), 9.0) * 0.14;
	let rim = pow(1.0 - max(dot(bumped, v), 0.0), 2.4) * 0.28;

	let key_tint = vec3<f32>(1.03, 1.00, 0.96);
	let fill_tint = vec3<f32>(0.84, 0.90, 1.00);
	let spec_tint = mix(tex.rgb, vec3<f32>(1.0), 0.65);

	let diffuse = tex.rgb * (vec3<f32>(0.26) + key_tint * (diff * 0.84 + rim) + fill_tint * fill);
	return diffuse + spec_tint * (crest + sheen);
}

@fragment
fn fs_opaque(in: VsOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
	let uv = in.uv * u.uv_scale.xy;
	let tex = textureSample(albedo_tex, tex_sampler, uv);
	let n_map = textureSample(normal_tex, tex_sampler, uv).xyz * 2.0 - vec3<f32>(1.0);
	if (tex.a < 0.5) {
		discard;
	}
	return vec4<f32>(shade_lace(in, is_front, tex, n_map), 1.0);
}

@fragment
fn fs_fringe(in: VsOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
	let uv = in.uv * u.uv_scale.xy;
	let tex = textureSample(albedo_tex, tex_sampler, uv);
	let n_map = textureSample(normal_tex, tex_sampler, uv).xyz * 2.0 - vec3<f32>(1.0);
	if (tex.a < 0.03 || tex.a >= 0.5) {
		discard;
	}
	return vec4<f32>(shade_lace(in, is_front, tex, n_map), tex.a);
}

@fragment
fn fs_mannequin(in: VsOut) -> @location(0) vec4<f32> {
	let edge_fade = clamp(in.uv.y, 0.0, 1.0);
	let alpha = u.mannequin_rgba.a * edge_fade;
	if (alpha < 0.005) {
		discard;
	}

	let n = normalize(in.world_norm);
	let l = normalize(u.light_dir.xyz);
	let fill_dir = normalize(vec3<f32>(-l.x, 0.65, -l.z * 0.5 + 0.35));
	let v = normalize(u.cam_pos.xyz - in.world_pos);

	let wrap_diff = clamp((dot(n, l) + 0.35) / 1.35, 0.0, 1.0);
	let fill = max(dot(n, fill_dir), 0.0) * 0.22;
	let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.16;

	let key_tint = vec3<f32>(1.02, 1.00, 0.97);
	let fill_tint = vec3<f32>(0.85, 0.90, 1.00);
	let lit = u.mannequin_rgba.rgb * (vec3<f32>(0.24) + key_tint * (wrap_diff * 0.72 + rim) + fill_tint * fill);
	return vec4<f32>(lit, alpha);
}
