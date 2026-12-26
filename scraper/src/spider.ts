import type { PathLike } from "fs"
import type { Page } from "puppeteer"

import puppeteer from "puppeteer"

type Settings = {
    target: Target
    output: Buffer
    tempFolder: PathLike
}

type Target = {
    targetUrl: URL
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

    console.assert(result.length > 0)

    return callback(result);
  }

}

async function exampleUsage() {

  // —  Initial setup

  const browser = await puppeteer.launch({ headless: true });
  const page = await browser.newPage();

  const spider = new Spider(
    {
      targetUrl: new URL(`https://www.amb.gov.co/rutas-publico-colectivo-complementario/`),
      queries: {"mapsContainer": "div.vc_tta-panels-container"}
    },
    page
  );

  // — Main loop

  spider.run<Boolean>("mapsContainer", (result: string) => {
    return result.length > 0
  })
}

export { Spider }