(() => {
  const editable = (node) => node instanceof Element && !!node.closest('input,textarea,[contenteditable="true"]');
  document.documentElement.lang = 'pt-BR';
  document.addEventListener('contextmenu', event => event.preventDefault());
  for (const type of ['copy', 'cut', 'selectstart']) {
    document.addEventListener(type, event => { if (!editable(event.target)) event.preventDefault(); });
  }
})();
