//! Hourly glacier energy balance on the GPU (`shaders/glacier_hourly.wgsl`): the engine behind
//! [`upstream_sim::glacier_hourly_batch::prepare`], one thread per elevation band.

use std::sync::{Arc, Mutex};

use upstream_sim::glacier_hourly as gh;
use upstream_sim::glacier_hourly_batch::{self as hb, HourlyEngine, HourlyPack};

use crate::land::GpuDevice;

/// Days per dispatch: bounds the run time of one submission (drivers stop long ones).
const DAYS_PER_DISPATCH: usize = 64;

/// WGSL constants of the layout of `upstream_sim::glacier_hourly_batch` and of the physics.
fn constants() -> String {
    use hb::{band as b, day_in as d, global as g, lane as l};
    let mut s = String::new();
    for (name, v) in [
        ("L_FIRST_BAND", l::FIRST_BAND),
        ("L_BANDS", l::BANDS),
        ("L_AREA", l::AREA),
        ("L_COUNT", l::COUNT),
        ("B_DZ", b::DZ),
        ("B_WEIGHT", b::WEIGHT),
        ("B_AREA", b::AREA),
        ("B_ICE_MM", b::ICE_MM),
        ("B_UNDERLYING", b::UNDERLYING),
        ("B_PRECIP_FACTOR", b::PRECIP_FACTOR),
        ("B_PRESSURE_RATIO", b::PRESSURE_RATIO),
        ("B_RADIATION_ROW", b::RADIATION_ROW),
        ("B_LANE", b::LANE),
        ("B_COUNT", b::COUNT),
        ("D_PRECIP", d::PRECIP),
        ("D_MEAN_C", d::MEAN_C),
        ("D_HALF_RANGE", d::HALF_RANGE),
        ("D_VAPOUR_KPA", d::VAPOUR_KPA),
        ("D_SHORTWAVE_MJ", d::SHORTWAVE_MJ),
        ("D_WIND", d::WIND),
        ("D_PRESSURE_KPA", d::PRESSURE_KPA),
        ("D_CLOUD", d::CLOUD),
        ("D_SIN_SIN", d::SIN_SIN),
        ("D_COS_COS", d::COS_COS),
        ("D_SUNSET", d::SUNSET),
        ("D_DAY", d::DAY),
        ("D_COUNT", d::COUNT),
        ("G_T_RAIN", g::T_RAIN),
        ("G_T_SNOW", g::T_SNOW),
        ("G_RAIN_CORRECTION", g::RAIN_CORRECTION),
        ("G_SNOW_CORRECTION", g::SNOW_CORRECTION),
        ("G_RESET_MM", g::RESET_MM),
        ("G_FRESH", g::FRESH),
        ("G_AGED", g::AGED),
        ("G_DECAY_DAYS", g::DECAY_DAYS),
        ("G_THIN_MM", g::THIN_MM),
        ("G_HOLDING", g::HOLDING),
        ("G_LAPSE", g::LAPSE),
        ("G_PRECIP_GRADIENT", g::PRECIP_GRADIENT),
        ("G_SNOW_EXCHANGE", g::SNOW_EXCHANGE),
        ("G_SNOW_RICHARDSON", g::SNOW_RICHARDSON),
        ("G_ICE_EXCHANGE", g::ICE_EXCHANGE),
        ("G_ICE_RICHARDSON", g::ICE_RICHARDSON),
        ("G_WIND_FACTOR", g::WIND_FACTOR),
        ("G_COUNT", g::COUNT),
        ("STATE", hb::STATE),
        ("OUT_COUNT", hb::OUT),
        ("ITERATIONS", gh::ITERATIONS),
    ] {
        s.push_str(&format!("const {name}: u32 = {v}u;\n"));
    }
    for (name, v) in [
        ("HOUR_MJ_PER_W", gh::HOUR_MJ_PER_W),
        ("EMISSIVITY", gh::EMISSIVITY),
        ("CP_AIR", gh::CP_AIR),
        ("R_DRY", gh::R_DRY),
        ("C_ICE", gh::C_ICE),
        ("C_WATER", gh::C_WATER),
        ("LATENT_FUSION", upstream_sim::snow::LATENT_FUSION),
        ("LATENT_SUBLIMATION", gh::LATENT_SUBLIMATION),
        ("LATENT_VAPORISATION", gh::LATENT_VAPORISATION),
        ("CONDUCTANCE_SNOW", gh::CONDUCTANCE_SNOW),
        ("CONDUCTANCE_ICE", gh::CONDUCTANCE_ICE),
        ("LAYER_MM", gh::LAYER_MM),
    ] {
        s.push_str(&format!("const {name}: f32 = {:?};\n", v as f32));
    }
    s
}

/// Buffers of one batch shape, reused as long as they are large enough.
struct Buffers {
    params: wgpu::Buffer,
    state: wgpu::Buffer,
    day: wgpu::Buffer,
    out: wgpu::Buffer,
    band_out: wgpu::Buffer,
    staging: wgpu::Buffer,
}

/// The hourly glacier engine on an adapter.
pub struct GpuGlacierHourly {
    dev: Arc<GpuDevice>,
    layout: wgpu::BindGroupLayout,
    bands: wgpu::ComputePipeline,
    units: wgpu::ComputePipeline,
    buffers: Mutex<Option<Buffers>>,
}

impl std::fmt::Debug for GpuGlacierHourly {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("GpuGlacierHourly").field(&self.dev).finish()
    }
}

