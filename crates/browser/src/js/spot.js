// What is at a point of the page (or, without one, what the keyboard goes to): what it is called, and for a
// field what it holds, unless it is a secret one. Run as the body of function (opts) with AB = common.js;
// opts = {x, y} or {}.
  var EDIT = /^(checkbox|radio|button|submit|reset|file|image|range|color|hidden)$/;
  var x = opts.x, y = opts.y, at = typeof x === 'number', doc = document, el = null, closed = false;
  for (var deep = 0; deep < 12; deep++) {
    var next = at ? doc.elementFromPoint(x, y) : doc.activeElement;
    if (!next || next === el) break;
    el = next;
    if (el.shadowRoot) { doc = el.shadowRoot; continue; }
    if (el.tagName === 'IFRAME' || el.tagName === 'FRAME') {
      var inner = null;
      try { inner = el.contentDocument; } catch (e) { inner = null; }
      if (!inner) { closed = true; break; }
      if (at) { var f = el.getBoundingClientRect(); x -= f.left + el.clientLeft; y -= f.top + el.clientTop; }
      doc = inner;
      continue;
    }
    break;
  }
  var place = AB.clean([document.title, location.host + location.pathname].filter(Boolean).join(' '), 160);
  if (closed) return { place: place, role: 'frame', name: AB.clean(el.title || el.name, 80), field: 'unknown' };
  if (!el || el === doc.body || el === doc.documentElement) return { place: place, role: '', name: '', field: 'none' };
  var from = el;
  if (at) {
    el = el.closest(AB.SEL + ',label') || el;
    if (el.tagName === 'LABEL' && el.control) el = el.control;
  }
  var tag = el.tagName.toLowerCase(), rich = el.isContentEditable;
  var field = rich || tag === 'textarea' || tag === 'select' || (tag === 'input' && !EDIT.test(el.type));
  var hint = [el.name, el.id, el.getAttribute('autocomplete'), el.placeholder].filter(Boolean).join(' ');
  var hidden = field && (AB.secret(el) || /one-time-code|password/i.test(el.getAttribute('autocomplete') || ''));
  // what is written in a rich text field is not its name
  var name = rich ? AB.clean(el.getAttribute('aria-label') || el.getAttribute('aria-placeholder') || el.title, 80) : AB.label(el);
  if (!name && !field) name = AB.clean(from.getAttribute('title') || (from.parentElement && from.parentElement.innerText), 60);
  var value = null;
  if (field && !hidden) {
    value = rich ? el.innerText : el.value;
    if (tag === 'select') value = (el.selectedOptions[0] || {}).text || '';
  }
  return {
    place: place, role: el.getAttribute('role') || (tag === 'a' ? 'link' : tag === 'input' && !field ? el.type : tag),
    name: name, hint: hint, field: !field ? 'none' : hidden ? 'secret' : 'open',
    value: value === null ? null : String(value).slice(0, 500)
  };
