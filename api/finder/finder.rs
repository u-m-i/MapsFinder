//! Recommends direct bus routes between two places of the Bucaramanga area.
//!
//! usage: finder <from> <to> [max walk in meters]
//!        finder serve [port]     HTTP API and map, see finder/server.rs
//!        finder clean            writes dumps/db/clean.json
//!
//! A place is "lat,lng", a street address or the name of a place.
//! Routes come from `dumps/db/routes.json` (written by `scraper/getKML.js`).
//! The vertex order of each KML line is the driving direction of the bus.

#[path = "./clean.rs"]
mod clean;
#[path = "./geo.rs"]
mod geo;
#[path = "./server.rs"]
mod server;

use serde::{Deserialize, Serialize};
use std::env::args;
use std::fs::File;
use std::io::BufReader;
use std::process::exit;

const DB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/dumps/db");

/// South-west and north-east corners of the area covered by the maps, as (lat, lng)
const AREA: ((f64, f64), (f64, f64)) = ((6.96, -73.19), (7.22, -73.03));

const DEFAULT_WALK: f64 = 500.0; // meters
const WALK_SPEED: f64 = 75.0; // meters per minute, assumed
const BUS_SPEED: f64 = 250.0; // meters per minute (15 km/h), assumed
const MAX_LOOP_GAP: f64 = 100.0; // a line whose ends are closer than this is a loop
const TOP: usize = 5;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRoute {
    route_code: String,
    route_titel: String,
    route_string: String,
    lines: Vec<Vec<(f64, f64)>>, // (lng, lat)
}

/// What `dumps/db/fullDump.json` (datos.gov.co) knows about a route
#[derive(Deserialize, Default, Clone)]
struct Record {
    codigo: String,
    recorrido: Option<String>,
    empresa: Option<String>,
    cartel_de_ruta_ida: Option<String>,
    hora_primer_despacho: Option<String>,
    hora_ultimo_despacho: Option<String>,
    frecuencia_de_despacho_hora_pico: Option<String>,
    frecuencia_despacho_hora_valle: Option<String>,
}

/// Everything about a route that is not its geometry, already cleaned
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    code: String,
    title: String,
    company: Option<String>,
    sign: Option<String>,
    first_departure: Option<String>,
    last_departure: Option<String>,
    minutes_between_buses_peak: Option<String>,
    minutes_between_buses_off_peak: Option<String>,
    /// From the official data set
    official: clean::Itinerary,
    /// From the page of the map, the one that matches the drawing
    mapped: clean::Itinerary,
}

struct Route {
    card: Card,
    lines: Vec<Vec<Point>>,
}

/// Meters east and north. Flat projection, good enough at the size of a city
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

fn meters_per_degree() -> (f64, f64) {
    (111_320.0 * 7.09_f64.to_radians().cos(), 110_574.0) // (lng, lat)
}

fn project(lat: f64, lng: f64) -> Point {
    let (x, y) = meters_per_degree();
    Point { x: lng * x, y: lat * y }
}

/// (lat, lng)
fn unproject(p: Point) -> (f64, f64) {
    let (x, y) = meters_per_degree();
    (p.y / y, p.x / x)
}

fn within_area(lat: f64, lng: f64) -> bool {
    let ((south, west), (north, east)) = AREA;
    (south..=north).contains(&lat) && (west..=east).contains(&lng)
}

fn distance(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// A moment in which the bus passes near a place
#[derive(Clone, Copy)]
struct Pass {
    walk: f64,  // meters from the place to the line
    along: f64, // meters from the start of the line
}

/// Every time the line passes within `radius` of `place`, keeping the closest point of each.
/// A route can pass the same place twice, e.g. going and coming back.
fn passes(line: &[Point], place: Point, radius: f64) -> Vec<Pass> {
    let mut found = Vec::new();
    let mut best: Option<Pass> = None;
    let mut travelled = 0.0;

    for segment in line.windows(2) {
        let (a, b) = (segment[0], segment[1]);
        let length = distance(a, b);
        // Fraction of the segment where the closest point to `place` is
        let t = if length == 0.0 {
            0.0
        } else {
            (((place.x - a.x) * (b.x - a.x) + (place.y - a.y) * (b.y - a.y)) / (length * length))
                .clamp(0.0, 1.0)
        };
        let closest = Point { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) };
        let walk = distance(place, closest);

        if walk <= radius {
            if best.is_none_or(|p| walk < p.walk) {
                best = Some(Pass { walk, along: travelled + t * length });
            }
        } else {
            found.extend(best.take());
        }
        travelled += length;
    }
    found.extend(best);
    found
}

