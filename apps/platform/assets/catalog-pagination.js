async function observeCatalog(id, bridge) {
  if (typeof IntersectionObserver === 'undefined') {
    bridge.send('manual');
    return;
  }
  // A Rust effect assigns the ID; wait for that DOM update before observing it.
  let target = document.getElementById(id);
  for (let attempt = 0; !target && attempt < 10; attempt++) {
    await new Promise(resolve => requestAnimationFrame(resolve));
    target = document.getElementById(id);
  }
  if (!target) {
    bridge.send('manual');
    return;
  }
  let pending = false;
  const observer = new IntersectionObserver(entries => {
    if (!pending && entries.some(entry => entry.isIntersecting)) {
      pending = true;
      bridge.send('next');
    }
  }, { rootMargin: '240px 0px' });
  let removed;
  const detached = new Promise(resolve => { removed = resolve; });
  const removal = new MutationObserver(() => {
    if (!target.isConnected) removed(false);
  });
  removal.observe(document.body, { childList: true, subtree: true });
  observer.observe(target);
  try {
    while (await Promise.race([bridge.recv(), detached])) {
      if (!target.isConnected) break;
      pending = false;
      observer.unobserve(target);
      await new Promise(resolve => requestAnimationFrame(resolve));
      if (!target.isConnected) break;
      observer.observe(target);
    }
  } finally {
    observer.disconnect();
    removal.disconnect();
  }
}
