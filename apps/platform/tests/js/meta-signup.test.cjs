const {test}=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm');
const fs=require('node:fs');
const path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../../assets/meta-signup.js'),'utf8');
async function launch({loadSdk=false}={}){
 const handlers=new Map(), timers=new Map(), sent=[], progress=[];let next=0,callback,options,loadedScript,closed=false;
 const sdk={init(config){assert.equal(config.appId,'123');},login(cb,opts){callback=cb;options=opts;}};
 const window={FB:loadSdk?undefined:sdk,addEventListener(type,fn){handlers.set(type,fn)},removeEventListener(type,fn){if(handlers.get(type)===fn)handlers.delete(type)}};
 const document={getElementById(){return null},createElement(){return {}},head:{appendChild(script){loadedScript=script}}};
 const dioxus={async recv(){return {app_id:'123',config_id:'456',version:'v23.0'}},send(data){assert.equal(closed,false,'Dioxus channel already closed');(data.progress?progress:sent).push(data)},close(){closed=true}};
 const running=vm.runInNewContext(`(async function(){${source}\ndioxus.close();})()`,{window,document,dioxus,URL,setTimeout(fn,ms){const id=++next;timers.set(id,{fn,ms});return id},clearTimeout(id){timers.delete(id)}});
 await Promise.resolve();await Promise.resolve();

 return {sent,progress,handlers,timers,window,sdk,running,get closed(){return closed},get options(){return options},get callback(){return callback},get script(){return loadedScript},event(event='FINISH_WHATSAPP_BUSINESS_APP_ONBOARDING',data={phone_number_id:'111',waba_id:'222'},origin='https://www.facebook.com'){
  handlers.get('message')?.({origin,data:JSON.stringify({type:'WA_EMBEDDED_SIGNUP',event,data})});
 }};
}
for(const event of ['FINISH_WHATSAPP_BUSINESS_APP_ONBOARDING','FINISH']){
 for(const first of ['event','code'])test(`coexistence options, ${event}, ${first} first`,async()=>{
  const f=await launch();assert.equal(f.options.extras.featureType,'whatsapp_business_app_onboarding');assert.equal(f.options.extras.sessionInfoVersion,'3');assert.equal(f.options.response_type,'code');assert.equal(f.options.override_default_response_type,true);
  if(first==='event'){f.event(event);assert.equal(f.sent.length,0);f.callback({authResponse:{code:'EXAMPLE-AUTH-CODE'}})}else{f.callback({authResponse:{code:'EXAMPLE-AUTH-CODE'}});assert.equal(f.sent.length,0);f.event(event)}
  assert.equal(f.sent.length,1);assert.equal(f.sent[0].phone_id,'111');assert.equal(f.sent[0].error,'');assert.equal(f.handlers.size,0);assert.equal(f.timers.size,0);
  f.callback({authResponse:{code:'EXAMPLE-AUTH-CODE'}});assert.equal(f.sent.length,1);
 });
}
test('untrusted origins and unrelated messages do not authorize a phone',async()=>{
 const f=await launch();f.callback({authResponse:{code:'EXAMPLE'}});
 f.event(undefined,undefined,'https://www.facebook.com.attacker.invalid');assert.equal(f.sent.length,0);
 f.handlers.get('message')({origin:'https://www.facebook.com',data:'not-json'});assert.equal(f.sent.length,0);
 f.event();assert.equal(f.sent.length,1);
});
test('invalid phone identifiers never go to the backend',async()=>{
 const f=await launch();f.event(undefined,{phone_number_id:'../other-tenant',waba_id:'222'});assert.equal(f.sent[0].error,'invalid_result');assert.equal(f.sent[0].code,'');
});
test('SDK configuration errors retain their cause without exposing provider details',async()=>{
 for(const [message,expected]of [['A opção JSSDK não está ativada','jssdk_disabled'],['domain not included','domain_not_allowed'],['other detail','meta_configuration']]){
  const f=await launch();f.callback({error:{message}});assert.equal(f.sent[0].error,expected);assert.equal(f.sent[0].code,'');assert.equal(f.handlers.size,0);
 }
});
test('cancellation and expiry clean up the listener and do not send credentials',async()=>{
 for(const cause of ['cancelled','timeout']){
  const f=await launch();if(cause==='cancelled')f.event('CANCEL');else [...f.timers.values()].find(t=>t.ms===300000).fn();
  assert.equal(f.sent[0].error,cause);assert.equal(f.sent[0].code,'');assert.equal(f.handlers.size,0);assert.equal(f.timers.size,0);
 }
});
test('missing SDK has a finite load timeout',async()=>{
 const f=await launch({loadSdk:true});assert.equal(f.script.src,'https://connect.facebook.net/pt_BR/sdk.js');
 [...f.timers.values()].find(t=>t.ms===15000).fn();await f.running;assert.equal(f.sent[0].error,'sdk_load');
});
test('SDK can load before the coexistence dialog is requested',async()=>{
 const f=await launch({loadSdk:true});f.window.FB=f.sdk;f.script.onload();await Promise.resolve();await Promise.resolve();
 assert.equal(f.options.extras.featureType,'whatsapp_business_app_onboarding');f.event('CANCEL');await f.running;assert.equal(f.sent.length,1);
});