fn length(line: &[Point]) -> f64 {
    line.windows(2).map(|s| distance(s[0], s[1])).sum()
}

/// The piece of the line from `from` to `to` meters. Goes around when `to` is behind `from`
fn slice(line: &[Point], from: f64, to: f64) -> Vec<Point> {
    let total = length(line);
    if to < from {
        let mut around = slice(line, from, total);
        around.extend(slice(line, 0.0, to));
        return around;
    }
    let mut piece = Vec::new();
    let mut travelled = 0.0;
    for segment in line.windows(2) {
        let (a, b) = (segment[0], segment[1]);
        let step = distance(a, b);
        let at = |meters: f64| {
            let t = if step == 0.0 { 0.0 } else { (meters - travelled) / step };
            Point { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) }
        };
        if travelled + step >= from && travelled <= to {
            if piece.is_empty() {
                piece.push(at(from.max(travelled)));
            }
            piece.push(at(to.min(travelled + step)));
        }
        travelled += step;
    }
    piece
}

#[derive(Debug)]
struct Trip {
    walk_to: f64,
    ride: f64,
    walk_from: f64,
    board: f64,  // meters from the start of the line
    alight: f64,
}

impl Trip {
    fn minutes(&self) -> f64 {
        (self.walk_to + self.walk_from) / WALK_SPEED + self.ride / BUS_SPEED
    }
}

/// Fastest way to go from `origin` to `destination` riding this line only, if there is one
fn best_trip(line: &[Point], origin: Point, destination: Point, radius: f64) -> Option<Trip> {
    let total = length(line);
    let is_loop = distance(*line.first()?, *line.last()?) <= MAX_LOOP_GAP;
    let alights = passes(line, destination, radius);
    let mut trips = Vec::new();

    for board in passes(line, origin, radius) {
        for alight in &alights {
            let mut ride = alight.along - board.along;
            // The bus only goes forward. On a loop it comes around again
            if ride < 0.0 && is_loop {
                ride += total;
            }
            if ride > 0.0 {
                trips.push(Trip {
                    walk_to: board.walk,
                    ride,
                    walk_from: alight.walk,
                    board: board.along,
                    alight: alight.along,
                });
            }
        }
    }
    trips.into_iter().min_by(|a, b| a.minutes().total_cmp(&b.minutes()))
}

/// Straight line, so it is a low estimate
fn walking_minutes(origin: Point, destination: Point) -> f64 {
    distance(origin, destination) / WALK_SPEED
}

/// The fastest trips, as (route, piece of its line that is ridden, trip)
fn find_trips(routes: &[Route], origin: Point, destination: Point, radius: f64) -> Vec<(&Route, Vec<Point>, Trip)> {
    let mut trips: Vec<_> = routes
        .iter()
        .filter_map(|route| {
            route
                .lines
                .iter()
                .filter_map(|line| Some((line, best_trip(line, origin, destination, radius)?)))
                .min_by(|a, b| a.1.minutes().total_cmp(&b.1.minutes()))
                .map(|(line, trip)| (route, slice(line, trip.board, trip.alight), trip))
        })
        .collect();
    trips.sort_by(|a, b| a.2.minutes().total_cmp(&b.2.minutes()));
    trips.truncate(TOP);
    trips
}

fn read<T: serde::de::DeserializeOwned>(name: &str) -> Result<T, String> {
    let path = format!("{DB}/{name}");
    let file = File::open(&path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_reader(BufReader::new(file)).map_err(|e| format!("{path}: {e}"))
}

/// "28 A" in the maps is "28A" in the data set
fn code(text: &str) -> String {
    text.replace(' ', "")
}

fn load_routes() -> Result<Vec<Route>, String> {
    let records: Vec<Record> = read("fullDump.json")?;
    Ok(read::<Vec<RawRoute>>("routes.json")?
        .into_iter()
        .map(|raw| {
            let code = code(&raw.route_code);
            // Some codes are repeated in the data set, the first one is taken
            let record = records.iter().find(|r| self::code(&r.codigo) == code).cloned().unwrap_or_default();
            let card = Card {
                code,
                title: raw.route_titel,
                company: record.empresa,
                sign: record.cartel_de_ruta_ida,
                first_departure: record.hora_primer_despacho,
                last_departure: record.hora_ultimo_despacho,
                minutes_between_buses_peak: record.frecuencia_de_despacho_hora_pico,
                minutes_between_buses_off_peak: record.frecuencia_despacho_hora_valle,
                official: clean::clean(record.recorrido.as_deref().unwrap_or_default()),
                mapped: clean::clean(&raw.route_string),
            };
            let lines = raw
                .lines
                .iter()
                .map(|line| line.iter().map(|&(lng, lat)| project(lat, lng)).collect())
                .collect();
            Route { card, lines }
        })
        .collect())
}

/// Saves the cleaned routes and reports how many of their streets exist in the map
fn write_clean(routes: &[Route], streets: &geo::Streets) -> Result<(), String> {
    let cards: Vec<&Card> = routes.iter().map(|r| &r.card).collect();
    let path = format!("{DB}/clean.json");
    let json = serde_json::to_string_pretty(&cards).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("{path}: {e}"))?;

    let named: Vec<&str> = cards
        .iter()
        .flat_map(|c| c.official.stops.iter().chain(&c.mapped.stops))
        .filter(|s| s.kind == clean::Kind::Street && s.name.chars().any(|c| c.is_ascii_digit()))
        .map(|s| s.name.as_str())
        .collect();
    let known = named.iter().filter(|name| streets.knows(name)).count();
    println!("{} routes saved in {path}", cards.len());
    println!("{known} of {} numbered streets exist in OpenStreetMap", named.len());
    Ok(())
}

