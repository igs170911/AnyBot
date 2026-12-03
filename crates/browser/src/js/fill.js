// Puts a field into the state a typing action needs: focused and, unless
// told otherwise, empty. Run as the body of function (opts) with AB = common.js;
// opts = {id, clear}. Returns false when the element is gone.
  var el = document.querySelector('[data-anybot-id="' + opts.id + '"]');
  if (!el || !el.isConnected) return false;
  el.focus();
  if (opts.clear) {
    if (el.isContentEditable) {
      document.execCommand('selectAll', false, null);
      document.execCommand('delete', false, null);
    } else {
      var proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(proto, 'value').set.call(el, '');
      el.dispatchEvent(new Event('input', { bubbles: true }));
    }
  }
  return true;
