import { chromium } from "@playwright/test";
const b = await chromium.launch({ executablePath: "/usr/local/bin/google-chrome" });
const far = (await chromium.connectOverCDP("http://127.0.0.1:9333")).contexts()[0].pages()[0]; await far.reload();
const c = await b.newContext({ baseURL: "http://127.0.0.1:7700", viewport: { width: 1980, height: 1200 } });
await c.request.post("/api/auth/login", { data: { password: "e2e-password-123" } });
const p = await c.newPage(); await p.goto("/#/live/1/screen:1");
await p.waitForFunction(() => document.querySelector("video")?.videoWidth > 0, null, { timeout: 60000 }); await p.waitForTimeout(2000);
const box = await p.locator("video").boundingBox();
await p.mouse.move(box.x + 400, box.y + 500); await p.mouse.down(); await p.mouse.up(); await p.waitForTimeout(1500);
const watch = () => { window.got = []; addEventListener("mousemove", (e) => got.push([Date.now(), e.clientX, e.clientY]), true); };
await far.evaluate(watch); await p.evaluate(watch);
const t0 = Date.now();
for (let i = 0; i < 1200; i++) { const a = i / 40; await p.mouse.move(box.x + 800 + 500 * Math.cos(a), box.y + 500 + 250 * Math.sin(a * 1.3)); const w = t0 + (i + 1) * 16.7 - Date.now(); if (w > 0) await new Promise((r) => setTimeout(r, w)); }
await p.waitForTimeout(500);
const told = await p.evaluate(() => got); const got = await far.evaluate(() => window.got); const s = box.width / 1600;
const of = got.map(([t, x, y]) => { let best = 0; let d = 1e9; told.forEach(([u, a, z], i) => { if (u > t + 2 || u < t - 3000) return; const e = Math.hypot((a - box.x) / s - x, (z - box.y) / s - y); if (e < d) { d = e; best = i; } }); return [t, best]; });
const old = []; let k = 0;
for (let t = told[0][0] + 200; t < told.at(-1)[0]; t += 5) { while (k + 1 < of.length && of[k + 1][0] <= t) k++; old.push(t - told[of[k][1]][0]); }
old.sort((a, z) => a - z); const q = (f) => old[Math.floor(old.length * f)];
console.log(`moved ${told.length}, arrived ${got.length}; how old the far pointer is: p50 ${q(0.5)} p90 ${q(0.9)} p99 ${q(0.99)} ms`);
await b.close(); process.exit(0);
