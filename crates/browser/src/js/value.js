// What a field holds now (and whether it is a secret), or null when gone.
// Run as the body of function (opts) with AB = common.js; opts = {id}.
  var el = document.querySelector('[data-anybot-id="' + opts.id + '"]');
  if (!el || !el.isConnected) return null;
  var v = el.isContentEditable ? el.innerText : el.value;
  return { value: AB.clean(v, 300), secret: AB.secret(el), filled: !!v };
