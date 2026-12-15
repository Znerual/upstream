//! GPU implementation of the pair statistics of the weather-generator fit
//! ([`upstream_sim::weather::pairs::PairStatistics`]) with `wgpu` compute shaders in WGSL.
//!
//! `wgpu` runs on Vulkan (Linux, Windows; NVIDIA, AMD, Intel), Metal (macOS) and DX12
//! (Windows) and needs no vendor toolkit: only the graphics driver. The kernels use f32 only
//! (64-bit floats in shaders are not portable):
//!
//! Data layout as in `upstream_sim::weather::pairs`: one row per unit (or series), days along the
//! row.
//!
//! - cross products `X X^T` (and `X Y^T`): 64 x 64 output blocks per workgroup, days streamed
//!   through workgroup memory; partial sums of 16 products are added with Kahan compensation and
//!   the host forms `s - c` in f64 (`shaders/gemm_nt.wgsl`);
//! - joint counts of flags: bit-packed days and `popcount`, exact integers
//!   (`shaders/joint_counts.wgsl`);
//! - tetrachoric correlations: one thread per pair, bisection as on the CPU, in f32
//!   (`shaders/tetrachoric.wgsl`; pairs with |rho| >= 0.99, where f32 is not accurate enough,
//!   are solved again on the CPU in f64), or entirely on the CPU in f64 from the exact counts
//!   ([`GpuOptions::tetrachoric_on_gpu`]).
//!
//! Every output element is accumulated by one thread in a fixed order; there are no atomics,
//! so the results are identical run to run on the same device and driver. Different vendors
//! may differ in the last bits (transcendental functions, fused multiply-add).

pub mod cascade;
pub mod compare;
pub mod glacier_hourly;
pub mod land;

use std::fmt;

use upstream_sim::weather::numeric::tetrachoric;
use upstream_sim::weather::pairs::{self, PairStatistics};
use wgpu::util::DeviceExt;

/// PCI vendor IDs.
const VENDOR_NVIDIA: u32 = 0x10de;
const VENDOR_AMD: u32 = 0x1002;
const VENDOR_INTEL: u32 = 0x8086;

/// Which adapter to use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterChoice {
    /// The first discrete GPU, else the first integrated GPU (software renderers are skipped).
    Auto,
    Nvidia,
    Amd,
    Intel,
    /// Index into [`list_adapters`].
    Index(usize),
}

impl std::str::FromStr for AdapterChoice {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "auto" | "" => Ok(Self::Auto),
            "nvidia" => Ok(Self::Nvidia),
            "amd" => Ok(Self::Amd),
            "intel" => Ok(Self::Intel),
            other => other.parse::<usize>().map(Self::Index).map_err(|_| {
                format!("unknown GPU adapter {s:?} (auto, nvidia, amd, intel or an index)")
            }),
        }
    }
}

/// Precision and placement options of the GPU kernels.
#[derive(Clone, Copy, Debug)]
pub struct GpuOptions {
    /// Kahan-compensated accumulation in the cross-product kernel (default true).
    pub kahan: bool,
    /// Tetrachoric root finding on the GPU in f32 (default true); false runs it on the CPU in
    /// f64 from the GPU's exact joint counts, which reproduces the CPU fit bit for bit.
    pub tetrachoric_on_gpu: bool,
}

impl Default for GpuOptions {
    fn default() -> Self {
        Self {
            kahan: true,
            tetrachoric_on_gpu: true,
        }
    }
}

fn instance() -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN | wgpu::Backends::METAL | wgpu::Backends::DX12;
    wgpu::Instance::new(desc)
}

fn adapters(inst: &wgpu::Instance) -> Vec<wgpu::Adapter> {
    pollster::block_on(inst.enumerate_adapters(wgpu::Backends::all()))
}

