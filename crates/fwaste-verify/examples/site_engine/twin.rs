//! The digital twins on franken-waste.com: a storm year over real terrain, a landfill filling and settling, the
//! methane its waste makes, and the ground measured by two lidar surveys.
//!
//! These are the calculations in `tools/decision_checks` (`storm_case.py`, `storm_drainage.py`, `airspace.py`,
//! `methane.py`, `lidar.py`), in Rust so that a page can run a year of weather between two frames. `web/src/twin.test.ts`
//! runs the compiled engine against numbers those scripts wrote and against the methane totals operators filed with EPA.
//!
//! Every function takes one JSON object and gives one back, or says what was wrong with it.

use serde_json::{Value, json};

pub type Answer = Result<Value, String>;

/* ---------- Reading the request ---------- */

fn number(v: &Value, key: &str, lo: f64, hi: f64) -> Result<f64, String> {
    v[key]
        .as_f64()
        .filter(|n| (lo..=hi).contains(n))
        .ok_or_else(|| format!("{key} must be a number from {lo} to {hi}"))
}
fn whole(v: &Value, key: &str, lo: i64, hi: i64) -> Result<i64, String> {
    v[key]
        .as_i64()
        .filter(|n| (lo..=hi).contains(n))
        .ok_or_else(|| format!("{key} must be a whole number from {lo} to {hi}"))
}
fn count(v: &Value, key: &str, lo: i64, hi: i64) -> Result<usize, String> {
    whole(v, key, lo, hi).and_then(|n| usize::try_from(n).map_err(|e| e.to_string()))
}
fn series(v: &Value, key: &str) -> Result<Vec<f64>, String> {
    v[key]
        .as_array()
        .and_then(|a| {
            a.iter()
                .map(|x| x.as_f64().filter(|n| n.is_finite()))
                .collect()
        })
        .ok_or_else(|| format!("{key} must be a list of numbers"))
}
fn integers(v: &Value, key: &str) -> Result<Vec<i64>, String> {
    v[key]
        .as_array()
        .and_then(|a| a.iter().map(Value::as_i64).collect())
        .ok_or_else(|| format!("{key} must be a list of whole numbers"))
}
/// Drawn values: more digits than a chart can show would only make the answer longer.
fn short(values: &[f64], places: i32) -> Vec<f64> {
    let unit = 10f64.powi(places);
    values.iter().map(|v| (v * unit).round() / unit).collect()
}

/* ---------- Terrain ---------- */

/// Samples along each side of a terrain window, and the metres between them.
const SIDE: usize = 65;
const STEP: f64 = 25.0;

struct Ground {
    /// The steepest strictly lower neighbour of each sample. The rim and the hollows have none.
    below: Vec<Option<usize>>,
    /// Samples from lowest to highest.
    order: Vec<usize>,
}
/// The samples under a cell, and how many others drain to it.
struct Catchment {
    cell: usize,
    upstream: Vec<usize>,
}

impl Ground {
    fn trace(z: &[i64]) -> Result<Self, String> {
        if z.len() != SIDE * SIDE {
            return Err(format!("z must hold {} heights", SIDE * SIDE));
        }
        let mut below = vec![None; z.len()];
        for y in 1..SIDE - 1 {
            for x in 1..SIDE - 1 {
                let i = y * SIDE + x;
                let (mut best, mut norm) = (0, 1);
                for i2 in [x - 1, x, x + 1] {
                    for j2 in [y - 1, y, y + 1] {
                        let j = j2 * SIDE + i2;
                        let drop = z[i] - z[j];
                        let square = i64::from(i2 != x) + i64::from(j2 != y);
                        if drop > 0 && drop * drop * norm > best * square {
                            (below[i], best, norm) = (Some(j), drop * drop, square);
                        }
                    }
                }
            }
        }
        let mut order: Vec<usize> = (0..z.len()).collect();
        order.sort_by_key(|&i| z[i]);
        Ok(Self { below, order })
    }

