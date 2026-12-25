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
  // a password, a card number or a one-time code, by what the page says about the field (INV-br-2)
  var CODED = /(^|[^a-z])(otp|totp|2fa|mfa|cvv2?|cvc2?|csc)([^a-z]|$)|card.?(num|no([^a-z]|$))|cc.?num|one.?time|pass.?code|(verif\w*|security|auth\w*|sms).?code/i;
  var CODED_ZH = /[驗验][證证][碼码]|[認认][證证][碼码]|[動动][態态][碼码]|安全[碼码]|卡[號号]|密[碼码]/;
  function secret(el) {
    if (el.tagName !== 'INPUT' || /^(checkbox|radio|button|submit|reset|file|image|range|color)$/.test(el.type)) return false;
    if (el.type === 'password' || /(^|\s)(cc-\S+|one-time-code|(current|new)-password)(\s|$)/i.test(el.getAttribute('autocomplete') || '')) return true;
    // a code asked for one letter per box
    if (el.maxLength === 1 && (el.form || document).querySelectorAll('input[maxlength="1"]').length >= 4) return true;
    // `smsCode` and `sms_code` read alike
    var named = [el.name, el.id].join(' ').replace(/([a-z])([A-Z])/g, '$1 $2').replace(/_/g, ' ');
    var said = [named, label(el), el.placeholder].join(' ');
    return CODED.test(said) || CODED_ZH.test(said);
  }
  return { SEL: SEL, clean: clean, visible: visible, label: label, secret: secret };
})()
