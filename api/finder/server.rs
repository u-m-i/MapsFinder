//! HTTP API for data visualization, only reachable from this machine unless `HOST` says otherwise.
//! The page that uses it is in `web/`.
//!
//! GET /api/routes                         code and title of every route
//! GET /api/routes/{code}                  cleaned route card, streets and GeoJSON line
//! GET /api/trips?from=&to=&walk=          best direct routes with directions
//! GET /api/geocode?q=                     address or place to coordinates
//! GET /api/reverse?at=lat,lng             coordinates to nearest corner
//! GET /api/network                        every line, as a GeoJSON FeatureCollection

use crate::geo::{self, Streets};
use crate::{find_trips, project, unproject, walking_minutes, Point, Route, DEFAULT_WALK};
use serde_json::{json, Value};
use tiny_http::{Header, Method, Response, Server};

fn line_string(line: &[Point]) -> Value {
    let coordinates: Vec<[f64; 2]> = line
        .iter()
        .map(|&p| {
            let (lat, lng) = unproject(p);
            // Six decimals are about 10 cm
            [(lng * 1e6).round() / 1e6, (lat * 1e6).round() / 1e6]
        })
        .collect();
    json!({ "type": "LineString", "coordinates": coordinates })
}

fn feature(route: &Route, line: &[Point]) -> Value {
    json!({
        "type": "Feature",
        "properties": { "code": route.card.code, "title": route.card.title },
        "geometry": line_string(line),
    })
}

/// "a=1&b=two+words%21" into pairs
fn parameters(query: &str) -> Vec<(String, String)> {
    let decode = |text: &str| {
        let bytes = text.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
            match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
                (b'%', Some(byte)) => {
                    out.push(byte);
                    i += 2;
                }
                (b'+', _) => out.push(b' '),
                (byte, _) => out.push(byte),
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(k, v)| (decode(k), decode(v)))
        .collect()
}

/// Status and body of an API call
fn answer(routes: &[Route], streets: &Streets, path: &str, query: &str) -> (u16, Value) {
    let parameters = parameters(query);
    let parameter = |name: &str| {
        parameters
            .iter()
            .find(|p| p.0 == name && !p.1.trim().is_empty())
            .map(|p| p.1.as_str())
            .ok_or(format!("Missing parameter '{name}'"))
    };

    let body: Result<Value, String> = match path {
        "/api/routes" => Ok(routes
            .iter()
            .map(|r| json!({ "code": r.card.code, "title": r.card.title }))
            .collect()),
        "/api/network" => Ok(json!({
            "type": "FeatureCollection",
            "features": routes.iter().flat_map(|r| r.lines.iter().map(move |l| feature(r, l))).collect::<Vec<_>>(),
        })),
        "/api/geocode" => parameter("q").and_then(|q| geo::locate(streets, q)).map(|l| json!(l)),
        "/api/reverse" => parameter("at").and_then(|at| {
            let (lat, lng) = at
                .split_once(',')
                .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)))
                .ok_or("'at' is not 'lat,lng'")?;
            Ok(json!({ "address": streets.reverse(project(lat, lng)) }))
        }),
        "/api/trips" => (|| {
            let from = geo::locate(streets, parameter("from")?)?;
            let to = geo::locate(streets, parameter("to")?)?;
            let walk = match parameter("walk") {
                Ok(meters) => meters.parse().map_err(|_| "'walk' is not a number")?,
                Err(_) => DEFAULT_WALK,
            };
            let trips: Vec<Value> = find_trips(routes, from.point(), to.point(), walk)
                .into_iter()
                .map(|(route, piece, trip)| {
                    let corner = |p: Option<&Point>| p.and_then(|&p| streets.reverse(p));
                    json!({
                        "route": route.card.code,
                        "title": route.card.title,
                        "sign": route.card.sign,
                        "walkToMeters": trip.walk_to.round(),
                        "rideMeters": trip.ride.round(),
                        "walkFromMeters": trip.walk_from.round(),
                        "estimatedMinutes": trip.minutes().round(),
                        "board": corner(piece.first()),
                        "alight": corner(piece.last()),
                        "directions": streets.legs(&piece),
                        "geometry": line_string(&piece),
                    })
                })
                .collect();
            let walking = walking_minutes(from.point(), to.point()).round();
            Ok(json!({ "from": from, "to": to, "walkingMinutes": walking, "trips": trips }))
        })(),
        _ => match path.strip_prefix("/api/routes/").and_then(|code| routes.iter().find(|r| r.card.code == code)) {
            Some(route) => Ok(json!({
                "card": route.card,
                "streets": route.lines.iter().flat_map(|l| streets.legs(l)).collect::<Vec<_>>(),
                "features": route.lines.iter().map(|l| feature(route, l)).collect::<Vec<_>>(),
            })),
            None => return (404, json!({ "error": "Not found" })),
        },
    };

    match body {
        Ok(value) => (200, value),
        Err(error) => (400, json!({ "error": error })),
    }
}

pub fn serve(routes: &[Route], streets: &Streets, port: u16) -> Result<(), String> {
    // Only this machine by default, a container has to listen on all its interfaces
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let server = Server::http((host.as_str(), port)).map_err(|e| format!("{host}:{port}: {e}"))?;
    println!("http://{host}:{port}");

    for request in server.incoming_requests() {
        let url = request.url().to_string();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let (status, kind, body) = if request.method() != &Method::Get {
            (405, "text/plain", "Only GET".to_string())
        } else {
            let (status, value) = answer(routes, streets, path, query);
            (status, "application/json", value.to_string())
        };
        let header = Header::from_bytes("Content-Type", kind).expect("valid header");
        // A browser that went away is not a reason to stop serving
        let _ = request.respond(Response::from_string(body).with_status_code(status).with_header(header));
    }
    Ok(())
}
