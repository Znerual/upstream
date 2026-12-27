//! One election of the voter model: effects in the logarithm of the shares, the exact parts of a move, and the seat rule.

/// Party camps, in the order of the columns of the record.
pub const CAMPS: [&str; N] = ["soc", "chr", "nat", "eco", "lib", "com", "other"];
pub const N: usize = 7;
/// The camps by which the model is judged; the others hold many small lists.
pub const JUDGED: usize = 5;
/// The camp that the issue of migration moves.
pub const THIRD: usize = 2;
/// Shares below this count as this in logarithms.
pub const FLOOR: f64 = 0.005;

/// Shares of the camps, 0 to 1, sum 1.
pub type Shares = [f64; N];

/// What moved the shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Incumbency,
    Economy,
    Issues,
    Tide,
    Nation,
    Return,
    Chance,
}
pub const CAUSES: usize = 7;
/// Effects by cause and camp.
pub type Effects = [Shares; CAUSES];

/// Effects per unit, logarithms of a share.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params<T = f64> {
    /// Party of the head of the own government and each of its partners.
    pub head: T,
    pub partner: T,
    /// Each party of the federal government in a state election.
    pub federal: T,
    /// Per point of growth, of the change of unemployment and of inflation above the usual one.
    pub growth: T,
    pub unemployment: T,
    pub inflation: T,
    /// Per unit of the logarithm of asylum applications.
    pub asylum: T,
    /// Per unit of the logarithm of the mean share of the family abroad.
    pub tide: T,
    /// Per unit of the logarithm of the national share.
    pub nation: T,
    /// Share of the distance to the own mean.
    pub back: T,
}

impl<T: Copy> Params<T> {
    pub fn to_array(self) -> [T; 10] {
        [
            self.head,
            self.partner,
            self.federal,
            self.growth,
            self.unemployment,
            self.inflation,
            self.asylum,
            self.tide,
            self.nation,
            self.back,
        ]
    }

    pub fn from_array(a: [T; 10]) -> Self {
        let [
            head,
            partner,
            federal,
            growth,
            unemployment,
            inflation,
            asylum,
            tide,
            nation,
            back,
        ] = a;
        Self {
            head,
            partner,
            federal,
            growth,
            unemployment,
            inflation,
            asylum,
            tide,
            nation,
            back,
        }
    }
}

/// Camps in a government.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Government {
    pub head: usize,
    pub partners: Vec<usize>,
}

/// What an election depends on beside the last result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    pub own: Government,
    pub federal: Government,
    /// Growth, change of unemployment, inflation above the usual one; points, last twelve months.
    pub economy: [f64; 3],
    /// Weight of a partner in the effect of the economy.
    pub partner_weight: f64,
    /// Changes of logarithms since the last election.
    pub asylum: f64,
    pub tide: Shares,
    pub nation: Shares,
    /// Logarithm of the own mean less that of the last share.
    pub distance: Shares,
}

pub fn ln(share: f64) -> f64 {
    share.max(FLOOR).ln()
}

/// The effects of the causes; `term` is the part of the term that has passed (1 at a regular election).
pub fn effects(p: &Params, i: &Inputs, term: f64) -> Effects {
    let mut x = [[0.0; N]; CAUSES];
    let c = |cause: Cause| cause as usize;
    x[c(Cause::Incumbency)][i.own.head] += p.head * term;
    for k in &i.own.partners {
        x[c(Cause::Incumbency)][*k] += p.partner * term;
    }
    let economy = p.growth * i.economy[0]
        + p.unemployment * i.economy[1]
        + p.inflation * i.economy[2].max(0.0);
    let federal = &i.federal;
    let weights = std::iter::once((federal.head, 1.0))
        .chain(federal.partners.iter().map(|k| (*k, i.partner_weight)));
    for (k, w) in weights {
        x[c(Cause::Incumbency)][k] += p.federal * term;
        x[c(Cause::Economy)][k] += economy * w * term;
    }
    x[c(Cause::Issues)][THIRD] += p.asylum * i.asylum;
    for k in 0..N {
        x[c(Cause::Tide)][k] = p.tide * i.tide[k];
        x[c(Cause::Nation)][k] = p.nation * i.nation[k];
        x[c(Cause::Return)][k] = p.back * i.distance[k] * term;
    }
    x
}

/// Shares after the effects; a camp without votes stays without.
pub fn apply(last: &Shares, x: &Effects) -> Shares {
    let mut p: Shares =
        std::array::from_fn(|i| last[i] * x.iter().map(|r| r[i]).sum::<f64>().exp());
    let all: f64 = p.iter().sum();
    p.iter_mut().for_each(|v| *v /= all);
    p
}

/// Parts of the change from `last` to `apply(last, x)` by cause (log-mean Divisia index): they add up to the change of every camp,
/// and every cause adds up to zero over the camps.
pub fn parts(last: &Shares, x: &Effects) -> Effects {
    let now = apply(last, x);
    let mean: Shares = std::array::from_fn(|i| {
        let (a, b) = (last[i], now[i]);
        if a <= 0.0 {
            0.0
        } else if (b / a - 1.0).abs() < 1e-9 {
            a
        } else {
            (b - a) / (b / a).ln()
        }
    });
    let all: f64 = mean.iter().sum();
    std::array::from_fn(|k| {
        let common = (0..N).map(|i| mean[i] * x[k][i]).sum::<f64>() / all;
        std::array::from_fn(|i| mean[i] * (x[k][i] - common))
    })
}

/// Chance that turns `apply(last, x)` into `result`, as an effect. Camps without votes before cannot be explained: they are left
/// out, and the parts then explain the shares among the others.
pub fn residual(last: &Shares, x: &Effects, result: &Shares) -> Shares {
    let p = apply(last, x);
    std::array::from_fn(|i| {
        if last[i] > 0.0 && result[i] > 0.0 {
            (result[i] / p[i]).ln()
        } else if last[i] > 0.0 {
            // Gone: far below any share that counts.
            (1e-6 / p[i]).ln()
        } else {
            0.0
        }
    })
}

/// Deviation of the chance of a camp, logarithm, for a deviation `sigma sqrt(p (1 - p))` of its share.
pub fn chance_deviation(sigma: f64, share: f64) -> f64 {
    let p = share.clamp(0.01, 0.99);
    sigma * ((1.0 - p) / p).sqrt()
}

/// Seats by the method of D'Hondt over the lists with at least `threshold` of the votes.
pub fn seats(votes: &[f64], total: u32, threshold: f64) -> Vec<u32> {
    let all: f64 = votes.iter().sum();
    let mut seats = vec![0u32; votes.len()];
    for _ in 0..total {
        let best = (0..votes.len())
            .filter(|i| votes[*i] > 0.0 && votes[*i] >= threshold * all)
            .max_by(|a, b| {
                let q = |i: usize| votes[i] / f64::from(seats[i] + 1);
                q(*a).total_cmp(&q(*b)).then(b.cmp(a))
            });
        if let Some(i) = best {
            seats[i] += 1;
        }
    }
    seats
}
