import type { PathLike } from "fs"
import type { Page } from "puppeteer"

type Settings = {
    target: Target
    output: Buffer
    tempFolder: PathLike
}

type Target = {
    targetUrl: string
    queries: Record<string, string>
}


class Spider {

  target: Target

  private readonly page: Page 

  constructor(target: Target, page: Page ) {
    this.page = page
    this.target = target
  }

  async run<T>(queryName: string,  callback: (result: string) => T): Promise<T>{

    const query = this.target.queries[queryName] // Page could change

    console.assert(query)

    if(!query)
      throw Error("")

    const result = await this.page.$eval(query, (node) => node.innerHTML ); // Page could change

    return callback(result);
  }
}

export { Spider }