    fn catchment(&self, half: usize, east: i64, north: i64) -> Result<Catchment, String> {
        let middle = i64::try_from(SIDE / 2).map_err(|e| e.to_string())?;
        let (Ok(x), Ok(y)) = (
            usize::try_from(middle + east),
            usize::try_from(middle - north),
        ) else {
            return Err("the cell is off the terrain".into());
        };
        if x < half || y < half || x + half >= SIDE || y + half >= SIDE {
            return Err("the cell is off the terrain".into());
        }
        let mut reaches = vec![false; SIDE * SIDE];
        for j in y - half..=y + half {
            reaches[j * SIDE + x - half..=j * SIDE + x + half].fill(true);
        }
        let mut upstream = Vec::new();
        for &i in &self.order {
            if !reaches[i] && self.below[i].is_some_and(|j| reaches[j]) {
                reaches[i] = true;
                upstream.push(i);
            }
        }
        Ok(Catchment {
            cell: (2 * half + 1).pow(2),
            upstream,
        })
    }
}

/* ---------- The gravel drain under the waste ---------- */

/// One well-mixed drainage layer between the waste and the sump, after Giroud. Thickness follows
/// `V' = q - uV - vV²`, solved exactly for each hour's inflow.
struct Drain {
    scale: f64,
    capacity: f64,
    u: f64,
    v: f64,
    held: f64,
    mass: f64,
    peak: f64,
    /// Hours at or above the 30 cm that US design rules use.
    marked: usize,
    above: f64,
}
const MARK: f64 = 0.30;
const HOUR: f64 = 3600.0;

impl Drain {
    fn new(area: f64, spec: &Value) -> Result<Self, String> {
        let k = number(spec, "k", 1e-10, 1.0)?;
        let length = number(spec, "length", 5.0, 100.0)?;
        let grade = number(spec, "grade", 0.0, 10.0)? / 100.0;
        let pores = number(spec, "pores", 10.0, 60.0)? / 100.0;
        let thickness = number(spec, "thickness", 30.0, 120.0)? / 100.0;
        let cosine = 1.0 / 1f64.hypot(grade);
        let ratio = cosine / length;
        let scale = area * pores / (2.0 * cosine);
        Ok(Self {
            scale,
            capacity: scale * thickness,
            u: area * k * ratio * grade / scale,
            v: area * k * ratio * ratio / (scale * scale),
            held: 0.0,
            mass: 0.0,
            peak: 0.0,
            marked: 0,
            above: 0.0,
        })
    }

    /// What would be left after an hour with nothing downstream in the way.
    fn free(&self, incoming: f64) -> f64 {
        let (start, rate) = (self.held, incoming / HOUR);
        let decay = (self.u * self.u + 4.0 * self.v * rate).sqrt();
        if decay == 0.0 {
            return start / (1.0 + self.v * start * HOUR);
        }
        let root = 2.0 * rate / (self.u + decay);
        let duration = -(-decay * HOUR).exp_m1() / decay;
        let top = start * ((-decay * HOUR).exp() + self.v * root * duration) + rate * duration;
        (top / (1.0 + self.v * (start - root) * duration)).min(start + incoming)
    }

    /// Takes an hour's water and tracer, passes on at most `room`, and returns what went on and what went over.
    fn pass(&mut self, water: f64, kg: f64, room: f64) -> [f64; 4] {
        let available = self.held + water;
        let mix = if available > 0.0 {
            (self.mass + kg) / available
        } else {
            0.0
        };
        let release = (available - self.free(water)).min(room);
        let left = available - release;
        self.held = left.min(self.capacity);
        self.mass = self.held * mix;
        let over = left - self.held;
        self.above += over;
        let height = self.held / self.scale;
        self.peak = self.peak.max(height);
        self.marked += usize::from(height >= MARK - 1e-12);
        [release, release * mix, over, over * mix]
    }
}

/* ---------- A year of rain ---------- */

/// How much of the water in each store stays after an hour, and of an hour's even inflow. FrankenSim's thermal-fluid
/// solver gave these for residence times of 2 and 36 hours.
const FAST: [f64; 2] = [0.606_486_774_678_570_5, 0.787_026_450_642_768_5];
const SLOW: [f64; 2] = [0.972_604_465_052_514_3, 0.986_239_258_109_815_3];
/// Tracer in fresh and resident leachate, in mg/L.
const FRESH: f64 = 20.0;
const RESIDENT: f64 = 350.0;
/// A tanker's load in m³, and the uphill rain that runs off.
const TANKER: f64 = 20.0;
const RUNOFF: f64 = 0.25;

