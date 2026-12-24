//! Addresses to coordinates and back, and the streets a bus goes through.
//!
//! Street addresses are solved offline with the OpenStreetMap streets in
//! `dumps/db/streets.json`. Named places are asked to Nominatim.

use crate::{distance, project, unproject, within_area, Point};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const STREETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/dumps/db/streets.json");
const CELL: f64 = 100.0; // meters, side of the grid used to find nearby segments

/// Town centers, to tell apart the streets with the same name in each one
const TOWNS: [(&str, f64, f64); 4] = [
    ("bucaramanga", 7.1193, -73.1227),
    ("floridablanca", 7.0628, -73.0873),
    ("girón", 7.0682, -73.1698),
    ("piedecuesta", 6.9875, -73.0495),
];

#[derive(Deserialize)]
struct RawStreet {
    name: String,
    points: Vec<(f64, f64)>, // (lng, lat)
}

struct Segment {
    street: usize,
    a: Point,
    b: Point,
}

pub struct Streets {
    names: Vec<String>,
    by_key: HashMap<String, usize>,
    segments: Vec<Segment>,
    grid: HashMap<(i32, i32), Vec<usize>>,
}

/// A street a bus goes through
#[derive(Serialize)]
pub struct Leg {
    pub street: String,
    pub heading: &'static str,
    pub meters: f64,
}

/// "Avenida Calle 56" and "calle 56" are the same street
fn key(name: &str) -> String {
    let name = name.to_lowercase();
    name.strip_prefix("avenida ")
        .filter(|rest| rest.starts_with("calle") || rest.starts_with("carrera"))
        .unwrap_or(&name)
        .to_string()
}

fn cell(p: Point) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

fn closest_on(segment: &Segment, p: Point) -> Point {
    let (a, b) = (segment.a, segment.b);
    let squared = distance(a, b).powi(2);
    let t = if squared == 0.0 {
        0.0
    } else {
        (((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / squared).clamp(0.0, 1.0)
    };
    Point { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) }
}

fn heading(from: Point, to: Point) -> &'static str {
    let angle = (to.x - from.x).atan2(to.y - from.y).to_degrees();
    let names = ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"];
    names[((angle + 360.0 + 22.5) / 45.0) as usize % 8]
}

/// One spelling for every way of writing an address:
/// "Cra27#36 - 14", "KR 27 Nro. 36-14" and "carrera 27 #36–14" are all "carrera 27 # 36-14"
fn normalize(address: &str) -> String {
    static REWRITES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"[–—]", "-"),
            (r"＃", "#"),
            // Street kinds, also when glued to their number
            (r"\b(?:carrera|cra|cr|kra|kr)(?:\b\.?\s*|(\d))", "carrera ${1}"),
            (r"\b(?:calle|clle|cll|cl)(?:\b\.?\s*|(\d))", "calle ${1}"),
            (r"\b(?:diagonal|diag|dg)(?:\b\.?\s*|(\d))", "diagonal ${1}"),
            (r"\b(?:transversal|transv|tv)(?:\b\.?\s*|(\d))", "transversal ${1}"),
            // "No.", "Nro", "número", "N°" before a number mean '#'
            (r"\bn(?:úmero|umero|um|ro|o|°|º)\.?\s*(\d)", "# ${1}"),
            (r"\s*#[#\s]*", " # "),
            (r"(\d[a-z]?)\s*-\s*(\d)", "${1}-${2}"),
            // "36 a" is "36A" in the map. Stops at 'h' to leave "45 y carrera" alone
            (r"(\d) ([a-h])\b", "${1}${2}"),
            (r"\s+", " "),
        ]
        .map(|(pattern, new)| (Regex::new(pattern).expect("valid pattern"), new))
        .into()
    });
    let mut text = address.to_lowercase();
    for (pattern, new) in REWRITES.iter() {
        text = pattern.replace_all(&text, *new).into_owned();
    }
    text.trim().to_string()
}

