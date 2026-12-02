// AnyBot service worker. The build (swPlugin.ts) fills in BUILD and PRECACHE.
// Sections: 1 settings, 2 install, 3 activate, 4 fetch, 5 messages, 6 push (#248).

// ---- 1. settings ----
const BUILD = "%BUILD%";
const PRECACHE = "%PRECACHE%";
const SHELL = "/index.html";
const CACHE = `anybot-${BUILD}`;

// ---- 2. install: keep the app shell; the new worker waits until the page asks ----
self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(CACHE).then((c) => c.addAll(PRECACHE)));
});

// ---- 3. activate: drop the caches of older builds ----
self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      for (const key of await caches.keys()) {
        if (key.startsWith("anybot-") && key !== CACHE)
          await caches.delete(key);
      }
      await self.clients.claim();
    })(),
  );
});

// ---- 4. fetch ----
// Never touched: anything that is not a same-origin GET, and /api/ (which
// carries the event stream). Pages go to the network first and fall back to
// the cached shell; built files (their names carry a hash) and font slices come from the cache;
// font slices are not in the precache list, they are kept the first time a page uses them.
async function pageRequest(request) {
  try {
    const res = await fetch(request);
    if (res.ok && new URL(request.url).pathname === "/") {
      const copy = res.clone();
      caches.open(CACHE).then((c) => c.put(SHELL, copy));
    }
    return res;
  } catch (err) {
    const cached = await caches.match(SHELL);
    if (cached) return cached;
    throw err;
  }
}

async function builtFile(request) {
  const cached = await caches.match(request);
  if (cached) return cached;
  const res = await fetch(request);
  if (res.ok) {
    const copy = res.clone();
    caches.open(CACHE).then((c) => c.put(request, copy));
  }
  return res;
}

self.addEventListener("fetch", (event) => {
  const { request } = event;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== self.location.origin) return;
  if (url.pathname.startsWith("/api/")) return;
  if (request.mode === "navigate") {
    event.respondWith(pageRequest(request));
  } else if (
    url.pathname.startsWith("/assets/") ||
    url.pathname.startsWith("/fonts/")
  ) {
    event.respondWith(builtFile(request));
  }
});

// ---- 5. messages from the page ----
self.addEventListener("message", (event) => {
  if (event.data?.type === "SKIP_WAITING") self.skipWaiting();
});

// ---- 6. push: #248 adds the "push" and "notificationclick" handlers here ----