#[derive(Clone, Copy, PartialEq)]
enum Outage {
    Nothing,
    Pump,
    Outlet,
    Haul,
    All,
}
#[derive(Clone)]
struct Plan {
    half: usize,
    east: i64,
    north: i64,
    /// Share of uphill runoff that ditches carry around the cell.
    divert: f64,
    /// Share of rain on the cell that soaks into the waste.
    soak: f64,
    pump: f64,
    sump: f64,
    tank: f64,
    outlet: f64,
    trucks: usize,
    trigger: f64,
    outage: Outage,
    start: Option<usize>,
    days: usize,
    concentration: f64,
    load: f64,
    moisture: f64,
}
impl Plan {
    fn read(v: &Value) -> Result<Self, String> {
        // Rain soaks into 30% of an open face, 5% of intermediate cover and 2% of a cap.
        let open = number(v, "open", 0.0, 100.0)?;
        let capped = number(v, "capped", 0.0, 100.0 - open)?;
        let soak = (open * 0.30 + (100.0 - open - capped) * 0.05 + capped * 0.02) / 100.0;
        Ok(Self {
            half: count(v, "half", 2, 8)?,
            east: whole(v, "east", -24, 24)?,
            north: whole(v, "north", -24, 24)?,
            divert: number(v, "divert", 0.0, 100.0)?,
            soak,
            pump: number(v, "pump", 0.0, 1200.0)?,
            sump: number(v, "sump", 0.0, 2000.0)?,
            tank: number(v, "tank", 0.0, 5000.0)?,
            outlet: number(v, "outlet", 0.0, 600.0)?,
            trucks: count(v, "trucks", 0, 6)?,
            trigger: number(v, "trigger", 0.0, 100.0)?,
            outage: match v["outage"].as_str() {
                Some("none") => Outage::Nothing,
                Some("pump") => Outage::Pump,
                Some("outlet") => Outage::Outlet,
                Some("haul") => Outage::Haul,
                Some("all") => Outage::All,
                _ => return Err("outage must be none, pump, outlet, haul or all".into()),
            },
            start: usize::try_from(whole(v, "start", -1, 365)?).ok(),
            days: count(v, "days", 0, 30)?,
            concentration: number(v, "concentration", 0.0, 1000.0)?,
            load: number(v, "load", 0.0, 100.0)?,
            moisture: number(v, "moisture", 0.0, 40.0)?,
        })
    }
}

/// Where the year's water went, in m³, and what the tank did on the way.
#[derive(Default)]
struct Year {
    start: usize,
    rain_mm: f64,
    input: f64,
    runon: f64,
    excluded: f64,
    surface: f64,
    pumped: f64,
    treated: f64,
    hauled: f64,
    short: f64,
    held: f64,
    peak: f64,
    peak_day: usize,
    first: Option<usize>,
    trips: usize,
    blocked: usize,
    limited: usize,
    error: f64,
    /// The deepest water over the liner, the hours at 30 cm or more, and what the layer could not hold.
    layer_peak: f64,
    layer_hours: usize,
    layer_over: f64,
    tank: Vec<f64>,
    layer: Vec<f64>,
    days: Vec<[f64; 6]>,
}

/// Three wettest days in a row, by their first day.
fn wettest(rain: &[i64]) -> usize {
    let mut best = (0, i64::MIN);
    for (i, w) in rain.windows(3).enumerate() {
        let total = w.iter().sum();
        if total > best.1 {
            best = (i, total);
        }
    }
    best.0
}

