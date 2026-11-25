//! The land phase of basin days on the GPU ([`upstream_sim::land_batch::LandEngine`]): one
//! thread per lane (a unit of a basin or ensemble member) in WGSL (`shaders/land.wgsl`, and the
//! rain cascade in `shaders/cascade.wgsl`), f32 throughout, the tile state kept on the device
//! between steps.
//!
//! Precision: inputs and parameters are rounded to f32 on upload (derived constants are formed in
//! f64 on the host first), the tile stores are f32 on the device; every sum is formed by one
//! thread in a fixed order, so the results are identical run to run on one device and driver.
//! Sums over units and days are formed on the host in f64.

use std::fmt;
use std::sync::Arc;

use upstream_sim::land_batch::{
    DAY_IN, LandDay, LandEngine, LandOut, LandPack, LandRun, OUT, STATE, global, lane, out, tile,
};

use crate::{AdapterChoice, adapters, instance, pick};

/// The device of an adapter, shared by the engine and its runs.
pub struct GpuDevice {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    pub limits: wgpu::Limits,
}

impl fmt::Debug for GpuDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpuDevice")
            .field("adapter", &self.info.name)
            .finish()
    }
}

impl GpuDevice {
    /// Opens the chosen adapter with its own limits; `Err` when none matches.
    pub fn open(choice: &AdapterChoice) -> Result<Arc<Self>, String> {
        let inst = instance();
        let adapter = pick(adapters(&inst), choice)
            .ok_or_else(|| format!("no GPU adapter matches {choice:?}"))?;
        let info = adapter.get_info();
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("upstream-gpu land"),
            required_features: wgpu::Features::empty(),
            required_limits: limits.clone(),
            ..Default::default()
        }))
        .map_err(|e| format!("{}: {e}", info.name))?;
        Ok(Arc::new(Self {
            device,
            queue,
            info,
            limits,
        }))
    }

    /// Adapter name and backend, for the interface.
    pub fn describe(&self) -> String {
        format!("{} ({:?})", self.info.name, self.info.backend)
    }

    /// Largest buffer that can be bound as storage, bytes.
    pub fn max_binding(&self) -> u64 {
        self.limits
            .max_storage_buffer_binding_size
            .min(self.limits.max_buffer_size)
    }
}

