//! Snowpack of one slope: a few layers with density, temperature, liquid water and grain state, and its stability.
//!
//! | Process | Source |
//! |---|---|
//! | Density of new snow, compaction, water holding, conductivity | Vionnet et al. 2012, Geosci. Model Dev. 5, 773 (Crocus): eq. 5 to 9, 18 (after Yen 1981), 19 |
//! | Shear strength of new or rounded and of faceted snow | Jamieson and Johnston 2001, Annals of Glaciology 32, 59, table 8 (groups I and II) |
//! | Loss of strength with liquid water, `exp(-0.235 θ)` | Yamanoi and Endo 2002, Seppyo 64, 443, eq. 10 |
//! | Stress of a skier, `155 / h` Pa at 38 degrees | Monti et al. 2016, Nat. Hazards Earth Syst. Sci. 16, 775 (after Föhn 1987) |
//! | Growth of facets and surface hoar, albedo, exchange with the air | simplifications of this project, estimates |

use super::fast::{exp, ln};

/// Layers of a slope at most.
pub const LAYERS: usize = 6;
/// Specific heat of ice, J kg-1 K-1, and latent heats of melting and sublimation, J kg-1.
const ICE_HEAT: f64 = 2100.0;
const MELT_HEAT: f64 = 334_000.0;
const SUBLIMATION_HEAT: f64 = 2.83e6;
const STEFAN_BOLTZMANN: f64 = 5.67e-8;
const EMISSIVITY: f64 = 0.98;
const KELVIN: f64 = 273.15;
const GRAVITY: f64 = 9.81;
const ICE_DENSITY: f64 = 917.0;
/// Sine and cosine of the slope of 38 degrees, the usual angle of slab avalanches.
const SIN_38: f64 = 0.615_661_475_325_658;
const COS_38: f64 = 0.788_010_753_606_722;

/// One layer; the topmost is the first of a [`Slope`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Layer {
    /// Ice, mm water equivalent (kg m-2).
    pub swe: f64,
    /// Dry density, kg m-3.
    pub density: f64,
    pub temperature_c: f64,
    /// Liquid water, mm.
    pub liquid: f64,
    /// Grain state: 0 new or rounded, 1 faceted.
    pub facets: f64,
    /// Surface hoar buried on top of the layer, 0 to 1.
    pub hoar: f64,
    /// Days since the snowfall.
    pub age: f64,
}

/// A plain pack of the middle of a winter ([`Slope::lay_settled`]): share of the water, density, kg m-3, and facets of its layers, from the top. Estimates;
/// of ten packs this one came back fastest to the danger levels of a winter that was played from its start (docs/research/avalanche.md, section 19).
const SETTLED: [[f64; 3]; 3] = [[0.3, 220.0, 0.0], [0.4, 280.0, 0.0], [0.3, 300.0, 0.5]];

/// Heat conductivity of snow, W m-1 K-1, from its density.
#[inline(always)]
fn conductivity(density: f64) -> f64 {
    2.22 * exp(1.88 * ln(density / 1000.0)) + 0.02
}

impl Layer {
    fn depth(&self) -> f64 {
        self.swe / self.density
    }
}

/// Weather on a slope over one time step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Snowfall and rain, mm.
    pub snow: f64,
    pub rain: f64,
    pub air_c: f64,
    /// Vapour pressure, kPa.
    pub vapour_kpa: f64,
    /// Solar radiation on the slope and long-wave radiation of the sky, W m-2.
    pub solar: f64,
    pub longwave: f64,
    /// Wind over the slope, m s-1.
    pub wind: f64,
    pub seconds: f64,
}

/// Snow of one slope. Saved as a flat list: the hoar, then seven numbers for every layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(into = "Vec<f64>", try_from = "Vec<f64>")]
pub struct Slope {
    layers: [Layer; LAYERS],
    count: usize,
    /// Hoar on the surface; 1 is a full layer of 0.25 kg m-2.
    hoar: f64,
}

impl From<Slope> for Vec<f64> {
    fn from(s: Slope) -> Self {
        let mut v = vec![s.hoar];
        for l in s.layers() {
            v.extend([
                l.swe,
                l.density,
                l.temperature_c,
                l.liquid,
                l.facets,
                l.hoar,
                l.age,
            ]);
        }
        v
    }
}

impl TryFrom<Vec<f64>> for Slope {
    type Error = String;

