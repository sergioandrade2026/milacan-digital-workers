async function bindCatalogCategories(id, categories, bridge) {
  let target = document.getElementById(id);
  for (let attempt = 0; !target && attempt < 10; attempt++) {
    await new Promise(resolve => requestAnimationFrame(resolve));
    target = document.getElementById(id);
  }
  if (!target) return;

  const slug = value => value.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
    .replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
  const resolve = hash => {
    let value;
    try { value = decodeURIComponent(hash.slice(1)); } catch { return ''; }
    const key = value.slice(4);
    const normalized = slug(key);
    let matches = categories.filter(category => category.id === key || slug(category.name) === normalized);
    // Existing templates may say "Plataformas" while the category is "Plataforma".
    // Exact names/IDs always win; only use an unambiguous trailing-s variation.
    if (matches.length === 0) {
      matches = categories.filter(category => {
        const name = slug(category.name);
        return name + 's' === normalized || normalized + 's' === name;
      });
    }
    return matches.length === 1 ? matches[0].id : '';
  };
  const clears = new Set(['', '#catalog-grid', '#catalogo']);
  const links = [...document.querySelectorAll('a[href]')].filter(link => {
    const href = link.getAttribute('href');
    return href.startsWith('#cat-') || clears.has(href);
  });
  const originals = new Map(links.map(link => [link, { className: link.className, current: link.getAttribute('aria-current') }]));
  // Reuse the template's own selected/unselected classes in tab groups.
  const groups = links.filter(link => clears.has(link.getAttribute('href'))).map(all => {
    const members = links.filter(link => link.parentElement === all.parentElement);
    const category = members.find(link => link.getAttribute('href').startsWith('#cat-'));
    if (!category) return null;
    const active = new Set(all.className.split(/\s+/).filter(Boolean));
    const inactive = new Set(category.className.split(/\s+/).filter(Boolean));
    return { all, members, inactive: category.className, add: [...active].filter(c => !inactive.has(c)), remove: [...inactive].filter(c => !active.has(c)) };
  }).filter(Boolean);
  let previous = Symbol('initial');
  const update = () => {
    const hash = window.location.hash;
    if (!hash.startsWith('#cat-') && !clears.has(hash)) return;
    const selected = clears.has(hash) ? null : resolve(hash);
    for (const link of links) {
      const href = link.getAttribute('href');
      const active = selected === null ? clears.has(href) : selected !== '' && href.startsWith('#cat-') && resolve(href) === selected;
      if (active) link.setAttribute('aria-current', 'true');
      else link.removeAttribute('aria-current');
    }
    for (const group of groups) {
      for (const link of group.members) {
        link.className = link === group.all ? group.inactive : originals.get(link).className;
        if (link.getAttribute('aria-current') === 'true') {
          link.classList.remove(...group.remove);
          link.classList.add(...group.add);
        }
      }
    }
    if (selected !== previous) { previous = selected; bridge.send(selected); }
  };
  let detached;
  const removed = new Promise(resolve => { detached = resolve; });
  const removal = new MutationObserver(() => { if (!target.isConnected) detached(); });
  removal.observe(document.body, { childList: true, subtree: true });
  window.addEventListener('hashchange', update);
  window.addEventListener('popstate', update);
  try { update(); await removed; }
  finally {
    window.removeEventListener('hashchange', update);
    window.removeEventListener('popstate', update);
    removal.disconnect();
    for (const [link, original] of originals) {
      link.className = original.className;
      if (original.current === null) link.removeAttribute('aria-current');
      else link.setAttribute('aria-current', original.current);
    }
  }
}