test('coexistence event may omit the phone; backend must resolve it without guessing',async()=>{
 const f=await launch();f.event('FINISH_WHATSAPP_BUSINESS_APP_ONBOARDING',{waba_id:'222'});
 f.event('FINISH',{phone_number_id:'999',waba_id:'333'});
 f.callback({authResponse:{code:'EXAMPLE'}});assert.equal(f.sent[0].waba_id,'222');assert.equal(f.sent[0].phone_id,'');assert.equal(f.sent.length,1);
});

test('other onboarding variations are rejected immediately instead of timing out',async()=>{
 const f=await launch();f.event('FINISH_ONLY_WABA',{waba_id:'222'});assert.equal(f.sent[0].error,'unsupported_flow');assert.equal(f.sent[0].code,'');assert.equal(f.handlers.size,0);
});

test('real Dioxus wrapper stays open while popup and authorization are pending',async()=>{
 const f=await launch();assert.equal(f.closed,false);assert.equal(f.sent.length,0);
 await new Promise(resolve=>setImmediate(resolve));assert.equal(f.closed,false);
 f.callback({authResponse:{code:'EXAMPLE-AUTH-CODE'}});await new Promise(resolve=>setImmediate(resolve));
 assert.equal(f.closed,false);assert.equal(f.sent.length,0);
 f.event();await f.running;assert.equal(f.sent.length,1);assert.equal(f.sent[0].error,'');assert.equal(f.closed,true);
});


test('empty SDK callback does not cancel a successful signup and later authorization',async()=>{
 const f=await launch();f.callback({});assert.equal(f.sent.length,0);
 f.event();assert.equal(f.sent.length,0);assert.equal(f.closed,false);
 f.callback({authResponse:{code:'EXAMPLE'}});await f.running;
 assert.equal(f.sent.length,1);assert.equal(f.sent[0].error,'');
});
test('completed signup without an OAuth code is diagnosed without granting access',async()=>{
 const f=await launch();f.event();f.callback({status:'unknown'});
 assert.equal(f.sent.length,0);
 [...f.timers.values()].find(t=>t.ms===300000).fn();await f.running;
 assert.equal(f.sent[0].error,'authorization_missing');assert.equal(f.sent[0].code,'');
 assert.equal(f.handlers.size,0);assert.equal(f.timers.size,0);
});
test('OAuth authorization without a signup event identifies the missing phone result',async()=>{
 const f=await launch();f.callback({authResponse:{code:'EXAMPLE'}});
 [...f.timers.values()].find(t=>t.ms===300000).fn();await f.running;
 assert.equal(f.sent[0].error,'signup_result_missing');assert.equal(f.sent[0].code,'');
});
test('empty callback still permits an explicit cancellation to terminate immediately',async()=>{
 const f=await launch();f.callback({});f.event('CANCEL');await f.running;
 assert.equal(f.sent[0].error,'cancelled');assert.equal(f.sent[0].code,'');
});


