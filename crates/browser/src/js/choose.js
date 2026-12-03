// Picks an option of a select by its value or its text.
// Run as the body of function (opts) with AB = common.js; opts = {id, value}.
// Returns {ok, chosen} or {ok:false, options} or null when the element is gone.
  var el = document.querySelector('[data-anybot-id="' + opts.id + '"]');
  if (!el || !el.isConnected) return null;
  if (el.tagName !== 'SELECT') return { ok: false, options: [] };
  var want = String(opts.value).trim().toLowerCase();
  var list = Array.prototype.slice.call(el.options);
  var hit = list.filter(function (o) { return o.value.toLowerCase() === want || o.text.trim().toLowerCase() === want; })[0] ||
    list.filter(function (o) { return o.text.trim().toLowerCase().indexOf(want) >= 0; })[0];
  if (!hit) return { ok: false, options: list.slice(0, 30).map(function (o) { return AB.clean(o.text, 40); }) };
  el.value = hit.value;
  el.dispatchEvent(new Event('input', { bubbles: true }));
  el.dispatchEvent(new Event('change', { bubbles: true }));
  return { ok: true, chosen: AB.clean(hit.text, 60) };
