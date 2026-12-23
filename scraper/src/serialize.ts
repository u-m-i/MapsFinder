import type { PathLike } from "fs"

export interface SerializationStrategy {
    outputFolder: PathLike
}

type OutputFile = {
    name: string
    extension: string
}


function saveToTemp() {}

function outputRaw() {}