/// Every hour of the year: rain to waste to drain to sump to tank, then treatment and trucks. Water and a tracer are
/// each accounted for at the end of every day, and a day that doesn't balance is an error.
fn solve(
    rain: &[i64],
    land: &Catchment,
    p: &Plan,
    mut drain: Option<Drain>,
    detail: bool,
) -> Result<Year, String> {
    if rain.len() < 3 || rain.iter().any(|&v| v < 0) {
        return Err("rain must be a year of daily depths".into());
    }
    let square = STEP * STEP;
    let area = square * f64::from(u32::try_from(land.cell).map_err(|e| e.to_string())?);
    let uphill = square * f64::from(u32::try_from(land.upstream.len()).map_err(|e| e.to_string())?);
    let start = p.start.unwrap_or_else(|| wettest(rain));
    let exposure = RUNOFF * (1.0 - p.divert / 100.0);
    let mut y = Year {
        start,
        ..Year::default()
    };
    let (mut fast, mut slow, mut sump, mut tank) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut sump_kg, mut tank_kg, mut in_kg, mut out_kg) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for (day, &tenths) in rain.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let mm = tenths as f64 / 10.0;
        y.rain_mm += mm;
        let contact = mm * uphill / 1000.0 * exposure;
        y.runon += contact;
        y.excluded += mm * uphill / 1000.0 - contact;
        let inflow = (mm * area / 1000.0 + contact) / 24.0;
        let (runs, soaks) = (inflow * (1.0 - p.soak), inflow * p.soak);
        let down = if day >= start && day < start + p.days {
            p.outage
        } else {
            Outage::Nothing
        };
        let cut = |what: Outage| down == what || down == Outage::All;
        let before = [y.treated, y.hauled, y.short];
        let (mut arrived, mut loaded, mut high, mut deep) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for hour in 0..24 {
            let (kept_fast, kept_slow) = (
                FAST[0] * fast + FAST[1] * runs,
                SLOW[0] * slow + SLOW[1] * soaks,
            );
            y.surface += fast + runs - kept_fast;
            let drained = slow + soaks - kept_slow;
            (fast, slow) = (kept_fast, kept_slow);
            let moisture = p.moisture / 24.0;
            let mut water = drained + moisture;
            let mut kg = (drained * FRESH + moisture * RESIDENT) / 1000.0;
            in_kg += (soaks * FRESH + moisture * RESIDENT) / 1000.0;
            // The pump can only use the headroom there is at this moment.
            let space = if cut(Outage::Pump) {
                0.0
            } else {
                (p.pump / 24.0).min((p.tank - tank).max(0.0))
            };
            let (mut over, mut over_kg) = (0.0, 0.0);
            if let Some(d) = drain.as_mut() {
                let room = (p.sump - sump).max(0.0) + space;
                [water, kg, over, over_kg] = d.pass(water, kg, room);
                deep = deep.max(d.held / d.scale);
            }
            arrived += water;
            sump += water;
            sump_kg += kg;
            let mix = if sump > 0.0 { sump_kg / sump } else { 0.0 };
            let draw = sump.min(space);
            let spill = if drain.is_some() {
                0.0
            } else {
                (sump - draw - p.sump).max(0.0)
            };
            sump = (sump - draw - spill).max(0.0);
            sump_kg = mix * sump;
            y.short += spill + over;
            out_kg += mix * spill + over_kg;
            tank += draw;
            tank_kg += mix * draw;
            y.pumped += draw;
            high = high.max(tank);

            // Treatment stops at its strength limit, and slows at its daily mass limit.
            let mix = if tank > 0.0 { tank_kg / tank } else { 0.0 };
            let allowed = if cut(Outage::Outlet) {
                0.0
            } else {
                tank.min(p.outlet / 24.0)
            };
            let served = if mix * 1000.0 > p.concentration + 1e-10 {
                y.blocked += usize::from(allowed > 0.0);
                0.0
            } else if mix > 0.0 {
                let fits = allowed.min((p.load - loaded).max(0.0) / mix);
                y.limited += usize::from(fits < allowed - 1e-9);
                fits
            } else {
                allowed
            };
            tank -= served;
            y.treated += served;
            out_kg += mix * served;
            loaded += mix * served;
            let slot = hour >= 7 && hour < 7 + 2 * p.trucks && hour % 2 == 1;
            if slot
                && !cut(Outage::Haul)
                && tank > 1e-9
                && tank + 1e-9 >= p.tank * p.trigger / 100.0
            {
                let truck = TANKER.min(tank);
                tank -= truck;
                y.hauled += truck;
                out_kg += mix * truck;
                y.trips += 1;
            }
            tank_kg = mix * tank;
            if spill + over > 1e-9 && y.first.is_none() {
                y.first = Some(day * 24 + hour);
            }
            if detail {
                y.tank.push(tank);
            }
        }
        if high > y.peak {
            (y.peak, y.peak_day) = (high, day);
        }
        y.input += mm * (area + uphill) / 1000.0 + p.moisture;
        let (layer, layer_kg) = drain.as_ref().map_or((0.0, 0.0), |d| (d.held, d.mass));
        y.held = fast + slow + sump + tank + layer;
        let kept_kg = slow * FRESH / 1000.0 + sump_kg + tank_kg + layer_kg;
        let error = y.input - (y.excluded + y.surface + y.treated + y.hauled + y.short + y.held);
        y.error = y.error.max(error.abs());
        if error.abs() > 1e-6 + y.input * 1e-10
            || (in_kg - out_kg - kept_kg).abs() > 1e-8 + in_kg * 1e-10
        {
            return Err(format!("the water on day {day} does not balance"));
        }
        if detail {
            y.layer.push(deep);
            y.days.push([
                contact,
                arrived,
                y.treated - before[0],
                y.hauled - before[1],
                y.short - before[2],
                sump,
            ]);
        }
    }
    if let Some(d) = drain {
        (y.layer_peak, y.layer_hours, y.layer_over) = (d.peak, d.marked, d.above);
    }
    Ok(y)
}