/// The two streets of an address: "Carrera 27 # 36-14" or "Calle 45 con Carrera 27"
fn corner(address: &str) -> Option<(String, String)> {
    const NUMBER: &str = r"\d+[a-z]?(?: norte)?";
    static CORNER: LazyLock<Regex> = LazyLock::new(|| {
        let street = format!("((?:carrera|calle|diagonal|transversal) {NUMBER})");
        Regex::new(&format!(r"^{street} (?:con|y|&) {street}\b")).expect("valid pattern")
    });
    // The '#' may be missing when the house number is there: "carrera 27 36-14"
    static PLATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"^(carrera|calle) ({NUMBER}) (?:# ({NUMBER})|({NUMBER})-\d+)"
        ))
        .expect("valid pattern")
    });
    let address = normalize(address);
    if let Some(found) = CORNER.captures(&address) {
        return Some((found[1].to_string(), found[2].to_string()));
    }
    let found = PLATE.captures(&address)?;
    // The number after '#' is the crossing street, of the other kind
    let other = if &found[1] == "carrera" { "calle" } else { "carrera" };
    let cross = found.get(3).or(found.get(4))?.as_str();
    Some((format!("{} {}", &found[1], &found[2]), format!("{other} {cross}")))
}

impl Streets {
    pub fn load() -> Result<Self, String> {
        let file = File::open(STREETS).map_err(|e| format!("{STREETS}: {e}"))?;
        let raw: Vec<RawStreet> =
            serde_json::from_reader(BufReader::new(file)).map_err(|e| format!("{STREETS}: {e}"))?;
        Ok(Self::new(raw))
    }

    fn new(raw: Vec<RawStreet>) -> Self {
        let mut streets = Streets {
            names: Vec::new(),
            by_key: HashMap::new(),
            segments: Vec::new(),
            grid: HashMap::new(),
        };
        // Ways that are named but are not streets a bus is known by
        let skipped = ["Cicloruta", "Metrolínea", "Parqueadero", "Salida", "Retorno"];
        for way in raw.into_iter().filter(|way| !skipped.iter().any(|s| way.name.starts_with(s))) {
            let street = *streets.by_key.entry(key(&way.name)).or_insert_with(|| {
                streets.names.push(way.name.clone());
                streets.names.len() - 1
            });
            for pair in way.points.windows(2) {
                let (a, b) = (project(pair[0].1, pair[0].0), project(pair[1].1, pair[1].0));
                // The segment goes in every cell its bounding box touches
                let (from, to) = (cell(a), cell(b));
                for x in from.0.min(to.0)..=from.0.max(to.0) {
                    for y in from.1.min(to.1)..=from.1.max(to.1) {
                        streets.grid.entry((x, y)).or_default().push(streets.segments.len());
                    }
                }
                streets.segments.push(Segment { street, a, b });
            }
        }
        streets
    }

    /// Segments closer than `radius` (at most one cell) with their distance
    fn near(&self, p: Point, radius: f64) -> impl Iterator<Item = (&Segment, f64)> {
        let (x, y) = cell(p);
        (x - 1..=x + 1)
            .flat_map(move |x| (y - 1..=y + 1).map(move |y| (x, y)))
            .filter_map(|c| self.grid.get(&c))
            .flatten()
            .map(move |&i| (&self.segments[i], distance(p, closest_on(&self.segments[i], p))))
            .filter(move |&(_, d)| d <= radius)
    }

    /// Where two streets cross, the one closest to `town`
    fn intersection(&self, first: &str, second: &str, town: Point) -> Option<Point> {
        let first = *self.by_key.get(first)?;
        let second = *self.by_key.get(second)?;
        self.segments
            .iter()
            .filter(|s| s.street == first)
            .flat_map(|s| [s.a, s.b])
            .filter(|&p| self.near(p, 30.0).any(|(s, _)| s.street == second))
            .min_by(|&a, &b| distance(a, town).total_cmp(&distance(b, town)))
    }

