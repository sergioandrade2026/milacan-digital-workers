const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
const source = fs.readFileSync(path.join(__dirname, '../../assets/catalog-pagination.js'), 'utf8');
const tick = () => new Promise(resolve => setImmediate(resolve));

function fixture(supported = true, delayedMount = false) {
  const state = { sent: [], replies: [], target: { isConnected: true }, observations: 0 };
  const bridge = {
    send(value) { state.sent.push(value); },
    recv() { return new Promise((resolve, reject) => state.replies.push({ resolve, reject })); },
  };
  class Observer {
    constructor(callback, options) { state.intersect = callback; state.options = options; }
    observe() { state.observations++; }
    unobserve() {}
    disconnect() { state.disconnected = true; }
  }
  class Removal {
    constructor(callback) { state.removed = callback; }
    observe() {}
    disconnect() { state.removalDisconnected = true; }
  }
  const observe = vm.runInNewContext(`(${source})`, {
    document: { body: {}, getElementById: () => delayedMount ? null : state.target },
    IntersectionObserver: supported ? Observer : undefined,
    MutationObserver: Removal,
    requestAnimationFrame: callback => setImmediate(() => { delayedMount = false; callback(); }),
  });
  state.done = observe('catalog-fixture', bridge);
  return state;
}

test('only requests one page while pending, rearms after append and stops at the end', async () => {
  const state = fixture();
  state.intersect([{ isIntersecting: false }]);
  assert.deepEqual(state.sent, []);
  state.intersect([{ isIntersecting: true }]);
  state.intersect([{ isIntersecting: true }]);
  assert.deepEqual(state.sent, ['next']);
  state.replies.shift().resolve(true);
  await tick(); await tick();
  assert.equal(state.observations, 2);
  state.intersect([{ isIntersecting: true }]);
  assert.deepEqual(state.sent, ['next', 'next']);
  state.replies.shift().resolve(false);
  await state.done;
  assert.equal(state.disconnected, true);
  assert.equal(state.removalDisconnected, true);
});

test('unmounting a list disconnects its observers even while waiting for a reply', async () => {
  const state = fixture();
  state.target.isConnected = false;
  state.removed();
  await state.done;
  assert.equal(state.disconnected, true);
  assert.equal(state.removalDisconnected, true);
});

test('unsupported browsers get a manual loading fallback', async () => {
  const state = fixture(false);
  await state.done;
  assert.deepEqual(state.sent, ['manual']);
});

test('a failed bridge also disconnects observers', async () => {
  const state = fixture();
  state.replies.shift().reject(new Error('closed'));
  await assert.rejects(state.done, /closed/);
  assert.equal(state.disconnected, true);
  assert.equal(state.removalDisconnected, true);
});

test('waits for the sentinel ID to be committed before observing', async () => {
  const state = fixture(true, true);
  assert.equal(state.observations, 0);
  await tick(); await tick();
  assert.equal(state.observations, 1);
  assert.deepEqual(state.sent, []);
  state.target.isConnected = false;
  state.removed();
  await state.done;
});