/// The path water takes from every sample, for drawing.
pub fn terrain(v: &Value) -> Answer {
    let ground = Ground::trace(&integers(v, "z")?)?;
    let below: Vec<i64> = ground
        .below
        .iter()
        .map(|b| b.and_then(|j| i64::try_from(j).ok()).unwrap_or(-1))
        .collect();
    Ok(json!({"kind": "twin.terrain", "below": below}))
}

/// One cell, one year, 8,760 hours.
pub fn storm(v: &Value) -> Answer {
    let ground = Ground::trace(&integers(v, "z")?)?;
    let rain = integers(v, "rain")?;
    let p = Plan::read(&v["plan"])?;
    let land = ground.catchment(p.half, p.east, p.north)?;
    #[allow(clippy::cast_precision_loss)]
    let area = STEP * STEP * land.cell as f64;
    let layer = || match &v["drain"] {
        Value::Null => Ok(None),
        spec => Drain::new(area, spec).map(Some),
    };
    let y = solve(&rain, &land, &p, layer()?, true)?;
    // The same year with each number of trucks, so the page can say how many it takes.
    let by_trucks = (0..=6)
        .map(|trucks| {
            let start = Some(y.start);
            let p = Plan {
                trucks,
                start,
                ..p.clone()
            };
            solve(&rain, &land, &p, layer()?, false).map(|y| y.short)
        })
        .collect::<Result<Vec<f64>, String>>()?;
    #[allow(clippy::cast_precision_loss)]
    let uphill = STEP * STEP * land.upstream.len() as f64;
    let day = |i: usize| y.days.iter().map(|d| d[i]).collect::<Vec<f64>>();
    Ok(json!({
        "kind": "twin.storm",
        "hours": rain.len() * 24,
        "cell_m2": area,
        "uphill_m2": uphill,
        "uphill": land.upstream,
        "start": y.start,
        "rain_mm": y.rain_mm,
        "runon": y.runon,
        "input": y.input,
        "excluded": y.excluded,
        "surface": y.surface,
        "pumped": y.pumped,
        "treated": y.treated,
        "hauled": y.hauled,
        "short": y.short,
        "held": y.held,
        "peak": y.peak,
        "peak_day": y.peak_day,
        "first": y.first,
        "trips": y.trips,
        "blocked": y.blocked,
        "limited": y.limited,
        "error": y.error,
        "by_trucks": by_trucks,
        "layer_peak": y.layer_peak,
        "layer_hours": y.layer_hours,
        "layer_over": y.layer_over,
        "tank_hourly": short(&y.tank, 1),
        "daily": {
            "layer": short(&y.layer, 5),
            "runon": short(&day(0), 2),
            "arrived": short(&day(1), 2),
            "treated": short(&day(2), 2),
            "hauled": short(&day(3), 2),
            "short": short(&day(4), 2),
            "sump": short(&day(5), 2),
        },
    }))
}