    fn try_from(v: Vec<f64>) -> Result<Self, String> {
        let (hoar, rest) = v.split_first().ok_or("slope without values")?;
        let mut s = Self {
            count: rest.len() / 7,
            hoar: *hoar,
            ..Self::default()
        };
        if rest.len() % 7 != 0 || s.count > LAYERS {
            return Err(format!("slope with {} values", v.len()));
        }
        for (l, x) in s.layers.iter_mut().zip(rest.as_chunks::<7>().0) {
            *l = Layer {
                swe: x[0],
                density: x[1],
                temperature_c: x[2],
                liquid: x[3],
                facets: x[4],
                hoar: x[5],
                age: x[6],
            };
        }
        Ok(s)
    }
}

/// Stability of a slope: ratios of stress to strength at the weakest boundary (1: failure).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stability {
    /// Weight of the slab alone.
    pub natural: f64,
    /// With a skier.
    pub skier: f64,
    /// With a skier, faceted layers and buried hoar only.
    pub persistent: f64,
    /// Share of the pack's volume that is liquid water.
    pub wetness: f64,
    pub depth_m: f64,
    /// Shortest crack that runs on by itself under a slab, m ([`crack_length`]); [`LONGEST_CRACK_M`] without a slab.
    pub crack_m: f64,
    /// Ice above the weakest faceted layer or buried hoar, mm; 0 without one.
    pub weak_load: f64,
}

/// Longest critical crack told apart, m.
pub const LONGEST_CRACK_M: f64 = 5.0;

/// Critical crack length of a weak layer on flat ground, m: Gaume et al. 2017 (The Cryosphere 11, 217) with the fit of Richter et al. 2019 (The
/// Cryosphere 13, 3353, eq. 1, 2, 8 and 9) for the weak layer. `load`: ice of the slab, mm; `depth`: its thickness, m; `strength`: shear strength
/// of the layer, kPa. The model has no grain size: 0.5 mm for round grains to 2 mm for facets and hoar (estimate).
fn crack_length(load: f64, depth: f64, strength: f64, layer: &Layer) -> f64 {
    // Plane strain, Poisson's ratio 0.2.
    let slab = 5.07e9 / 0.96 * exp(5.13 * ln(load / depth / ICE_DENSITY));
    let grain_mm = 0.5 + 1.5 * layer.facets.max(layer.hoar);
    let weak = layer.density / ICE_DENSITY * grain_mm / 1.25;
    let length = 0.5 * (slab * depth * 4.6e-9).sqrt() / weak;
    (length * 1000.0 * strength / (load * GRAVITY)).min(LONGEST_CRACK_M)
}

impl Slope {
    /// The layers, the topmost first.
    pub fn layers(&self) -> &[Layer] {
        &self.layers[..self.count]
    }