/// Description of every adapter wgpu finds, in index order.
pub fn list_adapters() -> Vec<String> {
    adapters(&instance())
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let info = a.get_info();
            format!(
                "{i}: {} ({:?}, {:?}, vendor {:#06x}, driver {} {})",
                info.name,
                info.device_type,
                info.backend,
                info.vendor,
                info.driver,
                info.driver_info
            )
        })
        .collect()
}

fn pick(list: Vec<wgpu::Adapter>, choice: &AdapterChoice) -> Option<wgpu::Adapter> {
    use wgpu::DeviceType::{DiscreteGpu, IntegratedGpu};
    let hardware =
        |a: &wgpu::Adapter| matches!(a.get_info().device_type, DiscreteGpu | IntegratedGpu);
    let vendor = |v: u32| move |a: &wgpu::Adapter| hardware(a) && a.get_info().vendor == v;
    match choice {
        AdapterChoice::Index(i) => list.into_iter().nth(*i),
        AdapterChoice::Nvidia => list.into_iter().find(vendor(VENDOR_NVIDIA)),
        AdapterChoice::Amd => list.into_iter().find(vendor(VENDOR_AMD)),
        AdapterChoice::Intel => list.into_iter().find(vendor(VENDOR_INTEL)),
        AdapterChoice::Auto => {
            let discrete = list
                .iter()
                .position(|a| a.get_info().device_type == DiscreteGpu);
            let integrated = list
                .iter()
                .position(|a| a.get_info().device_type == IntegratedGpu);
            discrete
                .or(integrated)
                .and_then(|i| list.into_iter().nth(i))
        }
    }
}

struct Pipelines {
    gemm_kahan_sym: wgpu::ComputePipeline,
    gemm_kahan: wgpu::ComputePipeline,
    gemm_plain_sym: wgpu::ComputePipeline,
    gemm_plain: wgpu::ComputePipeline,
    counts: wgpu::ComputePipeline,
    tetrachoric: wgpu::ComputePipeline,
}

/// Pair statistics on a GPU adapter.
pub struct GpuPairs {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: wgpu::AdapterInfo,
    pipelines: Pipelines,
    /// Largest storage binding and buffer, bytes.
    max_binding: u64,
    pub options: GpuOptions,
}

impl fmt::Debug for GpuPairs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpuPairs")
            .field("adapter", &self.info.name)
            .field("options", &self.options)
            .finish()
    }
}

/// GPU tetrachoric correlations with a magnitude above this are recomputed on the CPU in f64.
/// Measured on the country forcing (1,216 units, January): below 0.995 the f32 root differs
/// from the f64 one by less than 8e-7, above by up to 1e-3.
pub const TETRACHORIC_REFINE_ABOVE: f64 = 0.99;

