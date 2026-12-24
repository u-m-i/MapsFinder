import type { PathLike } from "fs"

type Settings = {
    target: Target
    output: Buffer
    tempFolder: PathLike
}

type Target = {
    targetUrl: string
    queries: Record<string, string | []>
}
