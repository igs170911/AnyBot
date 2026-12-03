// Finds the field a saved secret goes into, by what the page says about it:
// the autocomplete hint first, then the input type, then its name, label and
// placeholder. No script of the model's is involved. Run as the body of
// function (opts) with AB = common.js; opts = {field}. Gives the field the
// next free number and returns {found, id}.
  var RULES = {
    username: { ac: ['username', 'email'], type: ['email'], re: /user|login|e-?mail|account|帳號|帳戶|信箱|手機|mobile/i },
    password: { ac: ['current-password', 'new-password'], type: ['password'], re: /pass|密碼/i },
    otp: { ac: ['one-time-code'], type: [], re: /otp|one.?time|2fa|token|verif|auth.*code|驗證|認證/i },
    number: { ac: ['cc-number'], type: [], re: /card.?(num|no)|cc.?num|卡號/i },
    expiry: { ac: ['cc-exp', 'cc-exp-month', 'cc-exp-year'], type: [], re: /exp|有效/i },
    cvv: { ac: ['cc-csc'], type: [], re: /cvv|cvc|csc|security|安全碼/i },
    holder: { ac: ['cc-name'], type: [], re: /holder|card.?name|持卡/i },
    name: { ac: ['name', 'given-name'], type: [], re: /name|姓名/i },
    phone: { ac: ['tel'], type: ['tel'], re: /phone|tel|mobile|電話|手機/i },
    email: { ac: ['email'], type: ['email'], re: /e-?mail|信箱/i },
    address: { ac: ['street-address', 'address-line1'], type: [], re: /addr|地址/i }
  };
  var rule = RULES[opts.field];
  if (!rule) return { found: false };
  var inputs = Array.prototype.slice.call(document.querySelectorAll('input:not([type=hidden]), textarea'))
    .filter(function (e) { return AB.visible(e) && !e.disabled && !e.readOnly &&
      !/^(checkbox|radio|button|submit|reset|file|image|range|color)$/.test(e.type); });
  var best = null, bestScore = 0;
  inputs.forEach(function (el) {
    var ac = (el.getAttribute('autocomplete') || '').toLowerCase().split(/\s+/);
    var score = 0;
    if (rule.ac.some(function (a) { return ac.indexOf(a) >= 0; })) score += 100;
    if (rule.type.indexOf(el.type) >= 0) score += 60;
    var text = [el.name, el.id, AB.label(el), el.placeholder].join(' ');
    if (rule.re.test(text)) score += 30;
    // a username that is not a password field and sits before one is the login's
    if (opts.field === 'username' && el.type === 'password') score = 0;
    if (opts.field !== 'password' && opts.field !== 'otp' && el.type === 'password') score = 0;
    if (opts.field === 'otp' && el.type === 'password') score = 0;
    if (score > bestScore) { best = el; bestScore = score; }
  });
  if (!best) return { found: false };
  if (!best.getAttribute('data-anybot-id')) {
    var seen = window.__anybotIds || (window.__anybotIds = { next: 1 });
    best.setAttribute('data-anybot-id', String(seen.next++));
  }
  return { found: true, id: Number(best.getAttribute('data-anybot-id')) };
