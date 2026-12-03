// Draws a numbered box around every element that has a data-anybot-id (the
// boxes are removed by calling again with false). Called as (function (on) {...})(on).
(function (on) {
  var old = document.getElementById('__anybot_boxes');
  if (old) old.remove();
  if (!on) return 0;
  var layer = document.createElement('div');
  layer.id = '__anybot_boxes';
  layer.style.cssText = 'position:absolute;left:0;top:0;width:0;height:0;z-index:2147483647;pointer-events:none';
  var n = 0;
  document.querySelectorAll('[data-anybot-id]').forEach(function (el) {
    var r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return;
    var box = document.createElement('div');
    box.style.cssText = 'position:absolute;border:2px solid #e11d48;box-sizing:border-box;left:' +
      (r.left + scrollX) + 'px;top:' + (r.top + scrollY) + 'px;width:' + r.width + 'px;height:' + r.height + 'px';
    var tag = document.createElement('span');
    tag.textContent = el.getAttribute('data-anybot-id');
    tag.style.cssText = 'position:absolute;left:0;top:0;background:#e11d48;color:#fff;font:bold 11px sans-serif;padding:0 3px';
    box.appendChild(tag);
    layer.appendChild(box);
    n++;
  });
  document.body.appendChild(layer);
  return n;
})
