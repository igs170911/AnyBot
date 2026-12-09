/** The few parts of jsdom (a dev dependency of the tests) the kit's test uses: it ships no types of its own. */
declare module "jsdom" {
  export class JSDOM {
    constructor(
      html: string,
      options?: {
        runScripts?: "dangerously";
        beforeParse?: (win: Window & typeof globalThis) => void;
      },
    );
    window: Window & typeof globalThis;
  }
}
