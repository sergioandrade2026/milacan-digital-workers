// Called by verify_redirect_oauth when NUMAMATSU_OAUTH_BROWSER_TEST is set.
// Point PLAYWRIGHT_CORE_PATH to an installed playwright-core package if needed.
const http = require('node:http');
const assert = require('node:assert/strict');
const {chromium} = require(process.env.PLAYWRIGHT_CORE_PATH || 'playwright-core');
const origin = new URL(process.env.OAUTH_FIXTURE_ORIGIN);
const target = new URL(process.env.OAUTH_FIXTURE_SERVER);
const cookie = process.env.OAUTH_FIXTURE_COOKIE;
const prefix = '/api/v1/attendant/meta';

(async () => {
  // Normal reverse proxy: preserve browser headers, especially Origin and cookies.
  const proxy = http.createServer((req, res) => {
    const upstream = http.request(new URL(req.url, target), {
      method: req.method, headers: req.headers,
    }, response => {
      res.writeHead(response.statusCode, response.headers);
      response.pipe(res);
    });
    upstream.on('error', error => { res.statusCode = 502; res.end(error.message); });
    req.pipe(upstream);
  });
  await new Promise(resolve => proxy.listen(Number(origin.port), origin.hostname, resolve));
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium',
    headless: true, args: ['--no-sandbox'],
  });
  try {
    for (const mobile of [false, true]) {
      const context = await browser.newContext({
        viewport: mobile ? {width:390,height:844} : {width:1280,height:800},
        isMobile: mobile, hasTouch: mobile,
      });
      await context.addCookies(cookie.split('; ').map(pair => {
        const [name,value] = pair.split('=');
        return {name,value,url:origin.origin,httpOnly:true,sameSite:'Strict'};
      }));
      const page = await context.newPage();
      const observed = [];
      page.on('request', request => {
        if (request.method() === 'POST') observed.push(request.allHeaders());
      });
      await page.route('https://www.facebook.com/**', route => route.fulfill({
        contentType:'text/html; charset=utf-8',
        body:`<a href="${origin.origin}${prefix}/oauth/callback?code=LOCAL-FAKE&state=${'b'.repeat(64)}">Concluir na Meta simulada</a>`,
      }));
      await page.goto(origin.origin + prefix + '/connect');
      await page.getByRole('button',{name:'Continuar na Meta'}).click();
      await page.waitForURL('https://www.facebook.com/**');
      assert.equal(context.pages().length,1);
      await page.getByRole('link',{name:'Concluir na Meta simulada'}).click();
      await page.waitForURL(origin.origin + prefix + '/oauth/complete');
      const text = await page.locator('body').innerText();
      assert.ok(text.includes('Conexão expirada'),text);
      assert.ok(!text.includes('Requisição inválida'),text);
      assert.ok(!text.includes('details:'),text);
      const posts = await Promise.all(observed);
      assert.equal(posts.length,2);
      for (const headers of posts) assert.equal(headers.origin,origin.origin);
      console.log(`${mobile?'Mobile':'Desktop'}: real start/return forms preserve Origin, CSRF and Strict session; invalid state rejected locally.`);
      await context.close();
    }
  } finally {
    await browser.close();
    await new Promise(resolve => proxy.close(resolve));
  }
})().catch(error => { console.error(error); process.exit(1); });