/// WGSL constants of the flat layout of `upstream_sim::land_batch`, prepended to the shaders.
pub fn layout_constants() -> String {
    let mut s = String::new();
    let mut c = |name: &str, v: usize| s.push_str(&format!("const {name}: u32 = {v}u;\n"));
    c("LANE_COUNT", lane::COUNT);
    c("TILE_COUNT", tile::COUNT);
    c("OUT_COUNT", OUT);
    for (n, v) in [
        ("L_RAIN_CORRECTION", lane::RAIN_CORRECTION),
        ("L_SNOW_CORRECTION", lane::SNOW_CORRECTION),
        ("L_DEGREE_DAY", lane::DEGREE_DAY),
        ("L_T_RAIN", lane::T_RAIN),
        ("L_T_SNOW", lane::T_SNOW),
        ("L_T_MELT", lane::T_MELT),
        ("L_LP_RATIO", lane::LP_RATIO),
        ("L_BETA", lane::BETA),
        ("L_DRAIN0", lane::DRAIN0),
        ("L_DRAIN1", lane::DRAIN1),
        ("L_DRAIN2", lane::DRAIN2),
        ("L_UPPER_THRESHOLD", lane::UPPER_THRESHOLD),
        ("L_PERCOLATION", lane::PERCOLATION),
        ("L_FROST", lane::FROST),
        ("L_FROST_DECAY", lane::FROST_DECAY),
        ("L_FROST_K_COLD", lane::FROST_K_COLD),
        ("L_FROST_K_WARM", lane::FROST_K_WARM),
        ("L_FROST_DENSITY", lane::FROST_DENSITY),
        ("L_FROST_THAWED", lane::FROST_THAWED),
        ("L_FROST_FROZEN", lane::FROST_FROZEN),
        ("L_LAYERS", lane::LAYERS),
        ("L_UPTAKE_CRITICAL", lane::UPTAKE_CRITICAL),
        ("L_REPELLENCY", lane::REPELLENCY),
        ("L_REPELLENCY_WETNESS", lane::REPELLENCY_WETNESS),
        ("L_PRESSURE", lane::PRESSURE),
        ("L_DISCONNECTED", lane::DISCONNECTED),
        ("L_FIRST_TILE", lane::FIRST_TILE),
        ("L_TILES", lane::TILES),
        ("L_UNIT", lane::UNIT),
        ("L_HOURS_SLOT", lane::HOURS_SLOT),
        ("T_SHARE", tile::SHARE),
        ("T_IMPERVIOUS", tile::IMPERVIOUS),
        ("T_KC_MIN", tile::KC_MIN),
        ("T_KC_MAX", tile::KC_MAX),
        ("T_LAI_MIN", tile::LAI_MIN),
        ("T_LAI_MAX", tile::LAI_MAX),
        ("T_LAI_STORAGE", tile::LAI_STORAGE),
        ("T_WET_EVAP", tile::WET_EVAP),
        ("T_MELT_SCALE", tile::MELT_SCALE),
        ("T_CO2_SENSITIVITY", tile::CO2_SENSITIVITY),
        ("T_CO2_ON", tile::CO2_ON),
        ("T_FIELD_CAPACITY", tile::FIELD_CAPACITY),
        ("T_TOP", tile::TOP),
        ("T_SUB", tile::SUB),
        ("T_ROOT_TOP", tile::ROOT_TOP),
        ("T_INFILTRATION", tile::INFILTRATION),
        ("T_INFILTRATION_HOURS", tile::INFILTRATION_HOURS),
        ("G_PEAK_DOY", global::PEAK_DOY),
        ("G_KC_SCALE", global::KC_SCALE),
        ("G_INTERCEPTION_SCALE", global::INTERCEPTION_SCALE),
        ("G_WIND", global::WIND),
        ("G_CO2_PPM", global::CO2_PPM),
        ("G_CO2_REFERENCE", global::CO2_REFERENCE),
        ("G_CO2_SLOPE", global::CO2_SLOPE),
        ("G_LOWER_ZONE", global::LOWER_ZONE),
        ("O_RAIN", out::RAIN),
        ("O_SNOWFALL", out::SNOWFALL),
        ("O_MELT", out::MELT),
        ("O_ET", out::ET),
        ("O_RECHARGE", out::RECHARGE),
        ("O_PERCOLATION", out::PERCOLATION),
        ("O_FAST", out::FAST),
        ("O_INTERFLOW", out::INTERFLOW),
        ("O_BASEFLOW", out::BASEFLOW),
        ("O_STATE", out::STATE),
        ("O_SEALED", out::SEALED),
        ("MODE_HOURS", upstream_sim::land_batch::MODE_HOURS as usize),
        ("MODE_SYNC", upstream_sim::land_batch::MODE_SYNC as usize),
        (
            "MODE_ENGINE_HOURS",
            upstream_sim::land_batch::MODE_ENGINE_HOURS as usize,
        ),
    ] {
        c(n, v);
    }
    s
}

/// The land shader with its constants and the rain cascade.
fn land_source() -> String {
    format!(
        "{}\n{}\n{}",
        layout_constants(),
        include_str!("../shaders/land.wgsl"),
        include_str!("../shaders/cascade.wgsl")
    )
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    lanes: u32,
    day_of_year: u32,
    tiles: u32,
    flags: u32,
    hours_day_lo: u32,
    hours_day_hi: u32,
    hours_seed_lo: u32,
    hours_seed_hi: u32,
    days: u32,
    slots: u32,
    pad: [u32; 2],
    g: [f32; 8],
}

/// The land engine on a GPU.
pub struct GpuLand {
    dev: Arc<GpuDevice>,
    pipeline: wgpu::ComputePipeline,
    /// Cascade parameters as the shader reads them (`cascade.wgsl`); empty without a cascade.
    cascade: Vec<f32>,
}

