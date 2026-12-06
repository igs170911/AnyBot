// What the system browsers (Safari, Firefox) do with the page by script alone: click, type, scroll.
// Run as the body of function (opts) with AB = common.js; opts = {op, id, value, clear, submit, direction}.
  if (opts.op === 'scroll') {
    var step = window.innerHeight * 0.8, root = document.documentElement;
    if (opts.direction === 'top') window.scrollTo(0, 0);
    else if (opts.direction === 'bottom') window.scrollTo(0, root.scrollHeight);
    else window.scrollBy(0, opts.direction === 'up' ? -step : step);
    return { y: Math.round(window.scrollY), max: Math.max(0, Math.round(root.scrollHeight - window.innerHeight)) };
  }
  var el = document.querySelector('[data-anybot-id="' + opts.id + '"]');
  if (!el || !el.isConnected) return { ok: false };
  if (opts.op === 'click') { el.click(); return { ok: true }; }
  el.focus();
  if (el.isContentEditable) {
    if (opts.clear) {
      document.execCommand('selectAll', false, null);
      document.execCommand('delete', false, null);
    }
    document.execCommand('insertText', false, opts.value);
  } else {
    var proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    var set = Object.getOwnPropertyDescriptor(proto, 'value').set;
    set.call(el, opts.clear ? opts.value : el.value + opts.value);
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }
  if (opts.submit) {
    if (el.form && el.form.requestSubmit) el.form.requestSubmit();
    else ['keydown', 'keypress', 'keyup'].forEach(function (t) {
      el.dispatchEvent(new KeyboardEvent(t, { key: 'Enter', code: 'Enter', keyCode: 13, bubbles: true }));
    });
  }
  var secret = AB.secret(el);
  return { ok: true, secret: secret, value: secret ? '' : AB.clean(el.isContentEditable ? el.innerText : el.value, 200) };