fn run() -> Result<(), String> {
    let input: Vec<String> = args().skip(1).collect();
    let usage = "usage: finder <from> <to> [max walk in meters] | serve [port] | clean";
    let command = input.first().ok_or(usage)?;
    let (routes, streets) = (load_routes()?, geo::Streets::load()?);

    match command.as_str() {
        "clean" => return write_clean(&routes, &streets),
        "serve" => {
            let port = match input.get(1) {
                Some(port) => port.clone(),
                None => std::env::var("PORT").unwrap_or_else(|_| "8080".into()),
            };
            let port = port.parse().map_err(|_| format!("'{port}' is not a port"))?;
            return server::serve(&routes, &streets, port);
        }
        _ => {}
    }

    let to = input.get(1).ok_or(usage)?;
    let radius = match input.get(2) {
        Some(meters) => meters.parse().map_err(|_| format!("'{meters}' is not a distance"))?,
        None => DEFAULT_WALK,
    };
    let (from, to) = (geo::locate(&streets, command)?, geo::locate(&streets, to)?);
    println!("from: {}\nto:   {}", from.label, to.label);

    let trips = find_trips(&routes, from.point(), to.point(), radius);
    let on_foot = walking_minutes(from.point(), to.point());
    if trips.first().is_none_or(|t| on_foot < t.2.minutes()) {
        println!("\nWalking there is about {on_foot:.0} min");
    }
    if trips.is_empty() {
        println!("No direct route within {radius} m of both places");
    }
    for (i, (route, piece, trip)) in trips.iter().enumerate() {
        println!(
            "\n{:>5}  {}\n       walk {:.0} m, ride {:.1} km, walk {:.0} m  ~{:.0} min",
            route.card.code,
            route.card.title,
            trip.walk_to,
            trip.ride / 1000.0,
            trip.walk_from,
            trip.minutes(),
        );
        // Directions only for the best one, to keep the output short
        if i == 0 {
            let corner = |p: Option<&Point>| p.and_then(|&p| streets.reverse(p)).unwrap_or_default();
            println!("       board at {}", corner(piece.first()));
            for leg in streets.legs(piece) {
                println!("         {:<9} on {} ({:.0} m)", leg.heading, leg.street, leg.meters);
            }
            println!("       get off at {}", corner(piece.last()));
        }
    }
    Ok(())
}

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    /// 1 km square, driven counterclockwise from its south-west corner
    fn square() -> Vec<Point> {
        vec![at(0.0, 0.0), at(1000.0, 0.0), at(1000.0, 1000.0), at(0.0, 1000.0), at(0.0, 0.0)]
    }

    #[test]
    fn rides_forward() {
        let trip = best_trip(&square(), at(200.0, 10.0), at(800.0, -20.0), 100.0).unwrap();
        assert_eq!((trip.walk_to, trip.ride, trip.walk_from), (10.0, 600.0, 20.0));
    }

    #[test]
    fn goes_around_the_loop_to_go_back() {
        let trip = best_trip(&square(), at(800.0, 0.0), at(200.0, 0.0), 100.0).unwrap();
        assert_eq!(trip.ride, 3400.0);
        assert_eq!(length(&slice(&square(), trip.board, trip.alight)), 3400.0);
    }

    #[test]
    fn open_line_cannot_go_back() {
        let line = [at(0.0, 0.0), at(1000.0, 0.0)];
        assert!(best_trip(&line, at(800.0, 0.0), at(200.0, 0.0), 100.0).is_none());
    }

    #[test]
    fn nothing_when_too_far() {
        assert!(best_trip(&square(), at(500.0, 500.0), at(800.0, 0.0), 100.0).is_none());
    }
}