impl fmt::Debug for GpuLand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpuLand")
            .field("adapter", &self.dev.info.name)
            .finish()
    }
}

impl GpuLand {
    /// The engine on `dev`; `cascade` the rain cascade of the region when the engine is to draw
    /// the hourly rain (`None`: the hours come from the CPU).
    pub fn new(
        dev: Arc<GpuDevice>,
        cascade: Option<&upstream_sim::rain_cascade::CascadeParams>,
    ) -> Result<Self, String> {
        let module = dev
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("land"),
                source: wgpu::ShaderSource::Wgsl(land_source().into()),
            });
        let pipeline = dev
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("land"),
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
        Ok(Self {
            dev,
            pipeline,
            cascade: cascade.map(crate::cascade::flatten).unwrap_or_default(),
        })
    }

    pub fn device(&self) -> &Arc<GpuDevice> {
        &self.dev
    }
}

impl LandEngine for GpuLand {
    fn name(&self) -> String {
        self.dev.info.name.clone()
    }

    fn draws_hours(&self) -> bool {
        !self.cascade.is_empty()
    }

    fn open(&self, pack: &LandPack, max_days: usize) -> Result<Box<dyn LandRun>, String> {
        Ok(Box::new(GpuLandRun::new(self, pack, max_days.max(1))?))
    }

    fn max_days(&self, lanes: usize) -> usize {
        // The outputs of a block in one storage binding, at most a quarter of the device's
        // limit and 512 MB.
        let per_day = (lanes.max(1) * (OUT + 24)) as u64 * 4;
        let budget = (self.dev.max_binding() / 4).min(512 << 20);
        ((budget / per_day) as usize).clamp(1, 366)
    }
}

fn f32s(v: &[f64]) -> Vec<f32> {
    v.iter().map(|&x| x as f32).collect()
}

/// A batch on the GPU.
pub struct GpuLandRun {
    dev: Arc<GpuDevice>,
    pipeline: wgpu::ComputePipeline,
    lanes: usize,
    tiles: usize,
    slots: usize,
    max_days: usize,
    globals: Globals,
    uniform: wgpu::Buffer,
    lane_p: wgpu::Buffer,
    tile_p: wgpu::Buffer,
    tile_s: wgpu::Buffer,
    day: wgpu::Buffer,
    outb: wgpu::Buffer,
    hours_state: wgpu::Buffer,
    staging: wgpu::Buffer,
    /// Floats of the output buffer (largest block).
    out_cap: usize,
    bind: wgpu::BindGroup,
}

