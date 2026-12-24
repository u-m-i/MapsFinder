<script>
  import { onMount } from 'svelte'
  import { getNetwork, getRoute, getRoutes, getTrips } from './bootstrapRouter.js'
  import Map from './Map.svelte'
  import SearchBar from './SearchBar.svelte'

  // /?from=…&to=… runs that search, so a result can be shared
  const asked = new URLSearchParams(location.search)

  let from = $state(asked.get('from') ?? '')
  let to = $state(asked.get('to') ?? '')
  let walk = $state(Number(asked.get('walk')) || 500)

  let routes = $state.raw([])
  let selected = $state('')
  let found = $state.raw(null) // answer of /api/trips
  let trip = $state.raw(null) // the one of `found` being shown
  let route = $state.raw(null) // answer of /api/routes/{code}
  let network = $state.raw(null)
  let showNetwork = $state(false)
  let error = $state('')
  let busy = $state(false)

  let lines = $derived(trip?.geometry ?? (route && { type: 'FeatureCollection', features: route.features }))
  let points = $derived(found ? [found.from, found.to] : [])

  // Only the answer of the last request is used
  let latest = 0
  async function load(request, use) {
    const id = ++latest
    busy = true
    error = ''
    try {
      const body = await request()
      if (id === latest) use(body)
    } catch (failure) {
      if (id === latest) error = failure.message
    }
    if (id === latest) busy = false
  }

  function clear() {
    found = trip = route = null
  }

  function search() {
    clear()
    selected = ''
    history.replaceState(null, '', `?${new URLSearchParams({ from, to, walk })}`)
    load(() => getTrips(from, to, walk), (body) => {
      found = body
      trip = body.trips[0] ?? null
    })
  }

  function showRoute() {
    clear()
    if (selected) load(() => getRoute(selected), (body) => (route = body))
  }

  async function toggleNetwork() {
    if (showNetwork && !network) {
      try {
        network = await getNetwork()
      } catch (failure) {
        error = failure.message
        showNetwork = false
      }
    }
  }

  // First click sets the origin, the next one the destination
  function pick(place) {
    if (!from || to) {
      from = place
      to = ''
    } else {
      to = place
    }
  }

  onMount(() => {
    load(getRoutes, (body) => {
      routes = body
      if (from && to) search()
    })
  })
</script>

{#snippet directions(legs)}
  <ol>
    {#each legs as leg}
      <li>{leg.heading} on {leg.street} ({leg.meters} m)</li>
    {/each}
  </ol>
{/snippet}

<main>
  <aside>
    <SearchBar bind:from bind:to bind:walk {busy} onsearch={search} />

    <select bind:value={selected} onchange={showRoute}>
      <option value="">Show a whole route…</option>
      {#each routes as { code, title }}
        <option value={code}>{code} · {title}</option>
      {/each}
    </select>

    <label><input type="checkbox" bind:checked={showNetwork} onchange={toggleNetwork}> Show every line</label>

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if found}
      <p>From {found.from.label} to {found.to.label}</p>
      {#if !trip}
        <p>No direct route. Walk further or try places closer to a bus line.</p>
      {/if}
      {#if !trip || found.walkingMinutes < found.trips[0].estimatedMinutes}
        <p>Walking there is about {found.walkingMinutes} min.</p>
      {/if}
      {#each found.trips as other}
        <button class={['trip', other === trip && 'active']} onclick={() => (trip = other)}>
          {other.route} · ~{other.estimatedMinutes} min · {other.title}
        </button>
      {/each}
    {/if}

    {#if trip}
      <h3>Route {trip.route}: walk {trip.walkToMeters} m</h3>
      <p>Board at {trip.board}</p>
      {@render directions(trip.directions)}
      <p>Get off at {trip.alight}, then walk {trip.walkFromMeters} m</p>
    {/if}

    {#if route}
      <h3>{route.card.code} · {route.card.title}</h3>
      {#if route.card.company}<p>{route.card.company}</p>{/if}
      {#if route.card.sign}<p>Sign: {route.card.sign}</p>{/if}
      {#if route.card.firstDeparture}<p>Runs {route.card.firstDeparture} to {route.card.lastDeparture}</p>{/if}
      {#if route.card.minutesBetweenBusesPeak}
        <p>A bus every {route.card.minutesBetweenBusesPeak} min at peak hours</p>
      {/if}
      {@render directions(route.streets)}
    {/if}
  </aside>

  <Map {lines} network={showNetwork ? network : null} {points} onpick={pick} />
</main>

<style>
  :global(body) { margin: 0; font: 14px system-ui, sans-serif; }
  main { display: flex; height: 100vh; }
  aside { display: flex; flex-direction: column; gap: 8px; width: 360px; overflow-y: auto; padding: 12px; box-sizing: border-box; }
  aside > :global(*) { flex-shrink: 0; margin: 0; }
  select, .trip { padding: 8px; font: inherit; }
  .trip { text-align: left; cursor: pointer; }
  .active { border: 2px solid #c00; }
  .error { color: #c00; }
  ol { padding-left: 20px; }
  @media (max-width: 700px) {
    main { flex-direction: column; }
    aside { width: 100%; height: 50vh; }
  }
</style>
