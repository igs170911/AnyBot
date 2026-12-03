// Finds the element an action means (by data-anybot-id, else by its visible
// text), scrolls it into view and reports where it is and what it is called.
// Run as the body of function (opts) with AB = common.js; opts = {id, text}.
  var el = opts.id ? document.querySelector('[data-anybot-id="' + opts.id + '"]') : null;
  if (!el && !opts.id && opts.text) {
    var want = String(opts.text).trim().toLowerCase();
    var all = Array.prototype.slice.call(document.querySelectorAll(AB.SEL)).filter(AB.visible);
    var name = function (e) { return AB.label(e).toLowerCase(); };
    el = all.filter(function (e) { return name(e) === want; })[0] ||
      all.filter(function (e) { return name(e).indexOf(want) >= 0; })[0] || null;
    if (el && !el.getAttribute('data-anybot-id')) {
      var seen = window.__anybotIds || (window.__anybotIds = { next: 1 });
      el.setAttribute('data-anybot-id', String(seen.next++));
    }
  }
  if (!el || !el.isConnected) return { found: false };
  el.scrollIntoView({ block: 'center', inline: 'center' });
  var r = el.getBoundingClientRect();
  var tag = el.tagName.toLowerCase();
  var editable = tag === 'textarea' || el.isContentEditable ||
    (tag === 'input' && !/^(checkbox|radio|button|submit|reset|file|image|range|color)$/.test(el.type));
  return {
    found: true, id: Number(el.getAttribute('data-anybot-id')),
    x: r.left + r.width / 2, y: r.top + r.height / 2,
    label: AB.label(el), tag: tag, kind: el.type || '', editable: editable,
    secret: AB.secret(el), disabled: !!el.disabled
  };
