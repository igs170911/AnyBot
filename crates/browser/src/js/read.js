// Walks the page once: text, tables and the elements a tool can act on.
// Every listed element gets a data-anybot-id that stays the same on later
// reads of the same page (new elements get the next free numbers).
// Run as the body of function (opts) with AB = common.js; opts = {maxText, maxEls, query}.
  var SEL = AB.SEL, clean = AB.clean, visible = AB.visible, label = AB.label, secret = AB.secret;
  var seen = window.__anybotIds || (window.__anybotIds = { next: 1 });
  var nodes = Array.prototype.slice.call(document.querySelectorAll(SEL)).filter(function (el) {
    return visible(el) && !el.closest('[aria-hidden=true]');
  });
  var elements = [];
  nodes.slice(0, opts.maxEls).forEach(function (el) {
    var id = el.getAttribute('data-anybot-id');
    if (!id) {
      id = String(seen.next++);
      el.setAttribute('data-anybot-id', id);
    }
    var tag = el.tagName.toLowerCase();
    var e = { id: Number(id), tag: tag, label: label(el) };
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
  var out = { url: location.href, title: document.title, elements: elements, more: Math.max(0, nodes.length - elements.length) };
  var text = (document.body && document.body.innerText) || '';
  text = text.replace(/\n{3,}/g, '\n\n').trim();
  out.text = text.slice(0, opts.maxText);
  out.cut = text.length > opts.maxText;
  out.tables = Array.prototype.slice.call(document.querySelectorAll('table'), 0, 5).map(function (tb) {
    return Array.prototype.slice.call(tb.rows, 0, 60).map(function (row) {
      return Array.prototype.slice.call(row.cells, 0, 20).map(function (c) { return clean(c.innerText, 80); });
    });
  });
  if (opts.query) {
    var q = String(opts.query).toLowerCase();
    out.found = text.split('\n').filter(function (l) { return l.toLowerCase().indexOf(q) >= 0; })
      .slice(0, 40).map(function (l) { return clean(l, 200); });
    out.elements = elements.filter(function (e) {
      return (e.label + ' ' + (e.value || '')).toLowerCase().indexOf(q) >= 0;
    });
  }
  return out;