const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const test = require('node:test');
const { createServer } = require('node:http');
const { readFile } = require('node:fs/promises');
const { join } = require('node:path');

test('original launcher setup flow and isolated local profile', {timeout: 60_000}, async t => {
  const types = { '/':'text/html','/app.mjs':'text/javascript','/profile.mjs':'text/javascript','/style.css':'text/css' };
  const server = createServer(async (req,res) => {
    if (!Object.hasOwn(types, req.url)) { res.writeHead(404).end(); return; }
    try {
      const file = req.url === '/' ? 'index.html' : req.url.slice(1);
      res.writeHead(200, { 'Content-Type': types[req.url],
        'Content-Security-Policy': "default-src 'self'; script-src 'self'; style-src 'self'; object-src 'none'; base-uri 'none'" });
      res.end(await readFile(join(__dirname, '..', 'ui', file)));
    } catch { res.destroy(); }
  });
  await new Promise((resolve,reject)=>{ server.once('error',reject); server.listen(0,'127.0.0.1',resolve); });
  t.after(()=>{ server.closeAllConnections(); server.close(); });
  const browser = await chromium.launch();
  t.after(()=>browser.close());
  const page = await browser.newPage({viewport:{width:1120,height:800}});
  const errors = [];
  page.on('pageerror', e=>errors.push(e.message));
  await page.goto('http://127.0.0.1:'+server.address().port);
  await page.waitForFunction(()=>!document.getElementById('save').disabled);
  await page.getByLabel('Martini runtime').fill('C:\\Martini\\martini.exe');
  await page.getByLabel('Game folder').fill('D:\\Games');
  await page.getByLabel('Save / settings folder').fill('E:\\Saves');
  await page.getByLabel('Shader cache folder').fill('F:\\Cache');
  await page.getByRole('button',{name:'Graphics',exact:true}).click();
  await page.getByLabel('Console profile').selectOption('series-x');
  await page.getByLabel('Output resolution').selectOption('3840x2160');
  await page.getByRole('button',{name:'Save profile'}).click();
  await page.getByText('Profile saved. Existing installation files are unchanged.').waitFor();
  await page.reload();
  await page.getByText('Saved profile loaded.').waitFor();
  assert.equal(await page.getByLabel('Game folder').inputValue(),'D:\\Games');
  await page.getByRole('button',{name:'Graphics',exact:true}).click();
  assert.equal(await page.getByLabel('Output resolution').inputValue(),'3840x2160');
  await page.getByRole('button',{name:'Installation',exact:true}).click();
  await page.locator('#import').setInputFiles({name:'launcher-config.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({paths:{larpExe:'D:\\VODKA\\vodka.exe',gameDir:'D:\\Game',dataDir:'Z:\\Saves'},launch:{console:'series-s',resolution:'1920x1080'}}))});
  await page.getByText('Imported as an unsaved copy.',{exact:false}).waitFor();
  assert.equal(await page.getByLabel('Save / settings folder').inputValue(),'Z:\\Saves');
  assert.equal(await page.evaluate(()=>JSON.parse(localStorage.getItem('martini-launcher-next:profile:v1')).paths.data),'E:\\Saves');
  await page.getByRole('button',{name:'Save profile'}).click();
  await page.getByText('Profile saved. Existing installation files are unchanged.').waitFor();
  await page.locator('#import').setInputFiles({name:'invalid.json',mimeType:'application/json',buffer:Buffer.from('{')});
  await page.getByText('Import failed:',{exact:false}).waitFor();
  assert.equal(await page.getByLabel('Save / settings folder').inputValue(),'Z:\\Saves');
  const download=page.waitForEvent('download');
  await page.getByRole('button',{name:'Export profile'}).click();
  assert.equal((await download).suggestedFilename(),'martini-profile-v1.json');
  await page.setViewportSize({width:390,height:844});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  await page.evaluate(()=>localStorage.setItem('martini-launcher-next:profile:v1','bad'));
  await page.reload();
  await page.getByText('Could not load profile:',{exact:false}).waitFor();
  assert(await page.getByRole('button',{name:'Save profile'}).isDisabled());
  assert.equal(await page.evaluate(()=>localStorage.getItem('martini-launcher-next:profile:v1')),'bad');
  assert.deepEqual(errors,[]);
});
