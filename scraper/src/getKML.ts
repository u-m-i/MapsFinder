import fs from 'fs/promises'

/**
 * 
 * @param {String} mid - ID of the 'My Maps' entity
 * @returns {Promise<String>} KML document
 */
async function getKML(mid){

    const URI = `https://www.google.com/maps/d/kml?mid=${mid}&forcekml=1`

    const response = await fetch(URI, { signal: AbortSignal.timeout(30_000) })
    const body = await response.text()

    if (!response.ok || !body.includes('<kml'))
        throw new Error(`No KML for mid=${mid} (HTTP ${response.status})`)

    return body
}

/**
 * @param {String|URL} file - innerHTML of `div.vc_tta-panels-container` saved by `index.js`
 */
async function loadRawMap(file = new URL('../dumps/scrapped/30-8-2026/maps.xml', import.meta.url)){

    return fs.readFile(file, 'utf-8')
}

async function getAllmid(){

    // * Loads the map
    const rawMap = await loadRawMap()

    // Text of the <td> next to the one labeled `label`, without tags
    const cell = (panel, label) => {
        const match = panel.match(new RegExp(`<td[^>]*>(?:<[^>]*>|\\s|&nbsp;)*${label}(?:<[^>]*>|\\s|&nbsp;)*</td>\\s*<td[^>]*>([\\s\\S]*?)</td>`))
        return match ? match[1].replace(/<[^>]*>/g, '').replaceAll('&nbsp;', ' ').trim() : ''
    }

    // * analyze every mid and extract it
    return rawMap
        .split(/class="vc_tta-panel[ "]/)
        .slice(1)
        .map((panel) => ({
            mid: panel.match(/mid=([^&"]+)/)?.[1] ?? '',
            routeCode: cell(panel, 'C[ÓO]DIGO'),
            routeString: cell(panel, 'RECORRIDO'),
            routeTitel: panel.match(/vc_tta-title-text">([^<]*)/)?.[1].trim() ?? '',
        }))
}

const KML_DIR = new URL('../dumps/kml/', import.meta.url)

/** Downloads every map, one at a time, into `dumps/kml/<mid>.kml` and writes the index */
async function saveKML(){

    await fs.mkdir(KML_DIR, { recursive: true })

    const saved = []

    for (const route of await getAllmid()) {
        try {
            await fs.writeFile(new URL(`${route.mid}.kml`, KML_DIR), await getKML(route.mid))
            saved.push(route)
        } catch (error) {
            console.error(route.routeCode, route.routeTitel, error.message)
        }
    }

    await saveObject(saved)
}

/**
 * KML has lng/lat/alt
 * 
 * Joins each route with the lines of its map, as `[lng, lat]` pairs, in `dumps/db/routes.json`
 */
async function saveObject(routes){

    const db = []

    for (const route of routes) {
        const kml = await fs.readFile(new URL(`${route.mid}.kml`, KML_DIR), 'utf-8')

        const lines = [...kml.matchAll(/<LineString>[\s\S]*?<coordinates>([\s\S]*?)<\/coordinates>/g)]
            .map(([, block]) => block.trim().split(/\s+/).map((point) => point.split(',').slice(0, 2).map(Number)))

        db.push({ ...route, lines })
    }

    await fs.writeFile(new URL('../dumps/db/routes.json', import.meta.url), JSON.stringify(db))
    console.log(`${db.length} routes saved`)
}

await saveKML()
