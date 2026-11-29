const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
const source = fs.readFileSync(path.join(__dirname, '../../assets/catalog-categories.js'), 'utf8');

function fixture(hash, categories = [{ id: 'chairs', name: 'Cadeiras' }, { id: 'steel', name: 'Móveis em Aço' }]) {
  const state = { sent: [], target: { isConnected: true }, listeners: new Map() };
  const parent = {};
  const link = (href, className) => {
    const attrs = new Map([['href', href]]);
    const result = { parentElement: parent, className,
      getAttribute: name => attrs.has(name) ? attrs.get(name) : null,
      setAttribute: (name, value) => attrs.set(name, value),
      removeAttribute: name => attrs.delete(name),
    };
    result.classList = {
      add(...names) { result.className = [...new Set([...result.className.split(/\s+/), ...names])].join(' '); },
      remove(...names) { result.className = result.className.split(/\s+/).filter(name => !names.includes(name)).join(' '); },
    };
    return result;
  };
  state.links = [link('#catalog-grid', 'tab bg-red text-white'), link('#cat-cadeiras', 'tab bg-white text-black'), link('#cat-moveis-em-aco', 'tab bg-white text-black')];
  const window = { location: { hash },
    addEventListener: (event, callback) => state.listeners.set(event, callback),
    removeEventListener: event => state.listeners.delete(event),
  };
  class Removal {
    constructor(callback) { state.removed = callback; }
    observe() {}
    disconnect() { state.disconnected = true; }
  }
  const bind = vm.runInNewContext(`(${source})`, {
    window, document: { body: {}, getElementById: () => state.target, querySelectorAll: () => state.links },
    MutationObserver: Removal,
  });
  state.done = bind('fixture', categories, { send: value => state.sent.push(value) });
  state.change = (hash, event = 'hashchange') => { window.location.hash = hash; state.listeners.get(event)(); };
  state.close = async () => { state.target.isConnected = false; state.removed(); await state.done; };
  return state;
}

test('opening a category URL resolves its name and updates the existing tab styles', async () => {
  const state = fixture('#cat-cadeiras');
  assert.deepEqual(state.sent, ['chairs']);
  assert.equal(state.links[1].getAttribute('aria-current'), 'true');
  assert.match(state.links[1].className, /bg-red/);
  assert.doesNotMatch(state.links[0].className, /bg-red/);
  await state.close();
});

test('accents, encoded names and stable IDs resolve to the same category', async () => {
  const state = fixture('#cat-moveis-em-aco');
  state.change('#cat-M%C3%B3veis%20em%20A%C3%A7o');
  state.change('#cat-steel');
  assert.deepEqual(state.sent, ['steel']);
  await state.close();
});

test('hash changes and browser history change categories and clear the filter', async () => {
  const state = fixture('#cat-cadeiras');
  state.change('#cat-moveis-em-aco');
  state.change('#cat-cadeiras', 'popstate');
  state.change('#cat-cadeiras');
  state.change('#catalog-grid');
  assert.deepEqual(state.sent, ['chairs', 'steel', 'chairs', null]);
  assert.equal(state.links[0].getAttribute('aria-current'), 'true');
  assert.match(state.links[0].className, /bg-red/);
  await state.close();
});

test('a simple singular/plural variation supports existing links, with exact names taking precedence', async () => {
  const state = fixture('#cat-plataformas', [{ id: 'platform', name: 'Plataforma' }]);
  assert.deepEqual(state.sent, ['platform']);
  await state.close();
  const exact = fixture('#cat-mesas', [{ id: 'one', name: 'Mesa' }, { id: 'two', name: 'Mesas' }]);
  assert.deepEqual(exact.sent, ['two']);
  await exact.close();
});

test('unknown, ambiguous and malformed category fragments never select the whole catalog', async () => {
  const unknown = fixture('#cat-no-such-category');
  assert.deepEqual(unknown.sent, ['']);
  unknown.change('#cat-%ZZ');
  assert.deepEqual(unknown.sent, ['']);
  await unknown.close();
  const ambiguous = fixture('#cat-mesas', [{ id: 'one', name: 'Mesas' }, { id: 'two', name: 'Mesas' }]);
  assert.deepEqual(ambiguous.sent, ['']);
  await ambiguous.close();
});

test('other anchors do not change the filter and leaving the page removes listeners', async () => {
  const state = fixture('#cat-cadeiras');
  state.change('#contato');
  assert.deepEqual(state.sent, ['chairs']);
  await state.close();
  assert.equal(state.listeners.size, 0);
  assert.equal(state.disconnected, true);
  assert.equal(state.links[1].getAttribute('aria-current'), null);
  assert.match(state.links[0].className, /bg-red/);
});
