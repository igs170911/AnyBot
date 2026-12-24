// Covers every field that holds a secret (password, card number, security
// or one-time code) with a black block, so a screenshot never shows it; calling with
// false takes the blocks away. Called as (function (on) {...})(on).
(function (on) {
  var old = document.getElementById('__anybot_mask');
  if (old) old.remove();
  if (!on) return 0;
  var layer = document.createElement('div');
  layer.id = '__anybot_mask';
  layer.style.cssText = 'position:absolute;left:0;top:0;width:0;height:0;z-index:2147483647;pointer-events:none';
  var n = 0;
  document.querySelectorAll('input').forEach(function (el) {
    if (!AB.secret(el)) return;
    var r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return;
    var box = document.createElement('div');
    box.style.cssText = 'position:absolute;background:#000;left:' + (r.left + scrollX) + 'px;top:' +
      (r.top + scrollY) + 'px;width:' + r.width + 'px;height:' + r.height + 'px';
    layer.appendChild(box);
    n++;
  });
  document.body.appendChild(layer);
  return n;
})
