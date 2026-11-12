// OAuth codes stay on this first-party page and go only to the authenticated server.
// A normal same-origin POST restores Strict cookies after Meta's cross-site return.
(() => {
  const authorize = document.getElementById('meta-authorize');
  if (authorize) {
    window.location.replace(authorize.href);
    return;
  }
  const form = document.getElementById('meta-return');
  if (!form) return;
  window.history.replaceState(null, '', window.location.pathname);
  HTMLFormElement.prototype.submit.call(form);
})();