impl GpuLandRun {
    fn new(engine: &GpuLand, pack: &LandPack, max_days: usize) -> Result<Self, String> {
        let dev = Arc::clone(&engine.dev);
        let d = &dev.device;
        let lanes = pack.lanes.max(1);
        let tiles = pack.tiles.max(1);
        if lanes.div_ceil(64) > 65_535 {
            return Err(format!("{lanes} lanes exceed one dispatch"));
        }
        let max = dev.max_binding();
        let buf = |label: &str,
                   bytes: usize,
                   usage: wgpu::BufferUsages|
         -> Result<wgpu::Buffer, String> {
            let size = (bytes.max(16) as u64).div_ceil(4) * 4;
            if size > max {
                return Err(format!(
                    "{label}: {size} bytes exceed the device's storage binding limit of {max}"
                ));
            }
            Ok(d.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            }))
        };
        use wgpu::BufferUsages as U;
        let storage = U::STORAGE | U::COPY_DST;
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("land globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: U::UNIFORM | U::COPY_DST,
            mapped_at_creation: false,
        });
        let lane_p = buf("lane params", lanes * lane::COUNT * 4, storage)?;
        let tile_p = buf("tile params", tiles * tile::COUNT * 4, storage)?;
        let tile_s = buf("tile state", tiles * STATE * 4, storage | U::COPY_SRC)?;
        let slots = pack.slots;
        let day = buf("day", lanes * (max_days * DAY_IN + STATE + 24) * 4, storage)?;
        let out_len = max_days * lanes * OUT + tiles + max_days * slots * 24;
        let outb = buf("out", out_len * 4, U::STORAGE | U::COPY_SRC)?;
        let cascade_len = engine.cascade.len().max(4);
        let cascade = buf("cascade", cascade_len * 4, storage)?;
        if !engine.cascade.is_empty() {
            dev.queue
                .write_buffer(&cascade, 0, bytemuck::cast_slice(&engine.cascade));
        }
        let hours_state = buf("hours", lanes * 24 * 4, storage | U::COPY_SRC)?;
        let staging = |label: &str, bytes: usize| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.max(16) as u64).div_ceil(4) * 4,
                usage: U::MAP_READ | U::COPY_DST,
                mapped_at_creation: false,
            })
        };
        // One staging buffer for everything read back after a step: the outputs, the tile state
        // and the hours (one mapping per step).
        let staging = staging("staging", (out_len + tiles * STATE + lanes * 24) * 4);
        let layout = engine.pipeline.get_bind_group_layout(0);
        let e = crate::entry;
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("land"),
            layout: &layout,
            entries: &[
                e(0, &uniform),
                e(1, &lane_p),
                e(2, &tile_p),
                e(3, &tile_s),
                e(4, &day),
                e(5, &outb),
                e(6, &cascade),
                e(7, &hours_state),
            ],
        });
        let mut run = Self {
            dev,
            pipeline: engine.pipeline.clone(),
            lanes: pack.lanes,
            tiles: pack.tiles,
            slots,
            max_days,
            globals: Globals {
                lanes: pack.lanes as u32,
                day_of_year: 1,
                tiles: pack.tiles as u32,
                flags: u32::from(!engine.cascade.is_empty()),
                hours_day_lo: 0,
                hours_day_hi: 0,
                hours_seed_lo: 0,
                hours_seed_hi: 0,
                days: 1,
                slots: slots as u32,
                pad: [0; 2],
                g: [0.0; 8],
            },
            uniform,
            lane_p,
            tile_p,
            tile_s,
            day,
            outb,
            hours_state,
            staging,
            out_cap: out_len,
            bind,
        };
        run.set_static(pack)?;
        Ok(run)
    }

    /// Maps `staging` and copies the sections `ranges` (in f32 values) out of it.
    fn read(
        &self,
        staging: &wgpu::Buffer,
        len: usize,
        ranges: &[std::ops::Range<usize>],
    ) -> Result<Vec<Vec<f32>>, String> {
        let slice = staging.slice(..(len.max(1) * 4) as u64);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.dev
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let v = {
            let view = slice.get_mapped_range().map_err(|e| e.to_string())?;
            let f: &[f32] = bytemuck::cast_slice(&view);
            ranges.iter().map(|r| f[r.clone()].to_vec()).collect()
        };
        staging.unmap();
        Ok(v)
    }
}

impl LandRun for GpuLandRun {
    fn set_static(&mut self, pack: &LandPack) -> Result<(), String> {
        if pack.lanes != self.lanes || pack.tiles != self.tiles {
            return Err("land run: the batch changed its shape".into());
        }
        let q = &self.dev.queue;
        if !pack.lane.is_empty() {
            q.write_buffer(&self.lane_p, 0, bytemuck::cast_slice(&f32s(&pack.lane)));
        }
        if !pack.tile.is_empty() {
            q.write_buffer(&self.tile_p, 0, bytemuck::cast_slice(&f32s(&pack.tile)));
        }
        for (g, v) in self.globals.g.iter_mut().zip(&pack.global) {
            *g = *v as f32;
        }
        Ok(())
    }

    fn set_state(&mut self, state: &[f32]) -> Result<(), String> {
        if state.len() != self.tiles * STATE {
            return Err("land run: state of the wrong size".into());
        }
        if !state.is_empty() {
            self.dev
                .queue
                .write_buffer(&self.tile_s, 0, bytemuck::cast_slice(state));
        }
        Ok(())
    }

