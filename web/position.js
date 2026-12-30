const PROBLEMS = {
    1: 'Location permission denied. Allow it in the settings of the browser.',
    2: 'The device could not find its location.',
    3: 'Finding the location took too long, try again.',
    4: 'Device does not have enough precision'
}

/** Coordinates of the device. The browser asks the user for permission */
export function getPosition() {
    if (!window.isSecureContext || !navigator.geolocation)
        return Promise.reject(new Error('The browser only shares the location over HTTPS or on localhost.'))

    console.log("Prompted to position")

    return new Promise((resolve, reject) => {

        navigator.geolocation.getCurrentPosition(
            (position) => {

                const { coords, accuracy } = position;

                console.debug(accuracy);
                
                resolve(coords)
            },
            ({ code, message }) => reject(new Error(PROBLEMS[code] ?? message)),
            { enableHighAccuracy: true, timeout: 15_000, maximumAge: 30_000 },
        )
    })
}
