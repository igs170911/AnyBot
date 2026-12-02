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

// ---- 6. push: show the notification, and open the right chat when it is clicked ----
self.addEventListener("push", (event) => {
  let data = {};
  try {
    data = event.data ? event.data.json() : {};
  } catch {
    data = { body: event.data ? event.data.text() : "" };
  }
  // An approval card (#113) says so in the browser's language; the rest of the body is the command.
  let body = data.body || "";
  if (data.kind === "approve") {
    const zh = (self.navigator.language || "").toLowerCase().startsWith("zh");
    body = `${zh ? "等你核准" : "Needs your approval"}: ${body}`;
  }
  // The same tag (one per Bot) makes a newer notification replace the older one.
  event.waitUntil(
    self.registration.showNotification(data.title || "AnyBot", {
      body,
      icon: "/icon-192.png",
      badge: "/icon-192.png",
      tag: data.tag || "anybot",
      // a new one with the same tag replaces the old but still makes the system sound
      renotify: true,
      silent: false,
      vibrate: [120, 60, 120],
      data: { url: data.url || "#/" },
    }),
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const hash = (event.notification.data && event.notification.data.url) || "#/";
  event.waitUntil(
    (async () => {
      const open = await self.clients.matchAll({
        type: "window",
        includeUncontrolled: true,
      });
      const mine = open.find(
        (c) => new URL(c.url).origin === self.location.origin,
      );
      if (mine) {
        // Same page, other hash: the app follows the hash without reloading.
        await mine.focus();
        try {
          await mine.navigate(`/${hash}`);
        } catch {
          mine.postMessage({ type: "GO", hash });
        }
        return;
      }
      await self.clients.openWindow(`/${hash}`);
    })(),
  );
});
