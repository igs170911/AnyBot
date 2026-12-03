// Helpers shared by the scripts that look at the page: which elements can be
// acted on, how to name them, and which fields hold secrets.
(function () {
  var SEL = [
    'a[href]', 'button', 'input:not([type=hidden])', 'select', 'textarea', 'summary',
    '[role=button]', '[role=link]', '[role=checkbox]', '[role=tab]', '[role=menuitem]',
    '[role=option]', '[role=switch]', '[onclick]', '[contenteditable=""]',
    '[contenteditable=true]', '[tabindex]:not([tabindex="-1"])'
  ].join(',');
  function clean(s, n) {
    s = String(s == null ? '' : s).replace(/\s+/g, ' ').trim();
    return s.length > n ? s.slice(0, n - 1) + '…' : s;
  }
  function visible(el) {
    if (el.type === 'file') return true;
    var r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return false;
    var st = getComputedStyle(el);
    return st.visibility !== 'hidden' && st.display !== 'none' && st.opacity !== '0';
  }
  function label(el) {
    var t = el.getAttribute('aria-label');
    if (t) return clean(t, 80);
    if (el.labels && el.labels.length) return clean(el.labels[0].innerText, 80);
    var tag = el.tagName.toLowerCase();
    if (tag === 'input' && /^(submit|button|reset)$/.test(el.type)) return clean(el.value, 80);
    if (tag === 'input' || tag === 'textarea' || tag === 'select') {
      return clean(el.placeholder || el.getAttribute('title') || el.name || el.id, 80);
    }
    var inner = clean(el.innerText || el.textContent, 80);
    if (inner) return inner;
    var img = el.querySelector && el.querySelector('img[alt]');
    return clean((img && img.alt) || el.getAttribute('title') || '', 80);
  }
  function secret(el) {
    if (el.tagName !== 'INPUT') return false;
    var ac = (el.getAttribute('autocomplete') || '').toLowerCase();
    var name = (el.name || '') + ' ' + (el.id || '');
    return el.type === 'password' || /^cc-/.test(ac) || /card.?(num|no)|cc.?num|cvv|cvc/i.test(name);
  }
  return { SEL: SEL, clean: clean, visible: visible, label: label, secret: secret };
})()