/// The same year with the cell at each of a list of spots, to find where it stays dry. A page asks for a few rows at a
/// time, so that it can draw the answer as it comes.
pub fn sweep(v: &Value) -> Answer {
    let ground = Ground::trace(&integers(v, "z")?)?;
    let rain = integers(v, "rain")?;
    let base = Plan::read(&v["plan"])?;
    let mut spots = Vec::new();
    for &north in &integers(v, "north")? {
        for &east in &integers(v, "east")? {
            let p = Plan {
                east,
                north,
                ..base.clone()
            };
            let land = ground.catchment(p.half, east, north)?;
            let y = solve(&rain, &land, &p, None, false)?;
            spots.push(json!([
                east,
                north,
                land.upstream.len(),
                (y.short * 10.0).round() / 10.0,
                (y.runon).round()
            ]));
        }
    }
    Ok(json!({
        "kind": "twin.sweep",
        "years": spots.len(),
        "hours": spots.len() * rain.len() * 24,
        "spots": spots,
    }))
}

/* ---------- A landfill, year by year ---------- */

/// What the filings don't say, set to the research study's middle case: tonnes per m³ as placed, soil as a share of
/// waste, and the share of its volume that waste finally loses, half of it within about seven years.
const PLACED: f64 = 0.80;
const SOIL: f64 = 0.12;
const STRAIN: f64 = 0.15;
const RELAX: f64 = 8.0;

/// How much of its final settlement waste has done after `age` years: two linked springs with damping, which is what
/// FrankenSim solved for the study.
fn settled(age: f64) -> f64 {
    let root = 0.84f64.sqrt();
    let (slow, fast) = ((1.0 - root) / (0.08 * RELAX), (1.0 + root) / (0.08 * RELAX));
    1.0 - (fast * (-slow * age).exp() - slow * (-fast * age).exp()) / (fast - slow)
}

#[derive(Clone, Copy)]
struct Packing {
    density: f64,
    soil: f64,
    strain: f64,
}
/// Volume at the end of year `n`, with waste placed after `known` packed as `new` says.
fn occupied(tons: &[f64], known: usize, new: Packing, curve: &[f64]) -> f64 {
    let n = tons.len();
    tons.iter()
        .enumerate()
        .map(|(i, t)| {
            let (density, soil) = if i < known {
                (PLACED, SOIL)
            } else {
                (new.density, new.soil)
            };
            t / density * (1.0 + soil - new.strain * curve[n - 1 - i])
        })
        .sum()
}

struct Filling {
    /// Tonnes each year, ending with the part-year that finishes the site.
    tons: Vec<f64>,
    /// Volume at each year's end.
    volume: Vec<f64>,
    /// The moment it is full, as a decimal year, unless that's beyond the horizon.
    closes: Option<f64>,
}
/// Puts waste in at the last filed rate, changed by `growth` a year, until `full` says how much more fits.
fn fill(
    past: &[f64],
    rate: f64,
    growth: f64,
    first: i64,
    packing: Packing,
    curve: &[f64],
    room: impl Fn(&[f64], f64) -> f64,
) -> Filling {
    let known = past.len();
    let mut tons = past.to_vec();
    let mut volume: Vec<f64> = (1..=known)
        .map(|n| occupied(&tons[..n], known, packing, curve))
        .collect();
    let mut now = rate;
    let mut closes = None;
    while tons.len() < curve.len() && now > 0.0 {
        now *= 1.0 + growth;
        tons.push(0.0);
        let fits = room(&tons, occupied(&tons, known, packing, curve)).max(0.0);
        let last = tons.len() - 1;
        tons[last] = now.min(fits);
        volume.push(occupied(&tons, known, packing, curve));
        if fits <= now {
            #[allow(clippy::cast_precision_loss)]
            let year = (first + i64::try_from(last).unwrap_or(0)) as f64;
            closes = Some(year + fits / now);
            break;
        }
    }
    Filling {
        tons,
        volume,
        closes,
    }
}

/// Methane made in each year: first-order decay of every earlier year's waste, as EPA's equation HH-1 has it.
fn methane(tons: &[f64], kinds: &[Vec<[f64; 2]>], of: &[usize], years: usize) -> Vec<Vec<f64>> {
    let decades = tons.len().div_ceil(10);
    let mut made = vec![vec![0.0; years]; decades];
    for (x, t) in tons.iter().enumerate() {
        for [potential, k] in &kinds[of[x.min(of.len() - 1)]] {
            let share = -(-k).exp_m1();
            let step = (-k).exp();
            let mut rate = t * potential * share;
            for total in made[x / 10].iter_mut().skip(x + 1) {
                *total += rate;
                rate *= step;
            }
        }
    }
    made
}

