<script>
  import L from 'leaflet'
  import 'leaflet/dist/leaflet.css'

  /**
   * lines: GeoJSON to highlight. network: GeoJSON drawn faintly behind.
   * points: [{ lat, lng, label }]. onpick receives "lat,lng" of a click
   */
  let { lines = null, network = null, points = [], onpick } = $props()

  let map = $state.raw(null)

  function create(node) {
    const created = L.map(node).setView([7.11391, -73.1198], 13)
    L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
      attribution: '© OpenStreetMap contributors',
    }).addTo(created)
    created.on('click', ({ latlng }) => onpick(`${latlng.lat.toFixed(5)},${latlng.lng.toFixed(5)}`))
    map = created
    return () => created.remove()
  }

  // Labels are set as text: route data is not trusted
  const text = (value) => Object.assign(document.createElement('span'), { textContent: value })

  $effect(() => {
    if (!map || !network) return
    const layer = L.geoJSON(network, { style: { color: '#4285f4', weight: 1.5, opacity: 0.5 } }).addTo(map)
    layer.bringToBack()
    return () => layer.remove()
  })

  $effect(() => {
    if (!map) return
    const layer = L.featureGroup().addTo(map)
    for (const point of points) {
      L.circleMarker([point.lat, point.lng]).bindTooltip(text(point.label)).addTo(layer)
    }
    if (lines) L.geoJSON(lines, { style: { color: '#c00', weight: 5 } }).addTo(layer)
    if (layer.getLayers().length) map.fitBounds(layer.getBounds(), { padding: [30, 30] })
    return () => layer.remove()
  })
</script>

<div {@attach create}></div>

<style>
  div { flex: 1; min-height: 0; }
</style>
