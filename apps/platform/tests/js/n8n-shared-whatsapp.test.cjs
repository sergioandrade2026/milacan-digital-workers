const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const workflow = JSON.parse(fs.readFileSync(path.join(__dirname, '../../../../deploy/n8n-shared-whatsapp.json'), 'utf8'));
const validate = workflow.nodes.find(n => n.name === 'Validar evento').parameters.jsCode;
const run = items => vm.runInNewContext(`(function(){${validate}})()`, { $input: { all: () => items } });
const item = (id, token) => ({ json: { body: {
  version: 2, event_id: id, context_token: token, message: { text: { body: 'Olá' } },
} } });

test('the shared workflow refuses batches rather than reusing the first tenant context', () => {
  assert.throws(() => run([]), /exatamente uma mensagem/);
  assert.throws(() => run([item('a', 'nmc_a'), item('b', 'nmc_b')]), /exatamente uma mensagem/);
  const result = run([item('a', 'nmc_a')]);
  assert.equal(result.length, 1);
  assert.equal(result[0].json.context_token, 'nmc_a');
  assert.equal(result[0].json.event_id, 'a');
});

test('a malformed shared event cannot start a context request', () => {
  assert.throws(() => run([{ json: { body: { version: 2 } } }]), /Evento inválido/);
});