/// Output block edge of the tiled kernels.
const TB: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GemmDims {
    days: u32,
    p: u32,
    q: u32,
    row0: u32,
    rows: u32,
    pad: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CountDims {
    words: u32,
    series: u32,
    row0: u32,
    rows: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct TetraParams {
    series: u32,
    nodes: u32,
    pad: [u32; 2],
}

impl GpuPairs {
    /// Opens the chosen adapter; `Err` when none matches (callers fall back to the CPU).
    pub fn new(choice: &AdapterChoice, options: GpuOptions) -> Result<Self, String> {
        let inst = instance();
        let adapter = pick(adapters(&inst), choice)
            .ok_or_else(|| format!("no GPU adapter matches {choice:?}"))?;
        let info = adapter.get_info();
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("upstream-gpu"),
            required_features: wgpu::Features::empty(),
            required_limits: limits.clone(),
            ..Default::default()
        }))
        .map_err(|e| format!("{}: {e}", info.name))?;
        let max_binding = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let pipelines = Pipelines::new(&device);
        Ok(Self {
            device,
            queue,
            info,
            pipelines,
            max_binding,
            options,
        })
    }

    pub fn adapter_name(&self) -> &str {
        &self.info.name
    }

    fn storage(&self, label: &str, bytes: &[u8]) -> wgpu::Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE,
            })
    }

    fn uniform(&self, bytes: &[u8]) -> wgpu::Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("dims"),
                contents: bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            })
    }

    fn output(&self, size: u64) -> (wgpu::Buffer, wgpu::Buffer) {
        let out = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("out"),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("staging"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        (out, staging)
    }

    /// Dispatches `pipeline`, copies `size` bytes of `out` back and hands them to `read`.
    #[allow(clippy::too_many_arguments)]
    fn run<R>(
        &self,
        pipeline: &wgpu::ComputePipeline,
        entries: &[wgpu::BindGroupEntry<'_>],
        groups: (u32, u32),
        out: &wgpu::Buffer,
        staging: &wgpu::Buffer,
        size: u64,
        read: impl FnOnce(&[u8]) -> R,
    ) -> Result<R, String> {
        let started = std::time::Instant::now();
        let layout = pipeline.get_bind_group_layout(0);
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(groups.0, groups.1, 1);
        }
        enc.copy_buffer_to_buffer(out, 0, staging, 0, size);
        self.queue.submit([enc.finish()]);
        let slice = staging.slice(..size);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let waited = started.elapsed().as_secs_f64();
        let result = {
            let view = slice.get_mapped_range().map_err(|e| e.to_string())?;
            read(&view)
        };
        staging.unmap();
        if timing() {
            eprintln!(
                "upstream-gpu: {groups:?} workgroups: dispatch and copy {:.3} s, host read {:.3} s ({} MB)",
                waited,
                started.elapsed().as_secs_f64() - waited,
                size / 1_000_000
            );
        }
        Ok(result)
    }

    /// Output rows per dispatch so that one band fits the binding limit; a multiple of 64.
    fn band_rows(&self, p: usize, row_bytes: usize) -> usize {
        let rows = (self.max_binding as usize / row_bytes.max(1)) / TB * TB;
        rows.clamp(TB, p.div_ceil(TB) * TB)
    }

    /// `out[i][j] = sum_d x[i][d] y[j][d]` for `x: p x len`, `y: q x len` (`out` is `p x q`); with
    /// `y = None` (`y = x`, symmetric) only the upper triangle is computed and then mirrored.
    /// Each sum is formed as `s - c` in f64 from the Kahan sum `s` and its compensation `c`.
    pub fn gemm_nt(
        &self,
        x: &[f32],
        y: Option<&[f32]>,
        len: usize,
        p: usize,
        q: usize,
        out: &mut [f64],
    ) -> Result<(), String> {
        let symmetric = y.is_none();
        if x.len() != p * len || y.is_some_and(|y| y.len() != q * len) || out.len() != p * q {
            return Err("gemm_nt: sizes do not match".into());
        }
        let pipe = match (self.options.kahan, symmetric) {
            (true, true) => &self.pipelines.gemm_kahan_sym,
            (true, false) => &self.pipelines.gemm_kahan,
            (false, true) => &self.pipelines.gemm_plain_sym,
            (false, false) => &self.pipelines.gemm_plain,
        };
        let xb = self.storage("x", bytemuck::cast_slice(x));
        let yb = y.map(|y| self.storage("y", bytemuck::cast_slice(y)));
        let yref = yb.as_ref().unwrap_or(&xb);
        let row_bytes = q * 8;
        let band = self.band_rows(p, row_bytes);
        let (ob, sb) = self.output((band * row_bytes) as u64);
        let mut row0 = 0;
        while row0 < p {
            let rows = band.min(p - row0);
            let dims = GemmDims {
                days: len as u32,
                p: p as u32,
                q: q as u32,
                row0: row0 as u32,
                rows: rows as u32,
                pad: [0; 3],
            };
            let ub = self.uniform(bytemuck::bytes_of(&dims));
            let size = (rows * row_bytes) as u64;
            let band_out = &mut out[row0 * q..(row0 + rows) * q];
            self.run(
                pipe,
                &[entry(0, &ub), entry(1, &xb), entry(2, yref), entry(3, &ob)],
                (q.div_ceil(TB) as u32, rows.div_ceil(TB) as u32),
                &ob,
                &sb,
                size,
                |bytes| {
                    let sc: &[[f32; 2]] = bytemuck::cast_slice(bytes);
                    for r in 0..rows {
                        let i = row0 + r;
                        let from = if symmetric { i.min(q) } else { 0 };
                        for j in from..q {
                            let [s, c] = sc[r * q + j];
                            band_out[r * q + j] = f64::from(s) - f64::from(c);
                        }
                    }
                },
            )?;
            row0 += rows;
        }
        if symmetric {
            mirror_upper(out, p);
        }
        Ok(())
    }

    /// Joint counts from the 64-bit bit sets of `pairs::pack_flags` (`units x words`).
    fn joint_counts_gpu(
        &self,
        bits: &[u64],
        units: usize,
        words: usize,
    ) -> Result<Vec<u32>, String> {
        if bits.len() != units * words {
            return Err("joint_counts: sizes do not match".into());
        }
        let mut out = vec![0u32; units * units];
        if units == 0 || words == 0 {
            return Ok(out);
        }
        // Little endian: each 64-bit word is read as its low and then its high 32 bits.
        let bb = self.storage("bits", bytemuck::cast_slice(bits));
        let row_bytes = units * 4;
        let band = self.band_rows(units, row_bytes);
        let (ob, sb) = self.output((band * row_bytes) as u64);
        let mut row0 = 0;
        while row0 < units {
            let rows = band.min(units - row0);
            let dims = CountDims {
                words: (2 * words) as u32,
                series: units as u32,
                row0: row0 as u32,
                rows: rows as u32,
            };
            let ub = self.uniform(bytemuck::bytes_of(&dims));
            let size = (rows * row_bytes) as u64;
            let band_out = &mut out[row0 * units..(row0 + rows) * units];
            self.run(
                &self.pipelines.counts,
                &[entry(0, &ub), entry(1, &bb), entry(2, &ob)],
                (units.div_ceil(TB) as u32, rows.div_ceil(TB) as u32),
                &ob,
                &sb,
                size,
                |bytes| {
                    let c: &[u32] = bytemuck::cast_slice(bytes);
                    for r in 0..rows {
                        let i = row0 + r;
                        band_out[r * units + i..(r + 1) * units]
                            .copy_from_slice(&c[r * units + i..(r + 1) * units]);
                    }
                },
            )?;
            row0 += rows;
        }
        mirror_upper(&mut out, units);
        Ok(out)
    }

    fn tetrachoric_gpu(
        &self,
        t: &[f64],
        p_both: &[f64],
        units: usize,
        rule: &(Vec<f64>, Vec<f64>),
    ) -> Result<Vec<f64>, String> {
        let s = units;
        if t.len() != s || p_both.len() != s * s {
            return Err("tetrachoric_matrix: sizes do not match".into());
        }
        let size = (s * s * 4) as u64;
        if size > self.max_binding || s < 2 {
            return Ok(pairs::tetrachoric_matrix(t, p_both, units, rule));
        }
        let t32: Vec<f32> = t.iter().map(|&v| v as f32).collect();
        let p32: Vec<f32> = p_both.iter().map(|&v| v as f32).collect();
        let nodes: Vec<[f32; 2]> = rule
            .0
            .iter()
            .zip(&rule.1)
            .map(|(&a, &b)| [a as f32, b as f32])
            .collect();
        let prm = TetraParams {
            series: s as u32,
            nodes: nodes.len() as u32,
            pad: [0; 2],
        };
        let ub = self.uniform(bytemuck::bytes_of(&prm));
        let tb = self.storage("t", bytemuck::cast_slice(&t32));
        let pb = self.storage("p_both", bytemuck::cast_slice(&p32));
        let rb = self.storage("rule", bytemuck::cast_slice(&nodes));
        let (ob, sb) = self.output(size);
        let groups = s.div_ceil(16) as u32;
        let r32: Vec<f32> = self.run(
            &self.pipelines.tetrachoric,
            &[
                entry(0, &ub),
                entry(1, &tb),
                entry(2, &pb),
                entry(3, &rb),
                entry(4, &ob),
            ],
            (groups, groups),
            &ob,
            &sb,
            size,
            |bytes| bytemuck::cast_slice(bytes).to_vec(),
        )?;
        let mut r = vec![0.0; s * s];
        for i in 0..s {
            r[i * s + i] = 1.0;
            for j in i + 1..s {
                let mut v = f64::from(r32[i * s + j]);
                // Near |rho| = 1 the joint probability hardly changes with rho, so the f32 root
                // is off by up to 1e-3; these few pairs are solved again in f64.
                if v.abs() >= TETRACHORIC_REFINE_ABOVE {
                    v = tetrachoric(t[i], t[j], p_both[i * s + j], rule);
                }
                r[i * s + j] = v;
                r[j * s + i] = v;
            }
        }
        Ok(r)
    }

    fn masked_correlation_gpu(
        &self,
        scores: &[f32],
        units: usize,
        days: usize,
        min_count: usize,
    ) -> Result<Vec<f64>, String> {
        if scores.len() != units * days {
            return Err("masked_correlation: sizes do not match".into());
        }
        let finite = pairs::pack_flags(units, days, |u, d| scores[u * days + d].is_finite());
        let count = self.joint_counts_gpu(&finite, units, pairs::words(days))?;
        let a: Vec<f32> = scores
            .iter()
            .map(|&v| if v.is_finite() { v } else { 0.0 })
            .collect();
        let a2: Vec<f32> = a.iter().map(|&v| v * v).collect();
        let m: Vec<f32> = scores
            .iter()
            .map(|v| f32::from(u8::from(v.is_finite())))
            .collect();
        let mut cross = vec![0.0; units * units];
        self.gemm_nt(&a, None, days, units, units, &mut cross)?;
        // square[i][j] = sum of a_i^2 over the days on which a_j is finite too.
        let mut square = vec![0.0; units * units];
        self.gemm_nt(&a2, Some(&m), days, units, units, &mut square)?;
        let mut r = vec![0.0; units * units];
        for i in 0..units {
            r[i * units + i] = 1.0;
            for j in i + 1..units {
                let (sab, saa, sbb) = (
                    cross[i * units + j],
                    square[i * units + j],
                    square[j * units + i],
                );
                let c = if count[i * units + j] as usize >= min_count {
                    (sab / (saa * sbb).sqrt().max(1e-12)).clamp(-0.999, 0.999)
                } else {
                    f64::NAN
                };
                r[i * units + j] = c;
                r[j * units + i] = c;
            }
        }
        Ok(r)
    }

    fn cross_products_gpu(
        &self,
        rows: &[f64],
        n: usize,
        len: usize,
        out: &mut [f64],
    ) -> Result<(), String> {
        let x: Vec<f32> = rows.iter().map(|&v| v as f32).collect();
        self.gemm_nt(&x, None, len, n, n, out)
    }

    fn fallback(&self, stage: &str, e: &str) {
        eprintln!(
            "upstream-gpu: {stage} failed on {} ({e}); computed on the CPU",
            self.info.name
        );
    }
}

