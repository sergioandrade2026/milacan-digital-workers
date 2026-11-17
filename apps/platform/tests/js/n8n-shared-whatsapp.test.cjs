const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '../../../..');
const workflow = JSON.parse(fs.readFileSync(path.join(root, 'deploy/n8n-shared-whatsapp.json'), 'utf8'));
const node = name => workflow.nodes.find(n => n.name === name);

test('WhatsApp talks directly to n8n; platform only supplies HTTP context', () => {
  assert.equal(node('WhatsApp Trigger').type, 'n8n-nodes-base.whatsAppTrigger');
  assert.equal(node('Send message').type, 'n8n-nodes-base.whatsApp');
  assert.equal(workflow.connections['Buscar contexto Milacan'].main[0][0].node, 'AI Agent');
  assert.equal(workflow.connections['AI Agent'].main[0][0].node, 'Send message');
  assert.equal(node('Buscar contexto Milacan').parameters.method, 'POST');
  assert.equal(node('Buscar contexto Milacan').parameters.genericAuthType, 'httpHeaderAuth');
  assert.match(node('Buscar contexto Milacan').parameters.url, /^http:\/\/milacan-platform:8080\//);
  assert.ok(!workflow.nodes.some(n => n.type === 'n8n-nodes-base.webhook'));
  assert.ok(!JSON.stringify(workflow).includes('responder-service'));
});

test('agent reads the original question and only the fresh authorized HTTP context', () => {
  const agent = node('AI Agent').parameters;
  assert.match(agent.text, /WhatsApp Trigger/);
  assert.match(agent.text, /\.item\.json/);
  assert.match(node('Send message').parameters.recipientPhoneNumber, /\.item\.json/);
  assert.doesNotMatch(node('Send message').parameters.recipientPhoneNumber, /first\(/);
  const expression = agent.options.systemMessage.slice(3, -3).trim();
  const evaluate = value => vm.runInNewContext(expression, { $json: value });
  assert.throws(() => evaluate({}), /Contexto autorizado inválido/);
  const prompt = evaluate({ company_id: 'milacan', instructions: 'Somente os campos autorizados', items: [{ name: 'Produto permitido' }] });
  assert.match(prompt, /Milacan/);
  assert.match(prompt, /Produto permitido/);
  assert.match(prompt, /Somente os campos autorizados/);
  assert.match(node('Send message').parameters.recipientPhoneNumber, /WhatsApp Trigger.*from/);
});

test('delivery notifications cannot enter the HTTP/agent/send path', () => {
  const guard = node('Mensagem de texto?').parameters.conditions.conditions[0].leftValue.slice(3, -3).trim();
  const run = value => vm.runInNewContext(guard, { $json: value });
  assert.equal(run({ statuses: [{ status: 'delivered' }] }), '');
  assert.equal(run({ messages: [{ type: 'image' }] }), '');
  assert.equal(run({ messages: [{ type: 'text', text: { body: 'Olá' } }] }), 'Olá');
  assert.deepEqual(workflow.connections['Mensagem de texto?'].main[1], []);
});

test('configured export preserves the existing model, WhatsApp credentials and receiver', () => {
  const configured = JSON.parse(fs.readFileSync(path.join(root, 'integrations/n8n/Milacan.json'), 'utf8'));
  for (const name of ['WhatsApp Trigger', 'Google Gemini Chat Model', 'Send message']) {
    assert.ok(configured.nodes.find(n => n.name === name).credentials);
  }
  assert.equal(configured.nodes.find(n => n.name === 'Google Gemini Chat Model').parameters.modelName, 'models/gemini-3.1-flash-lite');
  assert.equal(configured.active, false);
  assert.equal(configured.settings.saveDataSuccessExecution, 'none');
});