impl GpuGlacierHourly {
    pub fn new(dev: Arc<GpuDevice>) -> Self {
        let module = dev
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("glacier hourly"),
                source: wgpu::ShaderSource::Wgsl(
                    format!(
                        "{}\n{}",
                        constants(),
                        include_str!("../shaders/glacier_hourly.wgsl")
                    )
                    .into(),
                ),
            });
        // One layout for both passes: the second does not use every buffer.
        let entry = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = |read_only: bool| wgpu::BufferBindingType::Storage { read_only };
        let layout = dev
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("glacier hourly"),
                entries: &[
                    entry(0, wgpu::BufferBindingType::Uniform),
                    entry(1, storage(true)),
                    entry(2, storage(false)),
                    entry(3, storage(true)),
                    entry(4, storage(false)),
                    entry(5, storage(false)),
                ],
            });
        let pipeline_layout = dev
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("glacier hourly"),
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
        let pipeline = |entry_point: &str| {
            dev.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry_point),
                    layout: Some(&pipeline_layout),
                    module: &module,
                    entry_point: Some(entry_point),
                    compilation_options: Default::default(),
                    cache: None,
                })
        };
        let (bands, units) = (pipeline("band_main"), pipeline("unit_main"));
        Self {
            dev,
            layout,
            bands,
            units,
            buffers: Mutex::new(None),
        }
    }

    fn buffers(&self, sizes: [u64; 5]) -> Result<Buffers, String> {
        use wgpu::BufferUsages as U;
        let make = |label: &str, size: u64, usage: U| {
            if usage.contains(U::STORAGE) && size > self.dev.max_binding() {
                return Err(format!("glacier hourly: {label} needs {size} bytes"));
            }
            Ok(self.dev.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size.max(16),
                usage,
                mapped_at_creation: false,
            }))
        };
        let [params, state, day, out, band_out] = sizes;
        let storage = U::STORAGE | U::COPY_DST;
        Ok(Buffers {
            params: make("params", params, storage)?,
            state: make("state", state, storage | U::COPY_SRC)?,
            day: make("day", day, storage)?,
            out: make("out", out, U::STORAGE | U::COPY_SRC)?,
            band_out: make("band out", band_out, U::STORAGE)?,
            staging: make("staging", out + state, U::MAP_READ | U::COPY_DST)?,
        })
    }
}

impl HourlyEngine for GpuGlacierHourly {
    fn run(&self, pack: &HourlyPack) -> Result<(Vec<f32>, Vec<f32>), String> {
        let d = &self.dev.device;
        let q = &self.dev.queue;
        let params = [
            pack.lane.as_slice(),
            &pack.band,
            &pack.global,
            &pack.radiation,
        ]
        .concat();
        let n_out = pack.days * pack.lanes * hb::OUT;
        let bytes = |n: usize| (n * 4) as u64;
        let sizes = [
            bytes(params.len()),
            bytes(pack.state.len()),
            bytes(pack.day.len()),
            bytes(n_out),
            bytes(pack.days.min(DAYS_PER_DISPATCH) * pack.bands * hb::OUT),
        ];
        let mut guard = self.buffers.lock().map_err(|e| e.to_string())?;
        let fits = guard.as_ref().is_some_and(|b| {
            [&b.params, &b.state, &b.day, &b.out, &b.band_out]
                .iter()
                .zip(sizes)
                .all(|(b, s)| b.size() >= s)
        });
        if !fits {
            *guard = Some(self.buffers(sizes)?);
        }
        let Some(b) = guard.as_ref() else {
            return Err("glacier hourly: no buffers".into());
        };
        q.write_buffer(&b.params, 0, bytemuck::cast_slice(&params));
        q.write_buffer(&b.state, 0, bytemuck::cast_slice(&pack.state));
        q.write_buffer(&b.day, 0, bytemuck::cast_slice(&pack.day));
        for first in (0..pack.days).step_by(DAYS_PER_DISPATCH) {
            let globals = [
                pack.lanes as u32,
                pack.bands as u32,
                (pack.days - first).min(DAYS_PER_DISPATCH) as u32,
                first as u32,
            ];
            let uniform = wgpu::util::DeviceExt::create_buffer_init(
                d,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("glacier hourly globals"),
                    contents: bytemuck::cast_slice(&globals),
                    usage: wgpu::BufferUsages::UNIFORM,
                },
            );
            let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("glacier hourly"),
                layout: &self.layout,
                entries: &[
                    crate::entry(0, &uniform),
                    crate::entry(1, &b.params),
                    crate::entry(2, &b.state),
                    crate::entry(3, &b.day),
                    crate::entry(4, &b.out),
                    crate::entry(5, &b.band_out),
                ],
            });
            let mut enc = d.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_compute_pass(&Default::default());
                pass.set_bind_group(0, &bind, &[]);
                pass.set_pipeline(&self.bands);
                pass.dispatch_workgroups(pack.bands.div_ceil(64) as u32, 1, 1);
                pass.set_pipeline(&self.units);
                pass.dispatch_workgroups(pack.lanes.div_ceil(16) as u32, 1, 1);
            }
            q.submit([enc.finish()]);
        }
        let mut enc = d.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&b.out, 0, &b.staging, 0, sizes[3]);
        enc.copy_buffer_to_buffer(&b.state, 0, &b.staging, sizes[3], sizes[1]);
        q.submit([enc.finish()]);
        let slice = b.staging.slice(..sizes[3] + sizes[1]);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        d.poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let result = {
            let view = slice.get_mapped_range().map_err(|e| e.to_string())?;
            let f: &[f32] = bytemuck::cast_slice(&view);
            (f[..n_out].to_vec(), f[n_out..].to_vec())
        };
        b.staging.unmap();
        Ok(result)
    }
}
