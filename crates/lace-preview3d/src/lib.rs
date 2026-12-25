//! Pure-safe-Rust `wgpu 31` + WGSL 3D lace try-on preview shared by WebGPU (WASM) and native desktop.
//!
//! Uses `lace_core::generate_relief_maps` so 3D normal shading matches exported `.unitypackage`
//! embroidery relief directly without duplicating normal-map math in JavaScript.

pub mod mesh;

use std::sync::{Arc, Mutex};

use lace_core::generate_relief_maps;
use mesh::{
	MannequinTone, MeshData, MeshShape, VERTEX_STRIDE, build_cylinder_mannequin_mesh, build_cylinder_mesh, build_frill_mannequin_mesh,
	build_frill_mesh, build_plane_mannequin_mesh, build_plane_mesh, hex_to_rgb_f64, mat4_mul, mat4_perspective, mat4_rot_x, mat4_rot_y,
	mat4_translate, uniforms_to_bytes,
};

pub const DEFAULT_LIGHT_DEG: f32 = 42.0;
pub const DEFAULT_MANNEQUIN_OPACITY: f32 = 0.55;
pub const MIN_DISTANCE: f32 = 1.05;
pub const MAX_DISTANCE: f32 = 7.5;
pub const MIN_PITCH: f32 = -1.4;
pub const MAX_PITCH: f32 = 1.4;
pub const MAX_PAN: f32 = 1.5;

/// Computes the aspect-aware hero camera `(yaw, pitch, distance, pan)` for a given try-on mesh shape.
#[must_use]
pub fn hero_view_for_shape(shape: MeshShape, aspect: f32) -> (f32, f32, f32, [f32; 2]) {
	let fit = if aspect.is_finite() && aspect < 1.15 {
		(1.15 / aspect.max(0.45)).min(1.85)
	} else {
		1.0
	};
	let (yaw, pitch, base_dist, pan) = match shape {
		MeshShape::Cylinder => (0.46, 0.36, 2.75, [0.0, 0.04]),
		MeshShape::Frill => (0.38, 0.44, 3.18, [0.0, 0.06]),
		MeshShape::Plane => (-0.30, 0.28, 2.68, [0.0, 0.0]),
	};
	(yaw, pitch, (base_dist * fit).clamp(MIN_DISTANCE, MAX_DISTANCE), pan)
}

struct GpuMesh {
	vbo: wgpu::Buffer,
	ibo: wgpu::Buffer,
	index_count: u32,
}