/// One landfill from its EPA filings: how it fills and settles, when it is full, what that is worth, and its methane.
pub fn landfill(v: &Value) -> Answer {
    let (s, p) = (&v["site"], &v["plan"]);
    let start = whole(s, "start", 1800, 2100)?;
    let past = series(s, "tons")?;
    let design = number(s, "design", 1.0, 1e10)?;
    if past.is_empty() || past.len() > 200 || past.iter().any(|t| *t < 0.0) {
        return Err("tons must be 1 to 200 yearly amounts".into());
    }
    let packing = Packing {
        density: number(p, "density", 0.3, 1.5)?,
        soil: number(p, "soil", 0.0, 50.0)? / 100.0,
        strain: number(p, "strain", 0.0, 50.0)? / 100.0,
    };
    let middle = Packing {
        density: PLACED,
        soil: SOIL,
        strain: STRAIN,
    };
    let growth = number(p, "growth", -20.0, 20.0)? / 100.0;
    let margin = number(p, "margin", 0.0, 1000.0)?;
    let discount = number(p, "discount", 0.0, 30.0)? / 100.0;
    let known = past.len();
    let horizon = known + count(p, "horizon", 1, 400)?;
    #[allow(clippy::cast_precision_loss)]
    let curve: Vec<f64> = (0..horizon).map(|n| settled(n as f64 + 0.5)).collect();
    let placed: f64 = past.iter().sum();
    let rate = if s["open"] == json!(true) {
        past[known - 1]
    } else {
        0.0
    };

    // The filed design is a tonnage. Filling it at the middle case gives the volume every other plan has to fit.
    let filed = fill(&past, rate, growth, start, middle, &curve, |tons, _| {
        design - tons.iter().sum::<f64>()
    });
    let permit = match filed.closes {
        Some(_) => *filed.volume.last().unwrap_or(&0.0),
        // Beyond the horizon, or no longer filling: the rest as if it were placed fresh.
        None => {
            filed.volume.last().unwrap_or(&0.0)
                + (design - filed.tons.iter().sum::<f64>()).max(0.0) / PLACED
                    * (1.0 + SOIL - STRAIN * curve[0])
        }
    };
    let each = (1.0 + packing.soil - packing.strain * curve[0]) / packing.density;
    // The filed path settles through its last part-year, so it can stand higher the year before it closes. Each year a
    // plan may use the volume the filing itself would, or the finished volume if that's more. The sliver is for rounding.
    let mine = fill(&past, rate, growth, start, packing, &curve, |tons, now| {
        let filing = filed.volume.get(tons.len() - 1).copied().unwrap_or(0.0);
        (permit.max(filing) * (1.0 + 1e-12) - now) / each
    });

    // What the plan is worth over the middle case: the margin on the extra tonnes, in the last filing year's money.
    let worth = |f: &Filling| -> f64 {
        f.tons[known..]
            .iter()
            .zip(1i32..)
            .map(|(t, n)| t * margin / (1.0 + discount).powi(n))
            .sum()
    };
    let mut answer = json!({
        "kind": "twin.landfill",
        "start": start,
        "known": known,
        "placed": placed,
        "permit_m3": permit,
        "tons": short(&mine.tons, 0),
        "volume": short(&mine.volume, 0),
        "volume_now": occupied(&past, known, middle, &curve),
        "settled": short(&curve[..mine.tons.len().max(filed.tons.len())], 6),
        "closes": mine.closes,
        "filed_closes": filed.closes,
        "takes": mine.tons.iter().sum::<f64>(),
        "filed_takes": filed.tons.iter().sum::<f64>(),
        "worth": worth(&mine) - worth(&filed),
    });

    if let Some(kinds) = s["gas"]["kinds"].as_array() {
        let kinds = kinds
            .iter()
            .map(|k| {
                k.as_array()?
                    .iter()
                    .map(|p| Some([p[0].as_f64()?, p[1].as_f64().filter(|k| *k >= 0.0)?]))
                    .collect::<Option<Vec<[f64; 2]>>>()
            })
            .collect::<Option<Vec<_>>>()
            .ok_or("gas.kinds must be lists of [potential, k]")?;
        let of = integers(&s["gas"], "of")?
            .into_iter()
            .map(|i| usize::try_from(i).ok().filter(|i| *i < kinds.len()))
            .collect::<Option<Vec<usize>>>()
            .filter(|of| of.len() == known)
            .ok_or("gas.of must name a kind for each year")?;
        let more = p["keeps_filling"] != json!(false);
        let tons = if more { &mine.tons } else { &past };
        let after = count(p, "after", 1, 150)?;
        let years = tons.len().max(known) + after;
        let by_decade = methane(tons, &kinds, &of, years);
        let made: Vec<f64> = (0..years)
            .map(|y| by_decade.iter().map(|d| d[y]).sum())
            .collect();
        let collect = number(p, "collect", 0.0, 100.0)? / 100.0;
        let better = number(p, "better", 0.0, 100.0)? / 100.0;
        let from = count(p, "better_from", 1800, 2400)?;
        let next = known..(known + 30).min(years);
        let first = usize::try_from(start).map_err(|e| e.to_string())?;
        let total =
            |rate: &dyn Fn(usize) -> f64| next.clone().map(|y| made[y] * rate(y)).sum::<f64>();
        answer["gas"] = json!({
            "made": short(&made, 3),
            "decades": by_decade.iter().map(|d| short(d, 1)).collect::<Vec<_>>(),
            "at_filing": made[known - 1],
            "collected": total(&|_| collect),
            "with_better": total(&|y| if first + y >= from { better } else { collect }),
            "next_30": total(&|_| 1.0),
        });
    }
    Ok(answer)
}

