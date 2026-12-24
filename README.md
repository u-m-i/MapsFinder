# Maps Finder

The problem is next: Given two coordinates, an origin an destine, _within a valid search area_, what is the best buse route you can take?

## Goals

1. Acquire all the possible data (Currently at)
2. Query information about each traverse
  2.1 Use the information + Google Maps Geocoding

## 1. Clean the primary data (Data mining)

### Buses' routes data

#### Essential Sources

**Updated information**: `https://www.datos.gov.co/Transporte/8-RUTAS-TRANSPORTE-URBANO/kcdt-jbvj/about_data`
  Summary about each route divided in a matrix

**Main Source for Dataviz and Application**: `https://www.amb.gov.co/rutas-publico-colectivo-complementario/#1690929061667-426b45df-5f88`
  The application provided by the local goverment for the buses' routes

**Rapid Queries**: `https://www.datos.gov.co/en/Transporte/8-RUTAS-TRANSPORTE-URBANO/kcdt-jbvj/explore/query`
  Already a filter we can use with the endpoint (On SoQL): `SELECT%0A%20%20%60codigo%60%2C%0A%20%20%60ruta%60%2C%0A%20%20%60terminal%60%2C%0A%20%20%60empresa%60%2C%0A%20%20%60cartel_de_ruta_ida%60%2C%0A%20%20%60recorrido%60%2C%0A%20%20%60capacidad_minima%60%2C%0A%20%20%60capacidad_maxima%60%2C%0A%20%20%60frecuencia_de_despacho_hora_pico%60%2C%0A%20%20%60hora_primer_despacho%60%2C%0A%20%20%60hora_ultimo_despacho%60%2C%0A%20%20%60long_km%60%2C%0A%20%20%60servicio%60%2C%0A%20%20%60clase%60%2C%0A%20%20%60cartel_de_ruta_regreso%60%2C%0A%20%20%60frecuencia_despacho_hora_valle%60/page/filter`

> To see more about Socrates we can use the documentation: `https://dev.socrata.com/consumers/getting-started.html`

All retreived data and scripts is being saved under `/api` and `NOTES.md` is there to find any clarification.

#### Buses routes description patterns

Properties that are key to build a data structure that can help.

* They are circular, meaning that they end exactly at where they started.
* Each street or avenue is separated with a hyphen '-'
* Sometimes is possible to see a '- -', meaning that a place was deleted or it was a mistake from who wrote them.

* The values were human made (noticeably) so they may contain typos, therefore a totally damage piece in the information.


#### Scrapy the buses routes

_target_:`https://www.amb.gov.co/rutas-publico-colectivo-complementario/`,

It allows to see the route drew on the map, with this as guide is possible to contrast the result of the search algorithm and the 'official route'

Every map has an iframe like this:

``` HTML
<iframe loading="lazy" src="https://www.google.com/maps/d/u/1/embed?mid=11vUH9m9HZ6fknyUKUoz11QaS_BvaRRo&amp;ehbc=2E312F" width="800" height="480"><span data-mce-type="bookmark" style="display: inline-block; width: 0px; overflow: hidden; line-height: 0;" class="mce_SELRES_start">﻿</span></iframe>
```

Every map is under the `<div class="wpb_text_column wpb_content_element">` node parent, but the parent of the 'component', is `<div class="vc_tta-panel vc_active>"` and at the same all the map parents have a container `<div class="vc_tta-panels-container">`.

If the `id` attribute of the  `<div class="vc_tta-panel vc_active>"` complains to uniqueness, so if saved, then it is possible to store and later use them for repeteaded enquires.

#### ETL

**Our** Base plan this time will have as schema:

*Extract*: from the available sources, by a method, e.g, by processing routes that share a property.

*Transform*: clean the data into a _well-formed_ structure for another stage of development.

*Load*: save on massive storage, on GitHub or S3 instances.


#### Executing the ETL


- Extract textual routes and maps from sources and store them somewhere near. (folder `json/db`)
  * All the buses data is holded into `fullDump.json`

- Scrap the Google Maps' drawing URI and process them to extract the coordinates

- With all the routes stored in an available `json` process them:
  - Using known patterns
  - Outputting routes to an arbitrary structure

- With all the Google Maps drawings
 - Using the coordinates of the drawing
 - Storing those coordinates with the previous transformed route
 - 



## 2. Query information about each route

### 2.1 Use the information + Google Maps

#### Encoding and Decoding Routes

> Given a coordinate, _within a valid search area_, what is the best buse route you can take?

If the input are coordinates, it is better to use symbolic location or exact coordinates?

Proximity is better computed by numbers, _but_ searching, can be easier with symbols.
So the algorithm can first filter by proximity and then filter by sequence.
The best sequence wins and the leader board goes up to n routes.

**Let's use the Geocoding API of Google**

Geocoding overview: `https://developers.google.com/maps/documentation/geocoding/overview`

