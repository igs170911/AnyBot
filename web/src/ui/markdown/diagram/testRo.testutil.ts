/** A ResizeObserver stand-in for jsdom that lets a test fire size changes. */
export const observers: { cb: () => void; el: Element }[] = [];

export class FakeResizeObserver {
  cb: () => void;
  constructor(cb: () => void) {
    this.cb = cb;
  }
  observe(el: Element) {
    observers.push({ cb: this.cb, el });
  }
  unobserve() {}
  disconnect() {
    for (let i = observers.length - 1; i >= 0; i--)
      if (observers[i]?.cb === this.cb) observers.splice(i, 1);
  }
}

export function fireResize() {
  for (const o of [...observers]) o.cb();
}
