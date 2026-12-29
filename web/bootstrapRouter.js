/** Client of the API in `api/finder/server.rs` */
async function get(path, parameters) {
    const query = parameters ? `?${new URLSearchParams(parameters)}` : ''
    const response = await fetch(`/api/${path}${query}`)
    // When the server is down the proxy answers without JSON
    const body = await response.json().catch(() => null)
    if (!response.ok || !body)
        throw new Error(body?.error ?? 'The API is not answering. Is `finder serve` running?')
    return body
}

export const getRoutes = () => get('routes')
export const getRoute = (code) => get(`routes/${encodeURIComponent(code)}`)
export const getNetwork = () => get('network')
/** `place` is "lat,lng", an address or a name. Answers { lat, lng, label } */
export const getPlace = (place) => get('geocode', { q: place })
export const getTrips = (from, to, walk) => get('trips', { from, to, walk })