    fn set_hours_state(&mut self, hours: &[f32]) -> Result<(), String> {
        if hours.len() != self.lanes * 24 {
            return Err("land run: hours of the wrong size".into());
        }
        if !hours.is_empty() {
            self.dev
                .queue
                .write_buffer(&self.hours_state, 0, bytemuck::cast_slice(hours));
        }
        Ok(())
    }

    fn step(&mut self, day: &LandDay, read_tiles: bool) -> Result<LandOut, String> {
        if self.lanes == 0 {
            return Ok(LandOut::default());
        }
        let days = day.days.max(1);
        if days > self.max_days {
            return Err(format!(
                "land run: a block of {days} days, opened for {}",
                self.max_days
            ));
        }
        if day.input.len() != days * self.lanes * DAY_IN {
            return Err("land run: day inputs of the wrong size".into());
        }
        let started = std::time::Instant::now();
        let q = &self.dev.queue;
        self.globals.day_of_year = day.day_of_year;
        self.globals.days = days as u32;
        self.globals.hours_day_lo = day.hours_day as u32;
        self.globals.hours_day_hi = (day.hours_day >> 32) as u32;
        self.globals.hours_seed_lo = day.hours_seed as u32;
        self.globals.hours_seed_hi = (day.hours_seed >> 32) as u32;
        q.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.globals));
        q.write_buffer(&self.day, 0, bytemuck::cast_slice(&day.input));
        let columns_at = (days * self.lanes * DAY_IN * 4) as u64;
        if !day.columns.is_empty() {
            q.write_buffer(&self.day, columns_at, bytemuck::cast_slice(&day.columns));
        }
        if !day.hours.is_empty() {
            q.write_buffer(
                &self.day,
                columns_at + (self.lanes * STATE * 4) as u64,
                bytemuck::cast_slice(&day.hours),
            );
        }
        let engine_hours = self.globals.flags != 0;
        let lanes_out = days * self.lanes * OUT;
        let slots_len = days * self.slots * 24;
        let out_len = lanes_out + self.tiles + slots_len;
        let mut enc = self
            .dev
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.dispatch_workgroups(self.lanes.div_ceil(64) as u32, 1, 1);
        }
        enc.copy_buffer_to_buffer(&self.outb, 0, &self.staging, 0, (out_len * 4) as u64);
        let tiles_at = self.out_cap;
        let hours_at = tiles_at + self.tiles * STATE;
        if read_tiles {
            enc.copy_buffer_to_buffer(
                &self.tile_s,
                0,
                &self.staging,
                (tiles_at * 4) as u64,
                (self.tiles * STATE * 4) as u64,
            );
        }
        if engine_hours {
            enc.copy_buffer_to_buffer(
                &self.hours_state,
                0,
                &self.staging,
                (hours_at * 4) as u64,
                (self.lanes * 24 * 4) as u64,
            );
        }
        q.submit([enc.finish()]);
        let submitted = started.elapsed().as_secs_f64();
        let empty = 0..0;
        let mut parts = self
            .read(
                &self.staging,
                hours_at + self.lanes * 24,
                &[
                    0..lanes_out,
                    if read_tiles {
                        lanes_out..lanes_out + self.tiles
                    } else {
                        empty.clone()
                    },
                    lanes_out + self.tiles..out_len,
                    if read_tiles {
                        tiles_at..hours_at
                    } else {
                        empty.clone()
                    },
                    if engine_hours {
                        hours_at..hours_at + self.lanes * 24
                    } else {
                        empty
                    },
                ],
            )?
            .into_iter();
        let mut next = || parts.next().unwrap_or_default();
        let result = LandOut {
            lane: next(),
            tile_et: next(),
            slot_hours: next(),
            tile_state: next(),
            hours: next(),
        };
        if crate::timing() {
            eprintln!(
                "upstream-gpu land: {days} days x {} lanes: upload {:.4} s, kernel and read {:.4} s ({} MB out)",
                self.lanes,
                submitted,
                started.elapsed().as_secs_f64() - submitted,
                out_len * 4 / 1_000_000
            );
        }
        Ok(result)
    }
}
