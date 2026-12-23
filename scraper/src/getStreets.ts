import fs from 'fs/promises'

/**
 * Downloads the named streets of the metropolitan area from OpenStreetMap
 * (© OpenStreetMap contributors, ODbL) into `dumps/db/streets.json`
 */
const QUERY = '[out:json][timeout:90];way["highway"]["name"](6.96,-73.19,7.22,-73.03);out geom;'

// Public Overpass servers, tried in order
const SERVERS = [
    'https://overpass-api.de/api/interpreter',
    'https://overpass.private.coffee/api/interpreter',
]

async function download() {
    for (const server of SERVERS) {
        try {
            const response = await fetch(server, {
                method: 'POST',
                headers: { 'User-Agent': 'MapsFinder-prototype/0.1' },
                body: new URLSearchParams({ data: QUERY }),
                signal: AbortSignal.timeout(150_000),
            })
            if (response.ok) return await response.json()
            console.error(server, response.status)
        } catch (error) {
            console.error(server, error.message)
        }
    }
    throw new Error('No Overpass server answered')
}

const { elements } = await download()
const streets = elements.map((way) => ({
    name: way.tags.name,
    points: way.geometry.map(({ lat, lon }) => [lon, lat]),
}))

await fs.writeFile(new URL('../dumps/db/streets.json', import.meta.url), JSON.stringify(streets))
console.log(`${streets.length} street segments saved`)