fn upload_mesh(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, data: &MeshData) -> GpuMesh {
	let vbo = device.create_buffer(&wgpu::BufferDescriptor {
		label: Some(label),
		size: data.vertex_bytes.len() as u64,
		usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
		mapped_at_creation: false,
	});
	queue.write_buffer(&vbo, 0, &data.vertex_bytes);

	let ibo = device.create_buffer(&wgpu::BufferDescriptor {
		label: Some(label),
		size: data.index_bytes.len() as u64,
		usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
		mapped_at_creation: false,
	});
	queue.write_buffer(&ibo, 0, &data.index_bytes);

	GpuMesh {
		vbo,
		ibo,
		index_count: data.index_count,
	}
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
	let tex = device.create_texture(&wgpu::TextureDescriptor {
		label: Some("lace-preview3d-depth"),
		size: wgpu::Extent3d {
			width: width.max(1),
			height: height.max(1),
			depth_or_array_layers: 1,
		},
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D2,
		format: wgpu::TextureFormat::Depth24Plus,
		usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
		view_formats: &[],
		texture_binding_view_dimension: None,
	});
	tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_rgba_texture(
	device: &wgpu::Device,
	queue: &wgpu::Queue,
	label: &str,
	width: u32,
	height: u32,
	format: wgpu::TextureFormat,
	rgba: &[u8],
) -> (wgpu::Texture, wgpu::TextureView) {
	let tex = device.create_texture(&wgpu::TextureDescriptor {
		label: Some(label),
		size: wgpu::Extent3d {
			width: width.max(1),
			height: height.max(1),
			depth_or_array_layers: 1,
		},
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D2,
		format,
		usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
		view_formats: &[],
		texture_binding_view_dimension: None,
	});
	queue.write_texture(
		wgpu::TexelCopyTextureInfo {
			texture: &tex,
			mip_level: 0,
			origin: wgpu::Origin3d::ZERO,
			aspect: wgpu::TextureAspect::All,
		},
		rgba,
		wgpu::TexelCopyBufferLayout {
			offset: 0,
			bytes_per_row: Some(width.max(1) * 4),
			rows_per_image: Some(height.max(1)),
		},
		wgpu::Extent3d {
			width: width.max(1),
			height: height.max(1),
			depth_or_array_layers: 1,
		},
	);
	let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
	(tex, view)
}

fn create_sampler(device: &wgpu::Device, wrap_u_repeat: bool) -> wgpu::Sampler {
	let address_u = if wrap_u_repeat {
		wgpu::AddressMode::Repeat
	} else {
		wgpu::AddressMode::ClampToEdge
	};
	device.create_sampler(&wgpu::SamplerDescriptor {
		label: Some("lace-preview3d-sampler"),
		address_mode_u: address_u,
		address_mode_v: wgpu::AddressMode::ClampToEdge,
		address_mode_w: wgpu::AddressMode::ClampToEdge,
		mag_filter: wgpu::FilterMode::Linear,
		min_filter: wgpu::FilterMode::Linear,
		mipmap_filter: wgpu::MipmapFilterMode::Nearest,
		..Default::default()
	})
}

fn make_bind_group(
	device: &wgpu::Device,
	layout: &wgpu::BindGroupLayout,
	uniform_buf: &wgpu::Buffer,
	albedo_view: &wgpu::TextureView,
	normal_view: &wgpu::TextureView,
	sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
	device.create_bind_group(&wgpu::BindGroupDescriptor {
		label: Some("lace-preview3d-bg"),
		layout,
		entries: &[
			wgpu::BindGroupEntry {
				binding: 0,
				resource: uniform_buf.as_entire_binding(),
			},
			wgpu::BindGroupEntry {
				binding: 1,
				resource: wgpu::BindingResource::TextureView(albedo_view),
			},
			wgpu::BindGroupEntry {
				binding: 2,
				resource: wgpu::BindingResource::TextureView(normal_view),
			},
			wgpu::BindGroupEntry {
				binding: 3,
				resource: wgpu::BindingResource::Sampler(sampler),
			},
		],
	})
}

/// Interactive `wgpu` + WGSL 3D lace try-on renderer shared across WebGPU and native desktop.
pub struct Preview3dRenderer {
	surface: wgpu::Surface<'static>,
	device: wgpu::Device,
	queue: wgpu::Queue,
	config: wgpu::SurfaceConfiguration,
	pipeline_opaque: wgpu::RenderPipeline,
	pipeline_fringe: wgpu::RenderPipeline,
	pipeline_mannequin_opaque: wgpu::RenderPipeline,
	pipeline_mannequin_translucent: wgpu::RenderPipeline,
	bind_group_layout: wgpu::BindGroupLayout,
	bind_group: wgpu::BindGroup,
	uniform_buf: wgpu::Buffer,
	albedo_view: wgpu::TextureView,
	normal_view: wgpu::TextureView,
	depth_view: wgpu::TextureView,
	cylinder: GpuMesh,
	frill: GpuMesh,
	plane: GpuMesh,
	mannequin_cylinder: GpuMesh,
	mannequin_frill: GpuMesh,
	mannequin_plane: GpuMesh,
	shape: MeshShape,
	yaw: f32,
	pitch: f32,
	distance: f32,
	pan: [f32; 2],
	light_deg: f32,
	mannequin_opacity: f32,
	mannequin_tone: MannequinTone,
	backing_rgb: [f64; 3],
	wrap_u_repeat: bool,
	gpu_fault: Arc<Mutex<Option<String>>>,
}

impl Preview3dRenderer {
	/// Initializes the renderer on any `wgpu::Surface<'static>` (shared by WebGPU & native desktop).
	///
	/// # Errors
	/// Returns a readable error if no compatible GPU adapter or device is available.
	pub async fn from_surface(instance: &wgpu::Instance, surface: wgpu::Surface<'static>, width: u32, height: u32) -> Result<Self, String> {
		let adapter = instance
			.request_adapter(&wgpu::RequestAdapterOptions {
				power_preference: wgpu::PowerPreference::default(),
				force_fallback_adapter: false,
				compatible_surface: Some(&surface),
				apply_limit_buckets: false,
			})
			.await
			.map_err(|e| format!("Failed to acquire WebGPU/wgpu adapter: {e}"))?;

		let (device, queue) = adapter
			.request_device(&wgpu::DeviceDescriptor {
				label: Some("lace-preview3d-device"),
				..Default::default()
			})
			.await
			.map_err(|e| format!("Failed to create GPU device: {e}"))?;

		let gpu_fault: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
		let fault_lost = Arc::clone(&gpu_fault);
		device.set_device_lost_callback(move |reason, message| {
			if reason != wgpu::DeviceLostReason::Destroyed
				&& let Ok(mut slot) = fault_lost.lock()
				&& slot.is_none()
			{
				*slot = Some(format!("GPU device lost ({reason:?}): {message}"));
			}
		});
		let fault_uncaptured = Arc::clone(&gpu_fault);
		device.on_uncaptured_error(Arc::new(move |err| {
			if let Ok(mut slot) = fault_uncaptured.lock()
				&& slot.is_none()
			{
				*slot = Some(format!("WebGPU uncaptured error: {err}"));
			}
		}));

		let caps = surface.get_capabilities(&adapter);
		let format = caps
			.formats
			.iter()
			.copied()
			.find(|f| matches!(f, wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb))
			.or_else(|| caps.formats.first().copied())
			.ok_or("Surface reported no supported texture formats.")?;

		let w = width.max(1);
		let h = height.max(1);
		let config = wgpu::SurfaceConfiguration {
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
			format,
			color_space: wgpu::SurfaceColorSpace::Auto,
			width: w,
			height: h,
			present_mode: wgpu::PresentMode::AutoVsync,
			alpha_mode: caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
			view_formats: vec![],
			desired_maximum_frame_latency: 2,
		};
		surface.configure(&device, &config);

		let validation_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

		let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
			label: Some("lace-preview3d-wgsl"),
			source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
		});

		let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("lace-preview3d-bgl"),
			entries: &[
				wgpu::BindGroupLayoutEntry {
					binding: 0,
					visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
					ty: wgpu::BindingType::Buffer {
						ty: wgpu::BufferBindingType::Uniform,
						has_dynamic_offset: false,
						min_binding_size: None,
					},
					count: None,
				},
				wgpu::BindGroupLayoutEntry {
					binding: 1,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Texture {
						sample_type: wgpu::TextureSampleType::Float { filterable: true },
						view_dimension: wgpu::TextureViewDimension::D2,
						multisampled: false,
					},
					count: None,
				},
				wgpu::BindGroupLayoutEntry {
					binding: 2,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Texture {
						sample_type: wgpu::TextureSampleType::Float { filterable: true },
						view_dimension: wgpu::TextureViewDimension::D2,
						multisampled: false,
					},
					count: None,
				},
				wgpu::BindGroupLayoutEntry {
					binding: 3,
					visibility: wgpu::ShaderStages::FRAGMENT,
					ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
					count: None,
				},
			],
		});

		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
			label: Some("lace-preview3d-layout"),
			bind_group_layouts: &[Some(&bind_group_layout)],
			immediate_size: 0,
		});

		let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2];
		let make_pipeline = |label, frag_entry, blend, depth_write_enabled, cull_mode| {
			device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some(label),
				layout: Some(&pipeline_layout),
				vertex: wgpu::VertexState {
					module: &shader,
					entry_point: Some("vs_main"),
					compilation_options: wgpu::PipelineCompilationOptions::default(),
					buffers: &[Some(wgpu::VertexBufferLayout {
						array_stride: VERTEX_STRIDE,
						step_mode: wgpu::VertexStepMode::Vertex,
						attributes: &attrs,
					})],
				},
				fragment: Some(wgpu::FragmentState {
					module: &shader,
					entry_point: Some(frag_entry),
					compilation_options: wgpu::PipelineCompilationOptions::default(),
					targets: &[Some(wgpu::ColorTargetState {
						format,
						blend,
						write_mask: wgpu::ColorWrites::ALL,
					})],
				}),
				primitive: wgpu::PrimitiveState {
					topology: wgpu::PrimitiveTopology::TriangleList,
					strip_index_format: None,
					front_face: wgpu::FrontFace::Ccw,
					cull_mode,
					unclipped_depth: false,
					polygon_mode: wgpu::PolygonMode::Fill,
					conservative: false,
				},
				depth_stencil: Some(wgpu::DepthStencilState {
					format: wgpu::TextureFormat::Depth24Plus,
					depth_write_enabled: Some(depth_write_enabled),
					depth_compare: Some(wgpu::CompareFunction::LessEqual),
					stencil: wgpu::StencilState::default(),
					bias: wgpu::DepthBiasState::default(),
				}),
				multisample: wgpu::MultisampleState::default(),
				multiview_mask: None,
				cache: None,
			})
		};
		let pipeline_opaque = make_pipeline("lace-preview3d-pipeline-opaque", "fs_opaque", None, true, None);
		let pipeline_fringe = make_pipeline(
			"lace-preview3d-pipeline-fringe",
			"fs_fringe",
			Some(wgpu::BlendState::ALPHA_BLENDING),
			false,
			None,
		);
		let pipeline_mannequin_opaque = make_pipeline(
			"lace-preview3d-mannequin-opaque",
			"fs_mannequin",
			Some(wgpu::BlendState::ALPHA_BLENDING),
			true,
			Some(wgpu::Face::Back),
		);
		let pipeline_mannequin_translucent = make_pipeline(
			"lace-preview3d-mannequin-translucent",
			"fs_mannequin",
			Some(wgpu::BlendState::ALPHA_BLENDING),
			false,
			Some(wgpu::Face::Back),
		);

		let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
			label: Some("lace-preview3d-uniforms"),
			size: 192,
			usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
			mapped_at_creation: false,
		});

		let (_, albedo_view) = create_rgba_texture(
			&device,
			&queue,
			"lace-preview3d-albedo-init",
			1,
			1,
			wgpu::TextureFormat::Rgba8UnormSrgb,
			&[255, 255, 255, 0],
		);
		let (_, normal_view) = create_rgba_texture(
			&device,
			&queue,
			"lace-preview3d-normal-init",
			1,
			1,
			wgpu::TextureFormat::Rgba8Unorm,
			&[128, 128, 255, 255],
		);
		let sampler = create_sampler(&device, true);
		let bind_group = make_bind_group(&device, &bind_group_layout, &uniform_buf, &albedo_view, &normal_view, &sampler);
		let depth_view = create_depth_view(&device, w, h);

		let cylinder = upload_mesh(&device, &queue, "lace-cylinder", &build_cylinder_mesh());
		let frill = upload_mesh(&device, &queue, "lace-frill", &build_frill_mesh());
		let plane = upload_mesh(&device, &queue, "lace-plane", &build_plane_mesh());
		let mannequin_cylinder = upload_mesh(&device, &queue, "mannequin-cylinder", &build_cylinder_mannequin_mesh());
		let mannequin_frill = upload_mesh(&device, &queue, "mannequin-frill", &build_frill_mannequin_mesh());
		let mannequin_plane = upload_mesh(&device, &queue, "mannequin-plane", &build_plane_mannequin_mesh());

		if let Some(err) = validation_scope.pop().await {
			return Err(format!("WebGPU validation error during 3D setup: {err}"));
		}

		let aspect = (w as f32) / (h as f32);
		let (yaw, pitch, distance, pan) = hero_view_for_shape(MeshShape::Cylinder, aspect);

		Ok(Self {
			surface,
			device,
			queue,
			config,
			pipeline_opaque,
			pipeline_fringe,
			pipeline_mannequin_opaque,
			pipeline_mannequin_translucent,
			bind_group_layout,
			bind_group,
			uniform_buf,
			albedo_view,
			normal_view,
			depth_view,
			cylinder,
			frill,
			plane,
			mannequin_cylinder,
			mannequin_frill,
			mannequin_plane,
			shape: MeshShape::Cylinder,
			yaw,
			pitch,
			distance,
			pan,
			light_deg: DEFAULT_LIGHT_DEG,
			mannequin_opacity: DEFAULT_MANNEQUIN_OPACITY,
			mannequin_tone: MannequinTone::Torso,
			backing_rgb: hex_to_rgb_f64("#101829"),
			wrap_u_repeat: true,
			gpu_fault,
		})
	}

	/// Initializes a WebGPU surface directly from an HTML `<canvas>` element.
	///
	/// # Errors
	/// Returns an error if WebGPU is unavailable or surface creation fails.
	#[cfg(target_arch = "wasm32")]
	pub async fn from_canvas(canvas: web_sys::HtmlCanvasElement) -> Result<Self, String> {
		let w = canvas.width().max(1);
		let h = canvas.height().max(1);
		let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
		let surface = instance
			.create_surface(wgpu::SurfaceTarget::Canvas(canvas))
			.map_err(|e| format!("Failed to create WebGPU surface: {e}"))?;
		Self::from_surface(&instance, surface, w, h).await
	}

	/// Resizes the swapchain and depth buffer.
	pub fn resize(&mut self, width: u32, height: u32) {
		let w = width.max(1);
		let h = height.max(1);
		if self.config.width == w && self.config.height == h {
			return;
		}
		self.config.width = w;
		self.config.height = h;
		self.surface.configure(&self.device, &self.config);
		self.depth_view = create_depth_view(&self.device, w, h);
	}

	fn aspect(&self) -> f32 {
		(self.config.width.max(1) as f32) / (self.config.height.max(1) as f32)
	}

	pub fn set_shape(&mut self, shape: MeshShape) {
		self.shape = shape;
		let (yaw, pitch, distance, pan) = hero_view_for_shape(shape, self.aspect());
		self.yaw = yaw;
		self.pitch = pitch;
		self.distance = distance;
		self.pan = pan;
	}

	pub fn drag_by(&mut self, dx: f32, dy: f32) {
		if !dx.is_finite() || !dy.is_finite() {
			return;
		}
		self.yaw += dx * 0.009;
		self.pitch = (self.pitch + dy * 0.009).clamp(MIN_PITCH, MAX_PITCH);
	}

	/// Exponential wheel zoom matching USAGI.NETWORK 3D viewers (`delta_y < 0` zooms in).
	pub fn zoom_by(&mut self, delta_y: f32) {
		if !delta_y.is_finite() {
			return;
		}
		self.distance = (self.distance * (delta_y * 0.0011).exp()).clamp(MIN_DISTANCE, MAX_DISTANCE);
	}

	/// Multiplicative zoom for touch pinch (`factor < 1.0` zooms in).
	pub fn zoom_scale(&mut self, factor: f32) {
		if !factor.is_finite() || factor <= 0.0 {
			return;
		}
		self.distance = (self.distance * factor).clamp(MIN_DISTANCE, MAX_DISTANCE);
	}

	/// Screen-space camera pan scaled by current distance.
	pub fn pan_by(&mut self, dx: f32, dy: f32) {
		if !dx.is_finite() || !dy.is_finite() {
			return;
		}
		let scale = self.distance * 0.0016;
		self.pan[0] = (self.pan[0] + dx * scale).clamp(-MAX_PAN, MAX_PAN);
		self.pan[1] = (self.pan[1] - dy * scale).clamp(-MAX_PAN, MAX_PAN);
	}

	pub fn reset_pan(&mut self) {
		self.pan = [0.0, 0.0];
	}

	pub fn reset_view(&mut self) {
		let (yaw, pitch, distance, pan) = hero_view_for_shape(self.shape, self.aspect());
		self.yaw = yaw;
		self.pitch = pitch;
		self.distance = distance;
		self.pan = pan;
		self.light_deg = DEFAULT_LIGHT_DEG;
	}

	pub fn set_light_deg(&mut self, deg: f32) {
		self.light_deg = if deg.is_finite() { deg } else { DEFAULT_LIGHT_DEG };
	}

	pub fn set_mannequin_opacity(&mut self, opacity: f32) {
		self.mannequin_opacity = if opacity.is_finite() {
			opacity.clamp(0.0, 1.0)
		} else {
			DEFAULT_MANNEQUIN_OPACITY
		};
	}

	pub fn set_mannequin_tone(&mut self, tone: MannequinTone) {
		self.mannequin_tone = tone;
	}

	pub fn set_backing_hex(&mut self, hex: &str) {
		self.backing_rgb = hex_to_rgb_f64(hex);
	}

	/// Uploads rasterized lace RGBA pixels and generates matching 2D-EDT relief normal map in Rust.
	///
	/// # Errors
	/// Returns an error if dimensions overflow or `rgba.len()` does not match `width * height * 4`.
	pub fn update_texture(
		&mut self,
		rgba: &[u8],
		width: u32,
		height: u32,
		wrap_u_repeat: bool,
		normal_strength: f32,
	) -> Result<(), String> {
		let w = width as usize;
		let h = height as usize;
		let expected = w
			.checked_mul(h)
			.and_then(|n| n.checked_mul(4))
			.ok_or("Texture dimensions overflow.")?;
		if rgba.len() != expected || w == 0 || h == 0 {
			return Err(format!("Expected {expected} RGBA bytes, got {}.", rgba.len()));
		}

		let alpha: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
		let (normal_rgb, _height) = generate_relief_maps(&alpha, w, h, wrap_u_repeat, normal_strength.clamp(0.4, 4.5));
		let mut normal_rgba = Vec::with_capacity(expected);
		for rgb in normal_rgb.as_chunks::<3>().0 {
			normal_rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
		}

		let (_, albedo_view) = create_rgba_texture(
			&self.device,
			&self.queue,
			"lace-preview3d-albedo",
			width,
			height,
			wgpu::TextureFormat::Rgba8UnormSrgb,
			rgba,
		);
		let (_, normal_view) = create_rgba_texture(
			&self.device,
			&self.queue,
			"lace-preview3d-normal",
			width,
			height,
			wgpu::TextureFormat::Rgba8Unorm,
			&normal_rgba,
		);
		let sampler = create_sampler(&self.device, wrap_u_repeat);
		self.albedo_view = albedo_view;
		self.normal_view = normal_view;
		self.wrap_u_repeat = wrap_u_repeat;
		self.bind_group = make_bind_group(
			&self.device,
			&self.bind_group_layout,
			&self.uniform_buf,
			&self.albedo_view,
			&self.normal_view,
			&sampler,
		);
		Ok(())
	}

	/// Returns the first device-lost or uncaptured WebGPU error message, if any.
	#[must_use]
	pub fn fault_message(&self) -> Option<String> {
		self.gpu_fault.lock().ok().and_then(|slot| slot.clone())
	}

	/// Renders a single frame to the configured surface using a two-pass lace draw
	/// (opaque thread core writing depth, followed by translucent fringe without depth writes).
	///
	/// # Errors
	/// Returns an error if the GPU device faulted or the surface cannot provide a drawable frame.
	pub fn render(&mut self) -> Result<(), String> {
		if let Some(msg) = self.fault_message() {
			return Err(msg);
		}
		let frame = match self.surface.get_current_texture() {
			wgpu::CurrentSurfaceTexture::Success(tex) | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
			wgpu::CurrentSurfaceTexture::Outdated => {
				self.surface.configure(&self.device, &self.config);
				return Ok(());
			}
			wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return Ok(()),
			wgpu::CurrentSurfaceTexture::Lost => return Err("GPU surface lost.".to_string()),
			wgpu::CurrentSurfaceTexture::Validation => return Err("GPU surface validation error.".to_string()),
		};

		let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
		let aspect = self.aspect();
		let proj = mat4_perspective(40.0_f32.to_radians(), aspect, 0.1, 20.0);
		let model = mat4_mul(mat4_rot_x(self.pitch), mat4_rot_y(self.yaw));
		let camera_view = mat4_translate(self.pan[0], self.pan[1], -self.distance);
		let mvp = mat4_mul(proj, mat4_mul(camera_view, model));
		let (ls, lc) = self.light_deg.to_radians().sin_cos();
		let uv_x = match self.shape {
			MeshShape::Plane => 1.0,
			MeshShape::Cylinder | MeshShape::Frill => {
				if self.wrap_u_repeat {
					4.0
				} else {
					1.0
				}
			}
		};
		let m_rgb = self.mannequin_tone.linear_rgb();
		let uniform_bytes = uniforms_to_bytes(
			mvp,
			model,
			[ls, 0.42, lc],
			[-self.pan[0], -self.pan[1], self.distance],
			[uv_x, 1.0],
			[m_rgb[0], m_rgb[1], m_rgb[2], self.mannequin_opacity],
		);
		self.queue.write_buffer(&self.uniform_buf, 0, &uniform_bytes);

		let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
			label: Some("lace-preview3d-encoder"),
		});
		{
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("lace-preview3d-pass"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: &view,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations {
						load: wgpu::LoadOp::Clear(wgpu::Color {
							r: self.backing_rgb[0],
							g: self.backing_rgb[1],
							b: self.backing_rgb[2],
							a: 1.0,
						}),
						store: wgpu::StoreOp::Store,
					},
				})],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
					view: &self.depth_view,
					depth_ops: Some(wgpu::Operations {
						load: wgpu::LoadOp::Clear(1.0),
						store: wgpu::StoreOp::Store,
					}),
					stencil_ops: None,
				}),
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});

			let (mesh, mannequin_mesh) = match self.shape {
				MeshShape::Cylinder => (&self.cylinder, &self.mannequin_cylinder),
				MeshShape::Frill => (&self.frill, &self.mannequin_frill),
				MeshShape::Plane => (&self.plane, &self.mannequin_plane),
			};
			pass.set_bind_group(0, &self.bind_group, &[]);
			if self.mannequin_opacity >= 0.99 {
				pass.set_vertex_buffer(0, mannequin_mesh.vbo.slice(..));
				pass.set_index_buffer(mannequin_mesh.ibo.slice(..), wgpu::IndexFormat::Uint16);
				pass.set_pipeline(&self.pipeline_mannequin_opaque);
				pass.draw_indexed(0..mannequin_mesh.index_count, 0, 0..1);

				pass.set_vertex_buffer(0, mesh.vbo.slice(..));
				pass.set_index_buffer(mesh.ibo.slice(..), wgpu::IndexFormat::Uint16);
				pass.set_pipeline(&self.pipeline_opaque);
				pass.draw_indexed(0..mesh.index_count, 0, 0..1);
				pass.set_pipeline(&self.pipeline_fringe);
				pass.draw_indexed(0..mesh.index_count, 0, 0..1);
			} else if self.mannequin_opacity > 0.005 {
				pass.set_vertex_buffer(0, mesh.vbo.slice(..));
				pass.set_index_buffer(mesh.ibo.slice(..), wgpu::IndexFormat::Uint16);
				pass.set_pipeline(&self.pipeline_opaque);
				pass.draw_indexed(0..mesh.index_count, 0, 0..1);

				pass.set_vertex_buffer(0, mannequin_mesh.vbo.slice(..));
				pass.set_index_buffer(mannequin_mesh.ibo.slice(..), wgpu::IndexFormat::Uint16);
				pass.set_pipeline(&self.pipeline_mannequin_translucent);
				pass.draw_indexed(0..mannequin_mesh.index_count, 0, 0..1);

				pass.set_vertex_buffer(0, mesh.vbo.slice(..));
				pass.set_index_buffer(mesh.ibo.slice(..), wgpu::IndexFormat::Uint16);
				pass.set_pipeline(&self.pipeline_fringe);
				pass.draw_indexed(0..mesh.index_count, 0, 0..1);
			} else {
				pass.set_vertex_buffer(0, mesh.vbo.slice(..));
				pass.set_index_buffer(mesh.ibo.slice(..), wgpu::IndexFormat::Uint16);
				pass.set_pipeline(&self.pipeline_opaque);
				pass.draw_indexed(0..mesh.index_count, 0, 0..1);
				pass.set_pipeline(&self.pipeline_fringe);
				pass.draw_indexed(0..mesh.index_count, 0, 0..1);
			}
		}

		self.queue.submit(std::iter::once(encoder.finish()));
		self.queue.present(frame);
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hero_view_adapts_to_narrow_aspect_and_bounds() {
		let (_, _, cyl_wide, _) = hero_view_for_shape(MeshShape::Cylinder, 1.6);
		let (_, _, cyl_narrow, _) = hero_view_for_shape(MeshShape::Cylinder, 0.7);
		assert!(cyl_narrow > cyl_wide, "narrow aspect should pull camera back");
		assert!((MIN_DISTANCE..=MAX_DISTANCE).contains(&cyl_wide));
		assert!((MIN_DISTANCE..=MAX_DISTANCE).contains(&cyl_narrow));

		for shape in [MeshShape::Cylinder, MeshShape::Frill, MeshShape::Plane] {
			let (yaw, pitch, dist, pan) = hero_view_for_shape(shape, 1.33);
			assert!(yaw.is_finite() && pitch.is_finite() && dist.is_finite());
			assert!((MIN_PITCH..=MAX_PITCH).contains(&pitch));
			assert!((MIN_DISTANCE..=MAX_DISTANCE).contains(&dist));
			assert!(pan[0].abs() <= MAX_PAN && pan[1].abs() <= MAX_PAN);
		}
	}

	#[test]
	fn camera_zoom_direction_and_clamping_match_convention() {
		let (_, _, start, _) = hero_view_for_shape(MeshShape::Cylinder, 1.33);
		let zoom_in = (start * (-120.0_f32 * 0.0011).exp()).clamp(MIN_DISTANCE, MAX_DISTANCE);
		let zoom_out = (start * (120.0_f32 * 0.0011).exp()).clamp(MIN_DISTANCE, MAX_DISTANCE);
		assert!(zoom_in < start);
		assert!(zoom_out > start);

		let min_clamped = (start * (-50_000.0_f32 * 0.0011).exp()).clamp(MIN_DISTANCE, MAX_DISTANCE);
		let max_clamped = (start * (50_000.0_f32 * 0.0011).exp()).clamp(MIN_DISTANCE, MAX_DISTANCE);
		assert!((min_clamped - MIN_DISTANCE).abs() < 1e-6);
		assert!((max_clamped - MAX_DISTANCE).abs() < 1e-6);
	}
}
