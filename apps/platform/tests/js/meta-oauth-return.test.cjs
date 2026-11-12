const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../../assets/meta-oauth-return.js'),'utf8');

test('authorization uses same-tab navigation, without a popup or SDK',()=>{
 const calls=[];
 const authorize={href:'https://www.facebook.com/v23.0/dialog/oauth?state=fixture'};
 vm.runInNewContext(source,{
  document:{getElementById:id=>id==='meta-authorize'?authorize:null},
  window:{location:{replace:url=>calls.push(url)}},
 });
 assert.deepEqual(calls,[authorize.href]);
});

test('return clears the OAuth code from browser history before first-party submission',()=>{
 const calls=[],form={};
 vm.runInNewContext(source,{
  document:{getElementById:id=>id==='meta-return'?form:null},
  window:{history:{replaceState:(state,title,url)=>calls.push(['history',url])},location:{pathname:'/api/v1/attendant/meta/oauth/callback'}},
  HTMLFormElement:{prototype:{submit(){assert.equal(this,form);calls.push(['submit']);}}},
 });
 assert.deepEqual(calls,[['history','/api/v1/attendant/meta/oauth/callback'],['submit']]);
});

test('script on an unrelated page cannot navigate or submit',()=>{
 vm.runInNewContext(source,{document:{getElementById:()=>null}});
});