Starting with Geocoding: `https://developers.google.com/maps/documentation/geocoding/guides-v3/requests-geocoding`

Convert the directions of each `bus.ruta` into a collection of latitude longtiude coordinates.

`https://developers.google.com/maps/documentation/geocoding?hl=es-419`

This is the structure we aim to use as our map of the bus' route:

```JSON

{
  "recorrido": "BUENAVISTA - VIA PAMPLONA BUCARAMANGA - MORRORICO - CARRERA 50 – ALBANIA - ALVAREZ - CALLE 34 - CARRERA 33 - VIADUCTO LA FLORA - CC CACIQUE - DIAMANTE - CARRERA 24 - AVENIDA 89 -ISAN LUIS) - CARRERA 19 - PUENTE FONTANA - CARRERA 22ª - CALLE 100 - CALLE 103 - CARRERA 23 - CALLE 111 - CARRERA 21B - CALLE 117 (COMULTRANSAN) - BARRIO CRISTAL BAJO - RETORNA - CALLE 117 - CARRERA 22 – CALLE 100 - DIAGONAL 20 - CALLE 99 - PUENTE DE FONTANA - CARRERA 19 -CALLE 89 – CARRERA 24 - INTERCAMBIADOR GARCÍA CADENA - CARRERA 29 - CALLE 93 - PUENTE LA PEDREGOSA - CENTRO COMERCIAL CACIQUE - PUENTE LA FLORA - CARRERA 33 - CARRERA 33 A MEGAMALL - PARQUE DEL AGUA - MORRORICO - BUENAVISTA"
}

```

First split the string by '-', and produce:

```Rust
[""]
```

Clean the values with further more filters, mapping unvalid symbols to valid symbols


The final output:

```Rust
[""]
```

Using the routes and what every symbol represents:

```json
{
  "Calle" : "Cl.",
  "Carrera": "Cra.",
  "Union": "&",
}
```
Places and their usual usage:

```json
{
  "placesPrefixes": [
    "puente",
    "centro comercial",
    "cc",
    "viaducto",
    "barrio",
    "parque",
  ],
  "streetTypes": [
    "via",
    "carrera",
    "calle",
  ]
}
```

This format will give valid outputs:

```bash
curl -H 'X-Goog-Api-Key: <API-KEY>' \
'https://geocode.googleapis.com/v4/geocode/address/Cl.+32+%26+Cra.+47,+Bucaramanga,+Santander'
```

will give us a very looong JSON, but we need that `"granularity"` gets equals to `"GEOMETRIC_CENTRE"`

### How to contrast vectors with vectors

Various points to bear in mind:

* How will the input of the user be?
  - A location from a phone?
  - A direction?

* How will the algorithm compute these vectors?

### Cool Features

#### Auto Complete

* Search API for using the `autoComplete`

Create the `autoComplete` instance: `https://developers.google.com/maps/documentation/javascript/reference/places-widget#PlaceAutocompleteElement`

Use the next object to configure the instance:

``` JavaScript
  const options = {
    includedRegionCodes: ["co"],
    locationBias: location,
  };
```

We use `LatLng`(`https://developers.google.com/maps/documentation/javascript/reference/coordinates#LatLng`) to configure the `AutocompleteElement.locationBias`.

Is possible to use the `Circle` (`https://developers.google.com/maps/documentation/javascript/reference/polygon?hl=es-419#CircleOptions`)

### Google Pricing

New Places API : `https://developers.google.com/maps/billing-and-pricing/pricing#places-pricing`

### Notes on Tutorials & Sources

* [Geocoding overview](https://developers.google.com/maps/documentation/geocoding/overview)

* [Embed and customize maps](https://smultron.software/blog/embed-and-customize-google-maps)

  > The easiest way (but also the one that gives you the least amount of control) is to embed the map view via an iframe directly from Google Maps.

  > So if you need to embed a map with multiple markers, information on the coverage of a selected service, or enrich it with interactions or data that are not publicly available, it is worth turning to a specialist with such a task.

  > For sites with higher traffic, you will have to pay for each additional 1,000 requests. Fees vary, depending on the API used and the total number of requests. As an example, the cost of Maps Javascript API, after exceeding 28,500 requests, is $7 for each additional 1,000 requests (above 100,000 requests, the cost per 1,000 requests decreases)


Quirks of the scraped markup (`maps.xml`) found while extracting every `mid` in `scraper/getKML.js`:

* Only the first panel has `class="vc_tta-panel vc_active"`, the rest are just `class="vc_tta-panel"`, so split by `class="vc_tta-panel[ "]`, not by `"vc_tta-panel "`.
* In route 56 the `RECORRIDO` label is wrapped in `<p>` tags and preceded by empty `<p>&nbsp;</p>` lines, so the label cell must allow tags and `&nbsp;` around the text.
* Route codes are not always numbers (e.g. `28 A`), keep `routeCode` as a string.