/// Whether to print the time of each dispatch (`UPSTREAM_GPU_TIMING=1`).
fn timing() -> bool {
    std::env::var_os("UPSTREAM_GPU_TIMING").is_some_and(|v| v == "1")
}

/// Copies the upper triangle of a square `n x n` matrix to the lower one, in 64 x 64 blocks.
fn mirror_upper<T: Copy>(m: &mut [T], n: usize) {
    const B: usize = 64;
    for bi in (0..n).step_by(B) {
        for bj in (0..=bi).step_by(B) {
            for i in bi..(bi + B).min(n) {
                for j in bj..(bj + B).min(i) {
                    m[i * n + j] = m[j * n + i];
                }
            }
        }
    }
}

fn entry(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

impl Pipelines {
    fn new(device: &wgpu::Device) -> Self {
        let module = |label: &str, src: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
        };
        let gemm = module("gemm_nt", include_str!("../shaders/gemm_nt.wgsl"));
        let counts = module("joint_counts", include_str!("../shaders/joint_counts.wgsl"));
        let tetra = module("tetrachoric", include_str!("../shaders/tetrachoric.wgsl"));
        let make = |m: &wgpu::ShaderModule, consts: &[(&str, f64)]| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: None,
                layout: None,
                module: m,
                entry_point: Some("main"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: consts,
                    ..Default::default()
                },
                cache: None,
            })
        };
        Self {
            gemm_kahan_sym: make(&gemm, &[("KAHAN", 1.0), ("SYMMETRIC", 1.0)]),
            gemm_kahan: make(&gemm, &[("KAHAN", 1.0), ("SYMMETRIC", 0.0)]),
            gemm_plain_sym: make(&gemm, &[("KAHAN", 0.0), ("SYMMETRIC", 1.0)]),
            gemm_plain: make(&gemm, &[("KAHAN", 0.0), ("SYMMETRIC", 0.0)]),
            counts: make(&counts, &[]),
            tetrachoric: make(&tetra, &[]),
        }
    }
}

