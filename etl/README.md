# ETL

How the data of the bus routes is obtained today, step by step, and what is not being checked yet.
This is the starting point of the pipeline: the steps below still live in `api/`, and nothing has been moved here besides `cleanse.ipynb`.

Counts were measured on 2026-12-23 over the files in `api/dumps`.

## Overview

```
datos.gov.co ──1──> fullDump.json ───────────────────────────────┐
                                                                 │
amb.gov.co ──2──> maps.xml ──3──> mid, code, title, recorrido    ├─7─> clean.json
                                   │                             │
Google My Maps ────────────────────4──> *.kml ──5──> routes.json ┤
                                                                 │
OpenStreetMap ──6──> streets.json ── (street check only) ────────┘
```

| # | Stage | Step | Run by | Output (in `api/dumps`) | Count |
|---|---|---|---|---|---|
| 1 | Extract | Official route records | by hand | `db/fullDump.json` | 71 rows, 51 codes |
| 2 | Extract | Page with the maps | `scraper/index.js` | `scrapped/<date>/maps.xml` | 45 panels |
| 3 | Extract | Map id and text of each panel | `scraper/getKML.js` | in memory | 45 routes |
| 4 | Extract | Drawing of each map | `scraper/getKML.js` | `kml/<mid>.kml` | 45 files |
| 5 | Transform | Coordinates of each drawing | `scraper/getKML.js` | `db/routes.json` | 45 lines, 35,610 points |
| 6 | Extract | Named streets | `scraper/getStreets.js` | `db/streets.json` | 8,697 segments |
| 7 | Transform | Join, and clean the `recorrido` | `finder clean` (Rust) | `db/clean.json` | 45 routes |

There is no separate Load step: the outputs are committed to git, and the API reads `fullDump.json`, `routes.json` and `streets.json` directly. `clean.json` is only a report, since the API cleans again in memory.

## Steps

Commands run from the root of the repository. Steps 3 to 7 overwrite their previous output.

### 1. Download the official records

```sh
curl -fsS 'https://www.datos.gov.co/resource/kcdt-jbvj.json' -o api/dumps/db/fullDump.json
```

No authentication needed. There is no script for this step. The fields are described in [`api/NOTES.md`](../api/NOTES.md).

### 2. Scrape the page with the maps

Opens `https://www.amb.gov.co/rutas-publico-colectivo-complementario/` with Puppeteer and saves the HTML inside `div.vc_tta-panels-container`, plus the ids of the panels in `scrap-targets.json`.

```sh
cd api/scraper && pnpm install && node index.js
```

> **Broken now.** It writes to `../json/<date>`, a folder that became `api/dumps/scrapped` when the repository was reorganized, so it fails on `mkdir`. The path has to be fixed before scraping again.

### 3. Extract the id and text of each panel

`getAllmid()` splits `maps.xml` by panel and takes from each one:

- `mid`: id of the Google map, from the URL of the iframe
- `routeCode`: cell next to `CÓDIGO`
- `routeString`: cell next to `RECORRIDO`
- `routeTitel`: title of the panel

The snapshot to read is hard-coded as `scrapped/30-8-2026/maps.xml`, so a new scrape is ignored until that path changes. The quirks of the markup are in the notes of [`api/NOTES.md`](../api/NOTES.md).

### 4. Download the drawing of each map

Requests `https://www.google.com/maps/d/kml?mid=<mid>&forcekml=1`, one map at a time, and rejects any answer without `<kml`.

### 5. Extract the coordinates

Reads each `<LineString>` as `[lng, lat]` pairs, drops the altitude, and joins them with the fields of step 3. The order of the points is the driving direction of the bus.

Steps 3, 4 and 5 are one command:

```sh
node api/scraper/getKML.js
```

### 6. Download the streets

Asks Overpass for every named `highway` in the area `6.96,-73.19` to `7.22,-73.03`. A second server is tried if the first one fails.

```sh
node api/scraper/getStreets.js
```

### 7. Join and clean

```sh
cd api && cargo run --release --bin finder -- clean
```

1. Joins `routes.json` with `fullDump.json` by code, ignoring spaces (`28 A` is `28A`). If a code is repeated, the first record is used.
2. Splits both versions of the `recorrido`, official and from the map page, by hyphens and parentheses.
3. Expands abbreviations, repairs 17 known typos, and removes empty and consecutive repeated stops.
4. Labels each stop: street, bridge, roundabout, turnaround, note or place.
5. Prints how many numbered streets exist in OpenStreetMap: 1,719 of 1,828 (94%).

The rules are in [`api/finder/clean.rs`](../api/finder/clean.rs).

## Known problems in the data

No step reports these today. They are the first candidates for automatic checks.

| Problem | Routes |
|---|---|
| Repeated rows in `fullDump.json`, all exact copies | 34 to 53 (20 rows) |
| Official record without a map, so absent from the result | 6, 12, 20, 29, 35, 38, 42, 46, 47 |
| Map without an official record, so company and schedule are empty | 54, 55, 56 |
| Official record without `recorrido` | 36 |
| `long_km` missing | 1, 48 |
| `long_km` is not a number (`74 KM-89 KM`) | 49 |
| Length of the drawing differs more than 15% from `long_km` | 3, 4, 7, 13, 17, 22, 23, 24, 32, 34, 36, 39, 40, 43, 44, 45 |
| The drawing does not end where it starts (1.5 km gap) | 17 |

The length difference does not say which side is wrong. The largest is route 13: 4.3 km drawn against 16.32 km official.

## Gaps in the process

- **Lost routes:** if a map fails in step 4, the error is printed, the route is left out of `routes.json`, and the command still ends successfully.
- **No history:** except for step 2, each run replaces the previous file. Nothing records when a file was downloaded or from which input it was made.
- **No checks between steps:** counts, required fields and coordinates are never compared with what is expected.
- **Unrecorded repairs:** step 7 does not say which typo rule changed which stop, so a bad repair cannot be traced back.