test('empty authorization callback releases the UI after the short return deadline',async()=>{
 const f=await launch();f.callback({});f.event();
 const deadline=[...f.timers.values()].find(t=>t.ms===15000);assert.ok(deadline);
 deadline.fn();await f.running;
 assert.equal(f.sent[0].error,'authorization_missing');assert.equal(f.closed,true);
 assert.equal(f.handlers.size,0);assert.equal(f.timers.size,0);
});
test('late callbacks cannot change a timed-out result',async()=>{
 const f=await launch();f.event();f.callback({});
 [...f.timers.values()].find(t=>t.ms===15000).fn();await f.running;
 f.callback({authResponse:{code:'EXAMPLE'}});f.event();
 assert.equal(f.sent.length,1);assert.equal(f.sent[0].error,'authorization_missing');
 assert.equal(f.timers.size,0);
});
test('user may cancel while waiting and retry without residual listeners',async()=>{
 const f=await launch();f.handlers.get('numamatsu-meta-cancel')();await f.running;
 assert.equal(f.sent[0].error,'cancelled');assert.equal(f.handlers.size,0);
 assert.equal(f.timers.size,0);
 const retry=await launch();retry.event();retry.callback({authResponse:{code:'EXAMPLE'}});await retry.running;
 assert.equal(retry.sent[0].error,'');assert.equal(retry.handlers.size,0);
});

// Mobile SDK callbacks can be empty before the user finishes the Meta dialog.
test('empty SDK callback alone keeps the interactive signup deadline',async()=>{
 const f=await launch();f.callback({});
 assert.equal([...f.timers.values()].some(t=>t.ms===15000),false,
  'an empty callback must not start the post-completion deadline');
 assert.equal([...f.timers.values()].some(t=>t.ms===300000),true);
 assert.equal(f.closed,false);assert.equal(f.sent.length,0);
 f.event();f.callback({authResponse:{code:'EXAMPLE'}});await f.running;
 assert.equal(f.sent.length,1);assert.equal(f.sent[0].error,'');
 assert.equal(f.handlers.size,0);assert.equal(f.timers.size,0);
});
test('empty SDK callback still expires at the interactive deadline',async()=>{
 const f=await launch();f.callback({});
 [...f.timers.values()].find(t=>t.ms===300000).fn();await f.running;
 assert.equal(f.sent[0].error,'authorization_missing');assert.equal(f.sent[0].code,'');
 assert.equal(f.handlers.size,0);assert.equal(f.timers.size,0);
});

test('progress reports contain presence flags and never authorization material',async()=>{
 const f=await launch();f.callback({});
 assert.equal(f.progress.at(-1).diagnostic.sdk_callback,true);
 assert.equal(f.progress.at(-1).diagnostic.authorization,false);
 f.callback({authResponse:{code:'PRIVATE-CODE'}});
 assert.equal(f.progress.at(-1).diagnostic.authorization,true);
 f.event();await f.running;
 assert.equal(f.sent[0].diagnostic.completion,true);
 const updates=JSON.stringify(f.progress);
 assert.equal(updates.includes('PRIVATE-CODE'),false);
 assert.equal(updates.includes('111'),false);assert.equal(updates.includes('222'),false);
 for(const update of f.progress)assert.equal(update.code,'');
});
test('alternate official origins are diagnosed without accepting their payloads',async()=>{
 const f=await launch();f.event(undefined,undefined,'https://m.facebook.com');
 assert.equal(f.progress.at(-1).diagnostic.other_facebook_origin,true);
 assert.equal(f.progress.at(-1).diagnostic.completion,false);
 assert.equal(f.sent.length,0);
 const count=f.progress.length;
 f.event(undefined,undefined,'https://m.facebook.com.attacker.invalid');
 assert.equal(f.progress.length,count);
 f.event('CANCEL');await f.running;
});
test('only enforced Meta resource blocks affect browser diagnostics',async()=>{
 const f=await launch();const policy=f.handlers.get('securitypolicyviolation');
 policy({disposition:'report',blockedURI:'https://staticxx.facebook.com/relay?private=value'});
 policy({disposition:'enforce',blockedURI:'https://unrelated.invalid'});
 assert.equal(f.progress.at(-1).diagnostic.browser_blocked,false);
 policy({disposition:'enforce',blockedURI:'https://staticxx.facebook.com/relay?private=value'});
 assert.equal(f.progress.at(-1).diagnostic.browser_blocked,true);
 assert.equal(JSON.stringify(f.progress).includes('private=value'),false);
 [...f.timers.values()].find(t=>t.ms===300000).fn();await f.running;
 assert.equal(f.sent[0].error,'browser_blocked');
 assert.equal(f.handlers.size,0);
});
test('repeated messages do not flood the progress channel',async()=>{
 const f=await launch();f.callback({});const count=f.progress.length;
 for(let i=0;i<100;i++)f.callback({});
 assert.equal(f.progress.length,count);f.event('CANCEL');await f.running;
});