    /// Ice and liquid water, mm.
    pub fn water_mm(&self) -> f64 {
        self.layers().iter().map(|l| l.swe + l.liquid).sum()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Replaces the snow by a plain pack for a day in the middle of a winter, topmost layer first: share of the water, density and facets of
    /// [`SETTLED`], at -2 degrees C and 30 days old; bare below 1 mm.
    pub fn lay_settled(&mut self, swe: f64) {
        self.clear();
        if swe >= 1.0 {
            for (layer, [share, density, facets]) in self.layers.iter_mut().zip(SETTLED) {
                *layer = Layer {
                    swe: swe * share,
                    density,
                    facets,
                    temperature_c: -2.0,
                    age: 30.0,
                    ..Layer::default()
                };
            }
            self.count = SETTLED.len();
        }
    }

    /// Joins the two neighbours that differ least; differences deep in the pack count less.
    fn merge(&mut self) {
        let (mut best, mut at, mut z) = (f64::INFINITY, 0, 0.0);
        for i in 0..self.count - 1 {
            let (a, b) = (&self.layers[i], &self.layers[i + 1]);
            z += a.depth();
            let cost = (3.0 * (a.facets - b.facets).abs()
                + (a.density - b.density).abs() / 100.0
                + 3.0 * (a.hoar + b.hoar)
                + 0.2)
                * a.swe.min(b.swe)
                / (1.0 + z);
            if cost < best {
                (best, at) = (cost, i);
            }
        }
        let (a, b) = (self.layers[at], self.layers[at + 1]);
        let sum = a.swe + b.swe;
        let mean = |x: f64, y: f64| (x * a.swe + y * b.swe) / sum;
        self.layers[at] = Layer {
            swe: sum,
            density: sum / (a.depth() + b.depth()),
            temperature_c: mean(a.temperature_c, b.temperature_c),
            liquid: a.liquid + b.liquid,
            facets: mean(a.facets, b.facets),
            hoar: if a.swe > b.swe { a.hoar } else { b.hoar },
            age: mean(a.age, b.age),
        };
        self.remove(at + 1);
    }

    fn remove(&mut self, at: usize) {
        self.layers.copy_within(at + 1..self.count, at);
        self.count -= 1;
        self.layers[self.count] = Layer::default();
    }

    /// Lays snow on top: into the top layer while that is less than a day old, else as a new layer, which buries the hoar.
    pub fn deposit(&mut self, swe: f64, density: f64, temperature_c: f64) {
        let temperature_c = temperature_c.min(0.0);
        let hoar = std::mem::take(&mut self.hoar);
        if self.count > 0 {
            let top = &mut self.layers[0];
            if top.age < 1.0 && hoar < 0.3 && top.hoar < 0.3 {
                let sum = top.swe + swe;
                top.density = sum / (top.depth() + swe / density);
                top.temperature_c = (top.temperature_c * top.swe + temperature_c * swe) / sum;
                top.facets *= top.swe / sum;
                top.age *= top.swe / sum;
                top.swe = sum;
                return;
            }
        }
        if self.count == LAYERS {
            self.merge();
        }
        if self.count > 0 && hoar >= 0.3 {
            self.layers[0].hoar = hoar.min(1.0);
        }
        self.layers.copy_within(0..self.count, 1);
        self.layers[0] = Layer {
            swe,
            density,
            temperature_c,
            ..Layer::default()
        };
        self.count += 1;
    }

    /// Takes up to `need` mm of dry loose snow from the surface; what stays there is packed. Returns the snow taken.
    pub fn erode(&mut self, mut need: f64) -> f64 {
        let mut got = 0.0;
        while need > 0.0 && self.count > 0 {
            let top = &mut self.layers[0];
            if top.density >= 260.0 || top.liquid >= 0.01 {
                break;
            }
            if top.swe <= need + 0.5 {
                need -= top.swe;
                got += top.swe + top.liquid;
                self.remove(0);
            } else {
                top.swe -= need;
                got += need;
                need = 0.0;
            }
        }
        if self.count > 0 && self.layers[0].liquid < 0.01 {
            let top = &mut self.layers[0];
            top.density += 0.12 * (350.0 - top.density).max(0.0);
        }
        got
    }

    /// One time step: snowfall, energy balance of the surface, heat conduction, melt and refreezing, settling and grain growth. Returns the
    /// water that leaves the pack, mm; rain on bare ground passes.
    pub fn step(&mut self, w: &Step) -> f64 {
        let dt = w.seconds;
        if w.snow > 0.05 {
            let density =
                (109.0 + 6.0 * w.air_c.min(0.0) + 26.0 * w.wind.min(8.0).sqrt()).max(50.0);
            self.deposit(w.snow, density, w.air_c);
        }
        if self.count == 0 {
            self.hoar = 0.0;
            return w.rain;
        }
        let (surface_c, melt) = self.surface(w);
        self.conduct(surface_c, dt);
        let out = self.percolate(w.rain, melt);
        self.settle(surface_c, dt);
        out
    }

    /// Temperature of the surface, degrees C, and melt, mm.
    fn surface(&mut self, w: &Step) -> (f64, f64) {
        let top = self.layers[0];
        let half = 2.0 * conductivity(top.density) / top.depth().max(0.02);
        let albedo = if top.liquid < 0.01 {
            0.6 + 0.27 * exp(-top.age / 5.0)
        } else {
            0.62
        };
        let wind = w.wind.clamp(0.5, 10.0);
        // Bulk exchange of heat (J m-2 s-1 K-1) and of vapour (J m-2 s-1 kPa-1).
        let heat = 1.2 * 1005.0 * 0.0015 * wind;
        let vapour = heat * SUBLIMATION_HEAT / 1005.0 * 0.622 / 85.0;
        let gust = 3.0 / (wind * wind);
        let calm = |surface: f64| {
            if surface > w.air_c {
                1.0
            } else {
                let x = 1.0 / (1.0 + gust * (w.air_c - surface));
                x * x
            }
        };
        let gain = w.solar * (1.0 - albedo) + EMISSIVITY * w.longwave;
        let mut surface = w.air_c.min(0.0);
        let mut latent = 0.0;
        for round in 0..3 {
            let k = surface + KELVIN;
            let cube = 4.0 * EMISSIVITY * STEFAN_BOLTZMANN * k * k * k;
            let inverse = 1.0 / (272.62 + surface);
            let sat = 0.6112 * exp(22.46 * surface * inverse);
            let slope = sat * 22.46 * 272.62 * inverse * inverse;
            let s = calm(surface);
            latent = s * vapour * (w.vapour_kpa - sat);
            let balance = gain - 0.25 * cube * k
                + s * heat * (w.air_c - surface)
                + latent
                + half * (top.temperature_c - surface);
            let change = -cube - s * heat - s * vapour * slope - half;
            surface -= balance / change;
            if round < 2 {
                surface = surface.clamp(-45.0, 0.0);
            }
        }
        let mut melt = 0.0;
        if surface >= 0.0 {
            surface = 0.0;
            let s = if w.air_c < 0.0 { 1.0 } else { calm(0.0) };
            let left = gain - EMISSIVITY * STEFAN_BOLTZMANN * KELVIN.powi(4)
                + s * heat * w.air_c
                + 0.5 * vapour * (w.vapour_kpa - 0.6112)
                + half * top.temperature_c;
            melt = (left * w.seconds / MELT_HEAT).max(0.0);
        }
        if melt == 0.0 && latent > 0.0 && w.wind < 4.5 {
            self.hoar += 4.0 * latent / SUBLIMATION_HEAT * w.seconds;
        }
        if w.wind > 7.0 || melt > 0.0 || w.rain > 0.5 {
            self.hoar = 0.0;
        }
        (surface.max(-45.0), melt)
    }

    /// Implicit heat conduction between the surface and ground at 0 degrees C.
    fn conduct(&mut self, surface_c: f64, dt: f64) {
        let n = self.count;
        // Resistance of half a layer, m2 K W-1.
        let (mut half, mut top, mut ground) = ([0.0; LAYERS], 0.0, 0.0);
        let conductivity = self.layers.map(|l| l.density.max(1.0)).map(conductivity);
        for (i, l) in self.layers().iter().enumerate() {
            let (depth, k) = (l.depth(), conductivity[i]);
            half[i] = 0.5 * depth / k;
            // To the surface and to the ground.
            let edge = 2.0 * k / depth.max(0.01);
            if i == 0 {
                top = edge;
            }
            ground = edge;
        }
        // Forward elimination and back substitution of the tridiagonal system; `carry` is the coupling to the layer below over the diagonal.
        let (mut carry, mut value) = ([0.0; LAYERS], [0.0; LAYERS]);
        let mut up = top;
        for i in 0..n {
            let down = if i + 1 == n {
                ground
            } else {
                1.0 / (half[i] + half[i + 1])
            };
            let l = &self.layers[i];
            let store = ICE_HEAT * l.swe / dt;
            let (before, from) = if i == 0 {
                (surface_c, 0.0)
            } else {
                (value[i - 1], carry[i - 1])
            };
            let inverse = 1.0 / (store + up + down - up * from);
            carry[i] = down * inverse;
            value[i] = (store * l.temperature_c + up * before) * inverse;
            up = down;
        }
        // The ground is at 0 degrees C.
        let mut below = 0.0;
        for i in (0..n).rev() {
            below = value[i] + carry[i] * below;
            self.layers[i].temperature_c = below;
        }
    }

    /// Melt at the surface, then water from the top down with refreezing; 5 % of the pores hold water.
    fn percolate(&mut self, rain: f64, melt: f64) -> f64 {
        let mut water = rain;
        let mut left = melt;
        while left > 0.0 && self.count > 0 {
            let top = &mut self.layers[0];
            if top.swe <= left + 0.1 {
                left = (left - top.swe).max(0.0);
                water += top.swe + top.liquid;
                self.remove(0);
            } else {
                top.swe -= left;
                water += left;
                left = 0.0;
            }
        }
        for l in &mut self.layers[..self.count] {
            if water == 0.0 && l.liquid == 0.0 {
                continue;
            }
            l.liquid += water;
            let cold = -ICE_HEAT * l.swe * l.temperature_c.min(0.0) / MELT_HEAT;
            let frozen = cold.min(l.liquid);
            let depth = l.depth();
            l.liquid -= frozen;
            l.swe += frozen;
            // The ice fills pores: the layer keeps its thickness.
            l.density = (l.swe / depth).min(ICE_DENSITY);
            l.temperature_c = (l.temperature_c + frozen * MELT_HEAT / (ICE_HEAT * l.swe)).min(0.0);
            let hold = 50.0 * l.swe * (1.0 / l.density - 1.0 / ICE_DENSITY);
            water = (l.liquid - hold).max(0.0);
            l.liquid -= water;
        }
        water
    }

    /// Settling under the load above, and the growth and decay of facets and buried hoar.
    fn settle(&mut self, surface_c: f64, dt: f64) {
        let days = dt / 86_400.0;
        let (wet_decay, hoar_decay) = (exp(-days / 2.0), exp(-days / 20.0));
        let n = self.count;
        let mut depth = [0.0; LAYERS];
        for (d, l) in depth.iter_mut().zip(self.layers()) {
            *d = l.depth();
        }
        // Factors of the viscosity and of the growth of facets.
        let soft = self
            .layers
            .map(|l| 0.1 * l.temperature_c - 0.023 * l.density)
            .map(exp);
        let growth = self.layers.map(|l| 0.05 * l.temperature_c).map(exp);
        let mut load = 0.0;
        let mut above_c = surface_c;
        for i in 0..n {
            // The temperatures do not change in this loop, the depths of the layers above do.
            let below_c = if i + 1 == n {
                0.0
            } else {
                self.layers[i + 1].temperature_c
            };
            let own = depth[i];
            let l = &mut self.layers[i];
            let stress = (load + 0.5 * l.swe) * GRAVITY * COS_38;
            load += l.swe;
            let water = if l.liquid > 0.0 {
                l.liquid / (1000.0 * own)
            } else {
                0.0
            };
            // Stress over viscosity: 7.62237e6 rho / 250 exp(-0.1 T + 0.023 rho), less with water, more for facets.
            let strain = stress * dt * 250.0 * (1.0 + 60.0 * water) * soft[i]
                / (7.622_37e6 * l.density * (1.0 + 3.0 * l.facets));
            l.density = (l.density * exp(strain.min(0.5))).min(l.density.max(550.0));
            depth[i] = l.swe / l.density;
            let inner = i > 0 && i + 1 < n;
            let distance = own * if inner { 1.0 } else { 0.5 }
                + 0.5 * if i > 0 { depth[i - 1] } else { own }
                + 0.5 * if i + 1 < n { depth[i + 1] } else { own };
            let gradient = (below_c - above_c).abs() / distance.max(0.03);
            above_c = l.temperature_c;
            if water > 0.005 {
                l.facets *= wet_decay;
                l.hoar *= wet_decay;
            } else if gradient > 5.0 {
                l.facets += (1.0 - l.facets) * days / 10.0
                    * ((gradient - 5.0) / 25.0).min(1.0)
                    * growth[i]
                    * if l.density < 300.0 { 1.0 } else { 0.3 };
            } else if l.facets > 0.0 {
                l.facets *= exp(-days / 30.0 * (1.0 - gradient / 5.0));
            }
            l.hoar *= hoar_decay;
            l.age += days;
        }
    }

    /// Stability at every boundary under at least 15 cm of snow.
    pub fn stability(&self) -> Stability {
        let mut s = Stability {
            crack_m: LONGEST_CRACK_M,
            ..Stability::default()
        };
        let (mut load, mut water) = (0.0, 0.0);
        for (i, l) in self.layers().iter().enumerate() {
            let depth = l.depth();
            let percent = l.liquid / (10.0 * depth);
            if i > 0 && s.depth_m >= 0.15 {
                let r = ln(l.density / ICE_DENSITY);
                let rounded = 14.5 * exp(1.73 * r);
                let faceted = if l.facets > 0.0 {
                    18.5 * exp(2.11 * r)
                } else {
                    0.0
                };
                let dry = ((1.0 - l.facets) * rounded + l.facets * faceted) * (1.0 - 0.6 * l.hoar);
                let strength = if percent > 0.0 {
                    dry * exp(-0.235 * percent)
                } else {
                    dry
                };
                let slab = load * GRAVITY * SIN_38 * COS_38 / 1000.0;
                let skier = if s.depth_m < 1.2 {
                    0.155 / s.depth_m.max(0.2)
                } else {
                    0.0
                };
                let ratio = (slab + skier) / strength;
                s.natural = s.natural.max(slab / strength);
                s.skier = s.skier.max(ratio);
                s.crack_m = s.crack_m.min(crack_length(load, s.depth_m, strength, l));
                if l.facets > 0.4 || l.hoar > 0.3 {
                    if ratio > s.persistent {
                        s.weak_load = load;
                    }
                    s.persistent = s.persistent.max(ratio);
                }
            }
            load += l.swe;
            s.depth_m += depth;
            water += percent / 100.0 * depth;
        }
        s.wetness = water / s.depth_m.max(0.05);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cold(snow: f64) -> Step {
        Step {
            snow,
            rain: 0.0,
            air_c: -8.0,
            vapour_kpa: 0.25,
            solar: 40.0,
            longwave: 220.0,
            wind: 3.0,
            seconds: 43_200.0,
        }
    }

    #[test]
    fn keeps_the_water_through_a_winter_and_melts_out() {
        let mut s = Slope::default();
        let (mut fallen, mut left) = (0.0, 0.0);
        for k in 0..700 {
            let warm = k > 400;
            let w = Step {
                snow: if !warm && k % 7 < 2 { 9.0 } else { 0.0 },
                rain: if k % 50 == 49 { 6.0 } else { 0.0 },
                air_c: if warm { 6.0 } else { -9.0 + f64::from(k % 10) },
                vapour_kpa: 0.3,
                solar: if warm { 220.0 } else { 60.0 },
                longwave: if warm { 300.0 } else { 230.0 },
                ..cold(0.0)
            };
            fallen += w.snow + w.rain;
            left += s.step(&w);
            for l in s.layers() {
                assert!(
                    l.swe > 0.0 && l.liquid >= 0.0 && l.density >= 50.0 && l.density <= 917.0,
                    "{l:?}"
                );
                assert!(
                    l.temperature_c <= 1e-9 && (0.0..=1.0).contains(&l.facets),
                    "{l:?}"
                );
            }
            assert!(
                (fallen - left - s.water_mm()).abs() < 1e-6,
                "step {k}: {fallen} {left} {}",
                s.water_mm()
            );
        }
        assert_eq!(s.layers().len(), 0);
    }

    #[test]
    fn never_holds_more_layers_than_fit_and_settles() {
        let mut s = Slope::default();
        for k in 0..60 {
            s.step(&cold(if k % 3 == 0 { 15.0 } else { 0.0 }));
        }
        assert!(s.layers().len() <= LAYERS && s.layers().len() > 3);
        let (first, last) = (s.layers()[0], s.layers()[s.layers().len() - 1]);
        assert!(last.density > first.density + 50.0);
        assert!((s.water_mm() - 300.0).abs() < 1e-9);
    }

    #[test]
    fn strength_follows_the_published_regression() {
        // A slab of 100 mm on snow of 200 kg m-3: Jamieson and Johnston give 14.5 (200/917)^1.73 = 1.04 kPa.
        let layer = |swe: f64, facets: f64| Layer {
            swe,
            density: 200.0,
            facets,
            ..Layer::default()
        };
        let mut s = Slope {
            count: 2,
            ..Slope::default()
        };
        s.layers[0] = layer(100.0, 0.0);
        s.layers[1] = layer(50.0, 0.0);
        let round = s.stability();
        let slab: f64 = 100.0 * 9.81 * 0.485 / 1000.0;
        assert!((round.natural - slab / 1.04).abs() < 0.01, "{round:?}");
        assert_eq!(round.persistent, 0.0);
        s.layers[1].facets = 1.0;
        let faceted = s.stability();
        // Group II is 25 to 50 % weaker between 125 and 250 kg m-3 (same paper).
        let weaker = 1.0 - round.natural / faceted.natural;
        assert!((0.25..0.5).contains(&weaker), "{weaker}");
        assert!(faceted.persistent > faceted.natural);
        s.layers[1].liquid = 0.03 * 1000.0 * s.layers[1].depth();
        assert!((s.stability().natural / faceted.natural - (0.235_f64 * 3.0).exp()).abs() < 1e-9);
    }

    #[test]
    fn a_steep_gradient_makes_facets_and_the_wind_takes_loose_snow() {
        let mut s = Slope::default();
        s.step(&cold(25.0));
        for _ in 0..60 {
            s.step(&Step {
                air_c: -18.0,
                longwave: 170.0,
                vapour_kpa: 0.1,
                ..cold(0.0)
            });
        }
        assert!(s.layers()[0].facets > 0.5);
        let mut fresh = Slope::default();
        fresh.step(&cold(20.0));
        let before = fresh.water_mm();
        let got = fresh.erode(5.0);
        assert_eq!(got, 5.0);
        assert!((before - got - fresh.water_mm()).abs() < 1e-12);
        assert!((fresh.erode(500.0) - 15.0).abs() < 1e-9);
        assert_eq!(fresh.layers().len(), 0);
    }
}
