//! The hourly glacier energy balance on the GPU against the CPU: three years of varied weather on every adapter,
//! stand-alone glaciers with year ends. Without an adapter there is nothing to compare.

use std::sync::Arc;

use upstream_gpu::AdapterChoice;
use upstream_gpu::glacier_hourly::GpuGlacierHourly;
use upstream_gpu::land::GpuDevice;
use upstream_sim::climate::DailyWeather;
use upstream_sim::glacier::{Glacier, GlacierBand, GlacierParams};
use upstream_sim::glacier_hourly::HourlyParams;
use upstream_sim::glacier_hourly_batch::{BlockDay, block_days, prepare};
use upstream_sim::glacier_layer::GlacierLayer;
use upstream_sim::land::Forcing;
use upstream_sim::turbulent::{Stability, TurbulentParams};

const UNITS: usize = 5;
const DAYS: usize = 3 * 365;

fn layer() -> GlacierLayer {
    let turbulent = |z0: f64| TurbulentParams {
        roughness_m: z0,
        scalar_ratio: 0.01,
        height_m: 2.0,
        stability: Stability::Richardson,
        wind_factor: 2.0,
    };
    let params = GlacierParams {
        hourly: Some(HourlyParams {
            snow: turbulent(0.002),
            ice: turbulent(0.00224),
        }),
        precipitation_gradient: 0.0003,
        ..GlacierParams::default()
    };
    let glaciers = (0..UNITS)
        .map(|u| {
            // One unit without ice, one with a thin band that melts away.
            (u != 2).then(|| {
                let mut g = Glacier::new(
                    (0..4)
                        .map(|j| {
                            let thin = if u == 0 && j == 0 { 2.0 } else { 60.0 };
                            GlacierBand::new(2500.0 + 200.0 * j as f64, 0.5 + 0.1 * u as f64, thin)
                        })
                        .collect(),
                );
                g.bands[1].precipitation_factor = 1.3;
                g.bands[2].radiation_factor = Some(
                    (0..365)
                        .map(|d| 0.8 + 0.001 * d as f32)
                        .collect::<Vec<f32>>()
                        .into(),
                );
                g
            })
        })
        .collect();
    let mut l = GlacierLayer::new(
        params,
        glaciers,
        vec![47.0; UNITS],
        (0..UNITS).map(|u| 2600.0 + 50.0 * u as f64).collect(),
        vec![20.0; UNITS],
    );
    l.use_weather = true;
    l
}

fn weather(d: usize) -> (Vec<Forcing>, Vec<DailyWeather>) {
    let season = ((d % 365) as f64 / 365.0 * std::f64::consts::TAU).cos();
    (0..UNITS)
        .map(|u| {
            let x = (((d + 31 * u) * 7919) % 1000) as f64 / 1000.0;
            let y = (((d + 17 * u) * 104_729) % 1000) as f64 / 1000.0;
            let t = -1.0 - 9.0 * season + 8.0 * (x - 0.5);
            let p = if x > 0.6 { 20.0 * y } else { 0.0 };
            let f = Forcing {
                precipitation: p,
                temperature: t,
                pet: 0.0,
            };
            let w = DailyWeather {
                precipitation_mm: p,
                t_min_c: t - 1.5 - 4.0 * y,
                t_max_c: t + 1.5 + 4.0 * y,
                vapour_pressure_kpa: (0.35 + 0.5 * y) * 0.6108 * (17.27 * t / (t + 237.3)).exp(),
                solar_radiation_mj: (14.0 - 9.0 * season) * (0.3 + 0.8 * x),
                wind_2m_ms: 6.0 * y,
                pressure_kpa: 74.0,
            };
            (f, w)
        })
        .unzip()
}

/// Sums per unit of (rain + snowfall, vapour, snow melt, ice melt, runoff), and the daily runoff.
type Totals = (Vec<[f64; 5]>, Vec<f64>);

fn run(mut l: GlacierLayer, engine: Option<&GpuGlacierHourly>) -> (Totals, GlacierLayer) {
    let days: Vec<_> = (0..DAYS).map(weather).collect();
    let calendar = |d: usize| (d % 365) as u32 + 1;
    let mut totals = (vec![[0.0; 5]; UNITS], Vec::new());
    for d in 0..DAYS {
        if calendar(d) == l.year_start_doy {
            l.end_of_year();
        } else if let (Some(e), true) = (engine, l.prepared.is_empty()) {
            let n = block_days(&l, d, DAYS - d, calendar);
            let block: Vec<BlockDay> = (d..d + n)
                .map(|k| (days[k].0.as_slice(), days[k].1.as_slice(), calendar(k)))
                .collect();
            assert!(prepare(&mut l, e, &block).unwrap());
        }
        let ready = l.prepared.pop_front();
        for u in 0..UNITS {
            let f = match &ready {
                Some(v) => v[u].clone().map(|x| x.0),
                None => l.step_unit(u, &days[d].0[u], Some(&days[d].1[u]), calendar(d)),
            };
            assert_eq!(f.is_some(), u != 2);
            let Some(f) = f else { continue };
            let v = [
                f.rain + f.snowfall,
                f.vapour,
                f.snow_melt,
                f.ice_melt,
                f.runoff,
            ];
            for (a, b) in totals.0[u].iter_mut().zip(v) {
                *a += b;
            }
            totals.1.push(f.runoff);
        }
    }
    (totals, l)
}

#[test]
#[ignore = "slow tier"]
fn the_hourly_balance_on_the_gpu_matches_the_cpu() {
    let mut devices: Vec<Arc<GpuDevice>> = Vec::new();
    for i in 0..upstream_gpu::list_adapters().len() {
        if let Ok(d) = GpuDevice::open(&AdapterChoice::Index(i)) {
            devices.push(d);
        }
    }
    if devices.is_empty() {
        println!("no GPU adapter: nothing to compare");
        return;
    }
    let (cpu, end) = run(layer(), None);
    assert!(cpu.0.iter().any(|t| t[3] > 1000.0), "no ice melt: {cpu:?}");
    let peak = cpu.1.iter().fold(0.0f64, |a, &b| a.max(b));
    for dev in devices {
        let name = dev.describe();
        let engine = GpuGlacierHourly::new(dev);
        let (gpu, gend) = run(layer(), Some(&engine));
        let mut sums = 0.0f64;
        for (a, b) in cpu.0.iter().zip(&gpu.0) {
            for (x, y) in a.iter().zip(b) {
                sums = sums.max((x - y).abs() / a[4].max(1.0));
            }
        }
        let daily = cpu
            .1
            .iter()
            .zip(&gpu.1)
            .fold(0.0f64, |a, (x, y)| a.max((x - y).abs() / peak));
        let ice = (end.ice_volume_km3() - gend.ice_volume_km3()).abs() / end.ice_volume_km3();
        println!(
            "{name}: sums over three years within {sums:.1e} of the runoff, daily runoff within {daily:.1e} of the peak, ice volume within {ice:.1e}"
        );
        assert!(
            sums < 1e-4 && daily < 1e-3 && ice < 1e-5,
            "{sums} {daily} {ice}"
        );
    }
}
