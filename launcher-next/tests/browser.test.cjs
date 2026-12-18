const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const test = require('node:test');
const { createServer } = require('node:http');
const { readFile } = require('node:fs/promises');
const { join } = require('node:path');
const { pathToFileURL } = require('node:url');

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
  assert(await page.getByRole('button',{name:'Restore previous profile'}).isDisabled());
  await page.evaluate(()=>localStorage.setItem('martini-launcher-next:profile:v1','bad'));
  await page.reload();
  await page.getByText('Could not load profile:',{exact:false}).waitFor();
  assert(await page.getByRole('button',{name:'Save profile'}).isDisabled());
  assert.equal(await page.evaluate(()=>localStorage.getItem('martini-launcher-next:profile:v1')),'bad');
  assert.deepEqual(errors,[]);
  const native = await browser.newPage({viewport:{width:1120,height:800}});
  await native.addInitScript(() => {
    globalThis.__TAURI__ = {core:{invoke: async (command, args) => {
      if (command === 'load_profile') return null;
      if (command === 'load_previous_profile') return JSON.stringify({schema:1,paths:{runtime:'C:/Martini/martini.exe',game:'D:/Game',data:'E:/PreviousSaves',cache:'',replacements:'',mods:'',bindings:''},graphics:{console:'series-x',resolution:'1920x1080'}});
      if (command === 'detect_hardware') return {logical_processors_available:16,physical_memory_bytes:32*2**30,
        adapters:[{name:'Fixture GPU',dedicated_bytes:16*2**30,shared_bytes:8*2**30,recommendation:'series-x'}]};
      if (command === 'restore_stock_shaders') return {folder:'C:/MartiniData/restored-stock-packs/stock-fixture',verified:182};
      if (command === 'verify_stock_shaders') {
        if (!args.folder.includes('shader-replace')) throw new Error('Unexpected folder');
        return {expected:182,verified:180,missing:['abc.compute.views'],mismatched:['custom.compute.dxil'],unreadable:[]};
      }
      throw new Error('Unexpected IPC: '+command);
    }}};
  });
  await native.goto('http://127.0.0.1:'+server.address().port);
  await native.getByText('No profile saved yet.').waitFor();
  await native.getByLabel('Stock shader replacements').fill('D:/Martini/shader-replace');
  await native.getByRole('button',{name:'System',exact:true}).click();
  await native.getByText('Fixture GPU',{exact:false}).waitFor();
  assert((await native.getByText('Fixture GPU',{exact:false}).textContent()).includes('Suggested profile: Series X'));
  await native.getByRole('button',{name:'Verify shaders'}).click();
  await native.getByText('180 of 182 expected stock files verified.',{exact:false}).waitFor();
  await native.getByText('custom.compute.dxil',{exact:false}).waitFor();
  await native.getByRole('button',{name:'Graphics',exact:true}).click();
  assert.equal(await native.getByLabel('Console profile').inputValue(),'series-s');
  await native.getByRole('button',{name:'Installation',exact:true}).click();
  await native.getByLabel('Stock shader replacements').fill('E:/Other/shader-replace');
  await native.getByRole('button',{name:'System',exact:true}).click();
  await native.getByText('Ready to check stock replacements.').waitFor();
  assert.equal(await native.getByText('custom.compute.dxil',{exact:false}).count(),0);
  native.on('dialog', dialog => dialog.accept());
  await native.getByRole('button',{name:'Restore clean stock pack'}).click();
  await native.getByText('Restored 182 verified stock files',{exact:false}).waitFor();
  // Restoration does not select or save a new profile automatically.
  assert.equal(await native.locator('#path-replacements').inputValue(),'E:/Other/shader-replace');
  await native.getByRole('button',{name:'Use restored pack'}).click();
  await native.getByText('Restored stock pack selected as an unsaved path.',{exact:false}).waitFor();
  assert.equal(await native.locator('#path-replacements').inputValue(),'C:/MartiniData/restored-stock-packs/stock-fixture');
  await native.getByRole('button',{name:'Restore previous profile'}).click();
  await native.getByText('Previous profile loaded as an unsaved draft.',{exact:false}).waitFor();
  assert.equal(await native.locator('#path-data').inputValue(),'E:/PreviousSaves');
  await native.close();
});

test('offline frame report separates adapter support, ray setup, drops and resets by session', {timeout: 60_000}, async t => {
  const browser = await chromium.launch();
  t.after(()=>browser.close());
  const page = await browser.newPage({viewport:{width:1120,height:800}});
  const errors = [], network = [];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('request',req=>{if(/^https?:/.test(req.url()))network.push(req.url())});
  await page.goto(pathToFileURL(join(__dirname,'..','..','tools','Frame-Report.html')).href);
  const session = bad => [
    '[launcher] Play • martini.exe',
    'host device: selected hardware adapter name="Fixture GPU" vendor=0x10de device=0x0012 vram_mib=16050 rdna2=false',
    bad ? "host ray tracing: the device's ray-tracing tier tier=1.2" :
      'Martini GPU v1: vendor=10de device=0012 memory=discrete sm66=yes barriers=yes mesh=yes dxr=1.2',
    bad ? "host ray tracing: off, the title's build, rehydrate and copy calls make no structures" :
      "host ray tracing: on, the triangles' positions are copied into a pool",
    bad ? 'command drops v1: direct=0 indirect=1 reasons=[MissingPipeline=1]' : '',
    bad ? 'upscaler transition v1: id=4 present=direct request_to_reset_ms=7 callback_ms=11 reset_to_present_ms=26' : '',
    'frame report v2: dropped=0 indirect='+Number(bad)+' budget_samples=120 min_headroom_mb=700 peak_pressure=1 hitch_ms=65 samples_us=['+
      Array(120).fill(25000).join(',')+']',
    'times between presents over 120 frames: shortest 25 ms, median 25, 95th percentile 25, 99th 25, longest 25; total interval 3000000 us',
  ].join('\n')+'\n';
  await page.locator('#a input[type=file]').setInputFiles({
    name:'launcher.log',mimeType:'text/plain',buffer:Buffer.from(session(true)+session(false))
  });
  await page.locator('#results').waitFor();
  assert.match(await page.locator('#summary').innerText(),/10de:0012/);
  assert.match(await page.locator('#summary').innerText(),/Ready/);
  assert.equal(await page.locator('#warning').textContent(),'');
  await page.locator('#b .reuse').click();
  assert.deepEqual(await page.locator('#summary tr').filter({hasText:'Selected GPU'}).locator('td').allTextContents(),
    ['Selected GPU','Fixture GPU','Fixture GPU','—']);
  assert.deepEqual(await page.locator('#summary tr').filter({hasText:'SM 6.6'}).locator('td').allTextContents(),
    ['SM 6.6 and enhanced barriers','Passed','—','—']);
  assert.match(await page.locator('#warning').textContent(),/Run B .*setup failed/);
  assert.match(await page.locator('#diagnostics').innerText(),/Missing Pipeline/);
  assert.match(await page.locator('#diagnostics').innerText(),/26 ms/);
  await page.locator('#b .clear').click();
  assert.equal(await page.locator('#diagnostics').isVisible(),false);
  assert.equal(await page.locator('#warning').textContent(),'');
  assert.deepEqual(network,[]);
  assert.deepEqual(errors,[]);
});
