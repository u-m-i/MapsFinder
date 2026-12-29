
### Why this stack?

Because I like Rust and I want to exercise it the most, and this is a good opportunity to do so. Even if it is a bit _dumb_.
Refer, for instance, to this lovely [answer](https://users.rust-lang.org/t/rust-in-data-science-issue/97169/2).

### Under the json Folder

*buses.json*: describe the properties of each bus and its route. state: dirty.
taken from: `https://www.datos.gov.co/resource/kcdt-jbvj.json`. also can be taken at: `https://www.datos.gov.co/api/odata/v4/kcdt-jbvj` comment: use `GET` without any Auth header to get the JSON.


*carrera-33.json*: buses that have this avenue included on its route. state: dirty.
taken from: `https://www.datos.gov.co/resource/kcdt-jbvj.json?$query=SELECT%0A%20%20%60codigo%60%2C%0A%20%20%60ruta%60%2C%0A%20%20%60terminal%60%2C%0A%20%20%60empresa%60%2C%0A%20%20%60cartel_de_ruta_ida%60%2C%0A%20%20%60recorrido%60%2C%0A%20%20%60capacidad_minima%60%2C%0A%20%20%60capacidad_maxima%60%2C%0A%20%20%60frecuencia_de_despacho_hora_pico%60%2C%0A%20%20%60hora_primer_despacho%60%2C%0A%20%20%60hora_ultimo_despacho%60%2C%0A%20%20%60long_km%60%2C%0A%20%20%60servicio%60%2C%0A%20%20%60clase%60%2C%0A%20%20%60cartel_de_ruta_regreso%60%2C%0A%20%20%60frecuencia_despacho_hora_valle%60%0AWHERE%0A%20%20%60terminal%60%20IS%20NOT%20NULL%0A%20%20AND%20caseless_contains(%60cartel_de_ruta_ida%60%2C%20%22CARRERA%2033%22)`


Every bus has:

``` JSON
  {
    "codigo": "",
    "ruta": "GALÁN MODELO ESTADIO",
    "terminal": "BARRIO GALÁN",
    "empresa": "COTRANDER",
    "cartel_de_ruta_ida": "",
    "recorrido": "",
    "capacidad_minima": "15",
    "capacidad_maxima": "19",
    "frecuencia_de_despacho_hora_pico": "7",
    "hora_primer_despacho": "05:00:00 a.m.",
    "hora_ultimo_despacho": "08:00:00 p.m.",
    "servicio": "BASICO",
    "clase": "BUS / BUSETA / MICROBUS",
    "frecuencia_despacho_hora_valle": "12"
  }
```

Observations

* `"hora_primer_despacho"` and `"hora_ultimo_despacho"` is not always present
* `"ruta"` have separated with a hyphen '-' a value within.

* Ibid. Sometimes is possible to see a '- -', meaning that a place was deleted or it was a mistake from who wrote them.
* Ibid.  meaning that they end exactly at where they started.

* It was human made (noticeably)

Where to query: `https://www.datos.gov.co/en/Transporte/8-RUTAS-TRANSPORTE-URBANO/kcdt-jbvj/explore/query`.
Documentation: `https://support.socrata.com/hc/en-us/articles/115005364207-Access-Data-Insights-Data-using-OData`.

Base encoded component: `SELECT%0A%20%20%60codigo%60%2C%0A%20%20%60ruta%60%2C%0A%20%20%60terminal%60%2C%0A%20%20%60empresa%60%2C%0A%20%20%60cartel_de_ruta_ida%60%2C%0A%20%20%60recorrido%60%2C%0A%20%20%60capacidad_minima%60%2C%0A%20%20%60capacidad_maxima%60%2C%0A%20%20%60frecuencia_de_despacho_hora_pico%60%2C%0A%20%20%60hora_primer_despacho%60%2C%0A%20%20%60hora_ultimo_despacho%60%2C%0A%20%20%60long_km%60%2C%0A%20%20%60servicio%60%2C%0A%20%20%60clase%60%2C%0A%20%20%60cartel_de_ruta_regreso%60%2C%0A%20%20%60frecuencia_despacho_hora_valle%60/page/filter`

### Enquiries

  * *Buses available hours*
 
  * *Buses routes card*

  * *Buses routes traverse*
### Running the finder

With Docker, from the root of the repository (needs `dumps/` filled, see below):

```sh
docker compose up -d --build    # web http://localhost:3000, API http://localhost:8080
docker compose down
```

`API_PORT` and `WEB_PORT` change those ports, from the shell or from a `.env` file (copy `.env.example`).

To open it from another device, publish it with a Cloudflare tunnel. It needs no account, and the address changes each time the tunnel starts:

```sh
docker compose -f compose.yaml -f compose.tunnel.yml up -d --build
docker compose -f compose.yaml -f compose.tunnel.yml logs tunnel | grep trycloudflare
docker compose -f compose.yaml -f compose.tunnel.yml rm -sf tunnel    # stop publishing
```

A new address may take several minutes to resolve ([cloudflared#1835](https://github.com/cloudflare/cloudflared/issues/1835)). Wait instead of restarting the tunnel, that asks for another address. Anyone with the address can use the page. "Use my location" needs HTTPS (the tunnel) or `localhost`.

Without Docker, from `api/`:

```sh
node scraper/getKML.js       # route maps   -> dumps/kml, dumps/db/routes.json
node scraper/getStreets.js   # OSM streets  -> dumps/db/streets.json
cargo run --release --bin finder -- "Carrera 27 # 36-14" "Centro Comercial Cacique"
cargo run --release --bin finder -- clean        # -> dumps/db/clean.json
cargo run --release --bin finder -- serve 8080   # API, endpoints in finder/server.rs
```

The web page (`web/`) uses that API, with `serve` running:

```sh
cd ../web && pnpm install && pnpm dev   # http://localhost:5173
```

It looks for the API in `API_PORT`, also read from `.env`, or in `API_URL` when it is at another address. `pnpm build` leaves static files in `web/dist`,
which need `/api` forwarded to the server.

* Street addresses are solved offline as the corner of two streets, the house plate is ignored. Add the town (`, Girón`) when it is not Bucaramanga.
* Named places are sent to Nominatim (OpenStreetMap), limited to one request per second.
