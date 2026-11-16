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

const validateContext = workflow.nodes.find(n => n.name === 'Validar contexto Milacan').parameters.jsCode;
const context = value => vm.runInNewContext(`(function(){${validateContext}})()`, { $input: { first: () => ({ json: value }) } });
test('Milacan requires a fresh authorized context before asking the model', () => {
  for (const value of [{}, { company_id: 'milacan', items: [] }, { company_id: 'milacan', items: [], revision: 'a'.repeat(64) }]) {
    assert.throws(() => context(value), /Contexto autorizado indisponível/);
  }
  const allowed = { company_id: 'milacan', items: [], revision: 'a'.repeat(64), instructions: 'Somente campos autorizados' };
  assert.equal(context(allowed)[0].json, allowed);
  const http = workflow.nodes.find(n => n.id === 'context').parameters;
  assert.equal(http.method, 'POST');
  assert.equal(http.sendBody, undefined);
  assert.ok(http.headerParameters.parameters.some(h => h.name === 'Authorization' && h.value.includes('context_token')));
  assert.ok(!http.headerParameters.parameters.some(h => /company|phone|tenant/i.test(h.name)));
  assert.match(workflow.nodes.find(n => n.id === 'agent').parameters.messages.messageValues[0].message, /Milacan/);
});