    /// Nearest street, and the nearest one crossing it: "Carrera 27 con Calle 36"
    pub fn reverse(&self, p: Point) -> Option<String> {
        let mut near: Vec<_> = self.near(p, CELL).collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        let street = near.first()?.0.street;
        let cross = near.iter().find(|(s, _)| s.street != street);
        Some(match cross {
            Some((cross, _)) => format!("{} con {}", self.names[street], self.names[cross.street]),
            None => self.names[street].clone(),
        })
    }

    /// Whether a street with this name exists, used to measure the cleaning
    pub fn knows(&self, name: &str) -> bool {
        self.by_key.contains_key(&key(name))
    }

    /// Streets under a bus line, in order. The line is sampled every 20 m and
    /// each sample takes the closest street that goes the same way
    pub fn legs(&self, line: &[Point]) -> Vec<Leg> {
        const STEP: f64 = 20.0;
        // (street, meters, start, end)
        let mut runs: Vec<(usize, f64, Point, Point)> = Vec::new();
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = distance(a, b);
            if length == 0.0 {
                continue;
            }
            let steps = (length / STEP).ceil();
            for i in 0..steps as usize {
                let t = (i as f64 + 0.5) / steps;
                let p = Point { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) };
                let found = self
                    .near(p, 20.0)
                    .filter(|(s, _)| {
                        let dot = (s.b.x - s.a.x) * (b.x - a.x) + (s.b.y - s.a.y) * (b.y - a.y);
                        dot.abs() > 0.8 * distance(s.a, s.b) * length
                    })
                    .min_by(|x, y| x.1.total_cmp(&y.1));
                let Some((segment, _)) = found else { continue };
                match runs.last_mut() {
                    Some(run) if run.0 == segment.street => {
                        run.1 += length / steps;
                        run.3 = p;
                    }
                    _ => runs.push((segment.street, length / steps, p, p)),
                }
            }
        }
        // Short runs are corners and matching noise. Joining again after removing them
        runs.retain(|run| run.1 >= 80.0);
        runs.dedup_by(|next, last| {
            let same = next.0 == last.0;
            if same {
                last.1 += next.1;
                last.3 = next.3;
            }
            same
        });
        runs.into_iter()
            .map(|(street, meters, start, end)| Leg {
                street: self.names[street].clone(),
                heading: heading(start, end),
                meters: meters.round(),
            })
            .collect()
    }
}

#[derive(Serialize)]
pub struct Location {
    pub lat: f64,
    pub lng: f64,
    /// What was understood
    pub label: String,
}

impl Location {
    pub fn point(&self) -> Point {
        project(self.lat, self.lng)
    }
}

#[derive(Deserialize)]
struct Found {
    lat: String,
    lon: String,
    display_name: String,
}

/// Asks OpenStreetMap's Nominatim for a named place.
/// Its usage policy allows one request per second and no autocomplete.
fn search_place(query: &str) -> Result<Location, String> {
    type Cache = HashMap<String, (f64, f64, String)>;
    static STATE: LazyLock<Mutex<(Option<Instant>, Cache)>> = LazyLock::new(Default::default);
    let mut state = STATE.lock().map_err(|e| e.to_string())?;

    if let Some((lat, lng, label)) = state.1.get(query) {
        return Ok(Location { lat: *lat, lng: *lng, label: label.clone() });
    }
    if let Some(last) = state.0 {
        std::thread::sleep(Duration::from_millis(1100).saturating_sub(last.elapsed()));
    }
    state.0 = Some(Instant::now());

    let response = ureq::get("https://nominatim.openstreetmap.org/search")
        .set("User-Agent", "MapsFinder-prototype/0.1")
        .timeout(Duration::from_secs(20))
        .query("q", query)
        .query("format", "jsonv2")
        .query("limit", "1")
        .query("countrycodes", "co")
        .query("viewbox", "-73.19,7.22,-73.03,6.96")
        .query("bounded", "1")
        .call()
        .map_err(|e| format!("Geocoder failed: {e}"))?;
    let found: Vec<Found> = serde_json::from_reader(response.into_reader()).map_err(|e| e.to_string())?;

    let first = found.into_iter().next().ok_or(format!("Place not found: '{query}'"))?;
    let lat: f64 = first.lat.parse().map_err(|_| "Geocoder sent a bad latitude")?;
    let lng: f64 = first.lon.parse().map_err(|_| "Geocoder sent a bad longitude")?;
    state.1.insert(query.to_string(), (lat, lng, first.display_name.clone()));
    Ok(Location { lat, lng, label: first.display_name })
}