impl PairStatistics for GpuPairs {
    fn describe(&self) -> String {
        format!(
            "GPU {} ({:?}, f32{}, tetrachoric on {})",
            self.info.name,
            self.info.backend,
            if self.options.kahan { " Kahan" } else { "" },
            if self.options.tetrachoric_on_gpu {
                "the GPU in f32, |rho| >= 0.99 on the CPU in f64"
            } else {
                "the CPU in f64"
            }
        )
    }

    fn joint_counts(&self, bits: &[u64], units: usize, words: usize) -> Vec<u32> {
        self.joint_counts_gpu(bits, units, words)
            .unwrap_or_else(|e| {
                self.fallback("joint counts", &e);
                pairs::joint_counts(bits, units, words)
            })
    }

    fn tetrachoric_matrix(
        &self,
        t: &[f64],
        p_both: &[f64],
        units: usize,
        rule: &(Vec<f64>, Vec<f64>),
    ) -> Vec<f64> {
        if !self.options.tetrachoric_on_gpu {
            return pairs::tetrachoric_matrix(t, p_both, units, rule);
        }
        self.tetrachoric_gpu(t, p_both, units, rule)
            .unwrap_or_else(|e| {
                self.fallback("tetrachoric correlations", &e);
                pairs::tetrachoric_matrix(t, p_both, units, rule)
            })
    }

    fn masked_correlation(
        &self,
        scores: &[f32],
        units: usize,
        days: usize,
        min_count: usize,
    ) -> Vec<f64> {
        self.masked_correlation_gpu(scores, units, days, min_count)
            .unwrap_or_else(|e| {
                self.fallback("masked correlation", &e);
                pairs::masked_correlation(scores, units, days, min_count)
            })
    }

    fn cross_products(&self, rows: &[f64], n: usize, len: usize, out: &mut [f64]) {
        if let Err(e) = self.cross_products_gpu(rows, n, len, out) {
            self.fallback("cross products", &e);
            pairs::cross_products(rows, n, len, out);
        }
    }
}

/// The GPU implementation on the chosen adapter, or the CPU reference when none is available.
pub fn pair_statistics(
    choice: Option<&AdapterChoice>,
    options: GpuOptions,
) -> Box<dyn PairStatistics> {
    match choice {
        Some(c) => match GpuPairs::new(c, options) {
            Ok(g) => Box::new(g),
            Err(e) => {
                eprintln!("GPU unavailable ({e}); using the CPU");
                Box::new(pairs::CpuPairs)
            }
        },
        None => Box::new(pairs::CpuPairs),
    }
}
