// What the page shows after a send: are the words still in the marked box, can
// they be read elsewhere on the page, and which new link sits around them.
// Run as the body of function (opts) with AB = common.js; opts = {excerpt, links}.
  function words(e) { return e.isContentEditable ? e.innerText : e.value; }
  function norm(s) { return String(s || '').replace(/\s+/g, ' ').trim(); }
  function inBox(n) {
    for (var e = n.parentElement; e; e = e.parentElement) {
      if (e.tagName === 'TEXTAREA' || e.isContentEditable) return true;
    }
    return false;
  }
  var want = norm(opts.excerpt);
  var box = document.querySelector('[data-anybot-out]');
  var left = !!box && box.isConnected && norm(words(box)).indexOf(want) >= 0;
  var seen = false, link = '';
  var walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  var known = {};
  (opts.links || []).forEach(function (u) { known[u] = true; });
  for (var n = walker.nextNode(); n && !seen; n = walker.nextNode()) {
    if (inBox(n) || norm(n.nodeValue).indexOf(want) < 0) continue;
    seen = true;
    var up = n.parentElement;
    for (var i = 0; up && i < 6 && !link; i++, up = up.parentElement) {
      var fresh = Array.prototype.filter.call(up.querySelectorAll('a[href]'), function (a) {
        return !known[a.href];
      })[0];
      if (fresh) link = fresh.href;
    }
  }
  return { left: left, seen: seen, link: link };