/// Coordinates of `text`, which is "lat,lng", a street address or the name of a place
pub fn locate(streets: &Streets, text: &str) -> Result<Location, String> {
    let numbers = text
        .split_once(',')
        .and_then(|(lat, lng)| Some((lat.trim().parse::<f64>().ok()?, lng.trim().parse::<f64>().ok()?)));

    let location = if let Some((lat, lng)) = numbers {
        let label = streets.reverse(project(lat, lng)).unwrap_or_else(|| text.to_string());
        Location { lat, lng, label }
    } else if let Some((first, second)) = corner(text) {
        let lower = text.to_lowercase().replace("giron", "girón");
        // The last town named wins, Bucaramanga when there is none
        let (_, lat, lng) = TOWNS
            .iter()
            .filter(|town| lower.contains(town.0))
            .max_by_key(|town| lower.rfind(town.0))
            .unwrap_or(&TOWNS[0]);
        let town = project(*lat, *lng);
        let point = streets
            .intersection(&first, &second, town)
            .filter(|&p| distance(p, town) < 6000.0)
            .ok_or(format!("No corner of '{first}' and '{second}' found"))?;
        let (lat, lng) = unproject(point);
        Location { lat, lng, label: format!("{first} con {second}") }
    } else if normalize(text).starts_with('#') {
        return Err(format!("Write the street before the number: 'Carrera 27 {}'", text.trim()));
    } else {
        search_place(text)?
    };

    if !within_area(location.lat, location.lng) {
        return Err(format!("'{text}' is outside the Bucaramanga metropolitan area"));
    }
    Ok(location)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colombian_addresses() {
        let expected = Some(("carrera 27".to_string(), "calle 36".to_string()));
        for address in [
            "Carrera 27 #36-14",
            "Carrera 27 # 36 - 14",
            "cra27#36-14",
            "Cra. 27 #36–14",
            "KR 27 Nro. 36-14",
            "carrera 27 No36-14, Bucaramanga",
            "Carrera 27 N° 36-14",
            "carrera 27 número 36-14",
            "Carrera 27 36-14",
            "Kr27 con Cl36",
            "carrera 27 y calle 36",
        ] {
            assert_eq!(corner(address), expected, "{address}");
        }
        assert_eq!(corner("Calle 36 A #27-14"), Some(("calle 36a".to_string(), "carrera 27".to_string())));
        assert_eq!(corner("Calle 10 Norte #5-20"), Some(("calle 10 norte".to_string(), "carrera 5".to_string())));
        assert_eq!(corner("Centro Comercial Cacique"), None);
        assert_eq!(corner("Carrera 27"), None);
    }

    #[test]
    fn finds_corners_and_names_them_back() {
        // A cross at the center of Bucaramanga
        let street = |name: &str, points: [(f64, f64); 3]| RawStreet { name: name.into(), points: points.into() };
        let streets = Streets::new(vec![
            street("Carrera 27", [(-73.12, 7.119), (-73.12, 7.12), (-73.12, 7.121)]),
            street("Calle 36", [(-73.121, 7.12), (-73.12, 7.12), (-73.119, 7.12)]),
        ]);
        let found = locate(&streets, "Carrera 27 # 36-10").unwrap();
        assert!((found.lat - 7.12).abs() < 1e-6 && (found.lng + 73.12).abs() < 1e-6);
        assert_eq!(streets.reverse(project(7.1201, -73.1205)).unwrap(), "Calle 36 con Carrera 27");
    }
}