/// When every landfill in a list reaches its filed design tonnage, if each keeps its last filed pace.
pub fn fleet(v: &Value) -> Answer {
    let growth = number(v, "growth", -20.0, 20.0)? / 100.0;
    let to = whole(v, "to", 2024, 2200)?;
    let mut closes = Vec::new();
    for row in v["sites"].as_array().ok_or("sites must be a list")? {
        let mut n = row.as_array().into_iter().flatten().map(Value::as_f64);
        let (Some(Some(year)), Some(Some(design)), Some(Some(mut placed)), Some(Some(mut rate))) =
            (n.next(), n.next(), n.next(), n.next())
        else {
            return Err("each site is [year, design, placed, rate]".into());
        };
        let mut y = year;
        let mut at = None;
        #[allow(clippy::cast_precision_loss)]
        while y < to as f64 && rate > 0.0 {
            y += 1.0;
            rate *= 1.0 + growth;
            if placed + rate >= design {
                at = Some(((y + (design - placed) / rate) * 100.0).round() / 100.0);
                break;
            }
            placed += rate;
        }
        closes.push(at);
    }
    Ok(json!({"kind": "twin.fleet", "closes": closes}))
}

/// Volume gained and lost inside a box between two surveys of 10 m cells, in millimetres of height.
pub fn surveys(v: &Value) -> Answer {
    let size = count(v, "size", 2, 200)?;
    let (a, b) = (integers(v, "before")?, integers(v, "after")?);
    if a.len() != size * size || b.len() != a.len() {
        return Err("both surveys must cover the square".into());
    }
    let edge = i64::try_from(size).map_err(|e| e.to_string())? - 1;
    let [x0, y0, x1, y1] = ["x0", "y0", "x1", "y1"].map(|k| count(v, k, 0, edge));
    let (x0, y0, x1, y1) = (x0?, y0?, x1?, y1?);
    let (mut rise, mut fall, mut cells, mut top) = (0i64, 0i64, 0usize, 0i64);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (old, new) = (a[y * size + x], b[y * size + x]);
            // A cell that one survey missed counts for neither.
            if old < 0 || new < 0 {
                continue;
            }
            let d = new - old;
            cells += 1;
            rise += d.max(0);
            fall += (-d).max(0);
            top = top.max(d);
        }
    }
    // A millimetre over 100 m² is a tenth of a cubic metre.
    #[allow(clippy::cast_precision_loss)]
    let m3 = |mm: i64| mm as f64 / 10.0;
    Ok(json!({
        "kind": "twin.surveys", "cells": cells, "rise_m3": m3(rise), "fall_m3": m3(fall), "net_m3": m3(rise - fall),
        "top_mm": top,
    }))
}
