// What a step might send: the multi-line box with words in it (the focused one
// first), marked so the page can be read again after the step, the words, and
// every address on the page now. Run as the body of function (opts) with AB =
// common.js; opts = {}.
  function isBox(e) { return !!e && (e.tagName === 'TEXTAREA' || e.isContentEditable); }
  function words(e) { return e.isContentEditable ? e.innerText : e.value; }
  var focused = document.activeElement;
  var box = isBox(focused) && words(focused).trim() ? focused : null;
  if (!box) {
    var all = Array.prototype.slice.call(document.querySelectorAll('textarea,[contenteditable=""],[contenteditable=true]'));
    box = all.filter(function (e) { return AB.visible(e) && words(e).trim(); })[0] || null;
  }
  Array.prototype.forEach.call(document.querySelectorAll('[data-anybot-out]'), function (e) {
    e.removeAttribute('data-anybot-out');
  });
  if (box) box.setAttribute('data-anybot-out', '1');
  var links = Array.prototype.map.call(document.querySelectorAll('a[href]'), function (a) { return a.href; });
  return {
    focusedBox: isBox(focused),
    hasText: !!box,
    text: box ? words(box).trim() : '',
    links: links
  };
