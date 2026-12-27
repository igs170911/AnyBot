// Walks the page once: text, tables and the elements a tool can act on.
// Every listed element gets a data-anybot-id that stays the same on later
// reads of the same page (new elements get the next free numbers).
// Run as the body of function (opts) with AB = common.js; opts = {maxText, maxEls, query, from}: `from` is where the
// text (a character) and the tables (a row) go on. Of more elements than fit, the ones in sight and the next
// ones down are listed, so scrolling brings the rest.
  var SEL = AB.SEL, clean = AB.clean, visible = AB.visible, label = AB.label, secret = AB.secret;
  var seen = window.__anybotIds || (window.__anybotIds = { next: 1 });
  var nodes = Array.prototype.slice.call(document.querySelectorAll(SEL)).filter(function (el) {
    return visible(el) && !el.closest('[aria-hidden=true]');
  });
  if (opts.query) {
    var want = String(opts.query).toLowerCase();
    nodes = nodes.filter(function (el) {
      var shown = secret(el) ? '' : String(el.value || '');
      return (label(el) + ' ' + shown).toLowerCase().indexOf(want) >= 0;
    });
  }
  var total = nodes.length;
  // in sight, then further down, then above from the nearest up (`near`); listed in the order of the page
  var place = function (el) {
    var r = el.getBoundingClientRect();
    return r.bottom <= 0 ? 2 : r.top >= window.innerHeight ? 1 : 0;
  };
  nodes = nodes.map(function (el, i) { return { el: el, i: i, at: place(el) }; })
    .sort(function (a, b) { return a.at - b.at || (a.at === 2 ? b.i - a.i : a.i - b.i); })
    .slice(0, opts.maxEls);
  nodes.forEach(function (n, near) { n.near = near; });
  nodes.sort(function (a, b) { return a.i - b.i; });
  var from = Math.max(0, opts.from || 0);
  var elements = [];
  nodes.forEach(function (n) {
    var el = n.el;
    var id = el.getAttribute('data-anybot-id');
    if (!id) {
      id = String(seen.next++);
      el.setAttribute('data-anybot-id', id);
    }
    var tag = el.tagName.toLowerCase();
    var e = { id: Number(id), tag: tag, label: label(el), near: n.near };
    var kind = el.type || el.getAttribute('role');
    if (kind) e.kind = kind;
    if (tag === 'input' || tag === 'textarea' || tag === 'select') {
      e.value = secret(el) ? '' : clean(el.value, 80);
      e.masked = secret(el) && !!el.value;
      if (el.type === 'checkbox' || el.type === 'radio') e.checked = el.checked;
    }
    if (tag === 'select') {
      e.options = Array.prototype.slice.call(el.options, 0, 30).map(function (o) { return clean(o.text, 40); });
    }
    if (tag === 'a') e.href = clean(el.getAttribute('href'), 100);
    if (el.disabled) e.disabled = true;
    elements.push(e);
  });
  var out = { url: location.href, title: document.title, elements: elements, more: Math.max(0, total - elements.length) };
  var text = (document.body && document.body.innerText) || '';
  text = text.replace(/\n{3,}/g, '\n\n').trim();
  var end = Math.min(text.length, from + opts.maxText);
  // an emoji is two of JavaScript's characters: never half of one
  if (end < text.length && /[\uD800-\uDBFF]/.test(text[end - 1])) end--;
  out.text = text.slice(from, end);
  out.total = text.length;
  out.next = from + out.text.length;
  out.cut = out.next < text.length;
  out.tables = Array.prototype.slice.call(document.querySelectorAll('table'), 0, 5).map(function (tb) {
    out.rows = Math.max(out.rows || 0, tb.rows.length);
    return Array.prototype.slice.call(tb.rows, from, from + 60).map(function (row) {
      return Array.prototype.slice.call(row.cells, 0, 20).map(function (c) { return clean(c.innerText, 80); });
    });
  });
  if (opts.query) {
    var q = String(opts.query).toLowerCase();
    out.found = text.split('\n').filter(function (l) { return l.toLowerCase().indexOf(q) >= 0; })
      .slice(0, 40).map(function (l) { return clean(l, 200); });
  }
  return out;