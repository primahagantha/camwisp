// Offline browser smoke and automated WCAG checks. See docs/performance-1.8.md.
const {chromium} = require('playwright');
const axe = require('axe-core');
const assert = require('node:assert/strict');
const {resolve} = require('node:path');
const {pathToFileURL} = require('node:url');

async function audit(page, description) {
  const result = await page.evaluate(async () => {
    const {violations, incomplete} = await axe.run(document, {
      runOnly: {type:'tag', values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}
    });
    return {violations: violations.map(rule => [rule.id, rule.nodes.map(n => n.target)]),
            manual: incomplete.map(rule => [rule.id,rule.nodes.map(n=>n.target)])};
  });
  console.log(description, JSON.stringify(result));
  if (result.violations.length) process.exitCode = 1;
}

async function run(browser, file, width) {
  const page = await browser.newPage({viewport:{width,height:900}, reducedMotion:'reduce'});
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.route(/^https?:/, route => route.abort());
  await page.route('**/website/assets/*',route=>{
    const name = new URL(route.request().url()).pathname.split('/').pop();
    return route.fulfill({path:resolve('assets',name)});
  });
  await page.goto(pathToFileURL(resolve('website',file)).href);
  if (file === 'index.html') {
    const chart = page.locator('#benchmarks .frame-budget');
    assert.equal(await chart.locator('div').count(), 3);
    assert(await chart.evaluate(el => el.scrollWidth <= el.clientWidth), 'frame budget overflow');
    const widths = await chart.locator('i').evaluateAll(items => items.map(el => el.clientWidth));
    assert(widths[2] > 0 && widths[0] > widths[1] && widths[1] > widths[2]);
  }
  await page.evaluate(() => {
    window.activated = new Set();
    document.addEventListener('click', event => {
      const button = event.target.closest('button');
      if (button) window.activated.add(button);
    }, true);
  });
  if (file==='open.html') {
    const links = await page.locator('a').evaluateAll(items=>items.map(a=>a.getAttribute('href')));
    assert.deepEqual(links, [
      'intent://open#Intent;scheme=camwisp;package=com.phonecam.camera;S.browser_fallback_url=https%3A%2F%2Fgithub.com%2Fprimahagantha%2Fcamwisp%2Freleases%2Flatest;end',
      'https://github.com/primahagantha/camwisp/releases/latest'
    ]);
    await page.locator('img').evaluate(el=>el.decode());
    assert.equal(await page.locator('script').count(),0);
    await page.evaluate(axe.source);
    for (const size of [100,200]) {
      await page.evaluate(s=>document.documentElement.style.fontSize=s+'%',size);
      assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),file+' overflow '+width);
      await audit(page,file+' '+width+' '+size+'%');
    }
    await page.close();
    return;
  }
  await page.addScriptTag({content:axe.source});
  page.setDefaultTimeout(3500);
  const id = name => page.locator('#'+name);
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),file+' overflow '+width);
  await page.locator('img').evaluateAll(images => Promise.all(images.map(el => {el.loading="eager";return el.decode();})));
  await audit(page,file+' '+width);
  async function checkScrollableRegions() {
    for (const region of await page.locator('.table-wrap, pre').all()) {
      if (!await region.evaluate(el => el.scrollWidth > el.clientWidth)) continue;
      assert.equal(await region.getAttribute('tabindex'), '0');
      assert(await region.getAttribute('aria-label'));
      await region.focus();
      await region.press('ArrowRight');
      await page.waitForFunction(el => el.scrollLeft > 0, await region.elementHandle(), {timeout:1500});
    }
  }
  await checkScrollableRegions();
  const mobile = id('mobile-menu-toggle');
  if (await mobile.isVisible()) {
    await mobile.press('Enter');
    assert.equal(await mobile.getAttribute('aria-expanded'),'true');
    await page.keyboard.press('Tab');
    assert(await page.locator('#mobile-nav-drawer a:focus').count());
    await audit(page,file+' navigation '+width);
    await page.keyboard.press('Escape');
    assert(await mobile.evaluate(el => el===document.activeElement));
    await mobile.press('Space');
    await page.locator('#mobile-nav-drawer a').last().focus();
    await page.keyboard.press('Tab');
    assert.equal(await mobile.getAttribute('aria-expanded'),'false');
  }
  if (file==='index.html') {
    const menu=id('hero-download-toggle');
    await menu.click();
    assert(await id('hero-download-menu').isVisible());
    await menu.press('ArrowDown');
    const links = page.locator('#hero-download-menu a');
    await audit(page,file+' downloads '+width);
    for (const [key, index] of [['ArrowUp',-1],['Home',0],['End',-1],['ArrowDown',0]]) {
      await page.keyboard.press(key);
      assert(await links.nth(index).evaluate(el=>el===document.activeElement),key);
    }
    await page.keyboard.press('Escape');
    assert(await menu.evaluate(el => el===document.activeElement));
    for(const name of ['screen','grade']) {
      for(const radio of await page.locator('input[name="'+name+'"]').all()){
        await radio.locator('..').click();
        assert(await radio.isChecked());
      }
    }
    await id('strength').press('ArrowLeft');
    assert.equal(await id('strength').inputValue(),'99');
    for (const action of ['lock','zoom','halo','pointer']){
      const button=id('demo-'+action);
      await button.press('Enter');
      assert.equal(await button.getAttribute('aria-pressed'),'true');
    }
    await id('demo-reset').click();
    assert.equal(await page.locator('#gesture-demo [aria-pressed=true]').count(),0);
    for(const tab of await page.getByRole('tab').all()){
      await tab.click();
      assert.equal(await tab.getAttribute('aria-selected'),'true');
      assert(await id(await tab.getAttribute('aria-controls')).isVisible());
    }
    await page.keyboard.press('Home');
    assert.equal(await id('tab-luts').getAttribute('aria-selected'),'true');
    for (const [key, name] of [['ArrowLeft','eco'],['ArrowRight','luts'],['End','eco'],['ArrowLeft','vision']]) {
      await page.keyboard.press(key);
      assert(await id('tab-'+name).evaluate(el => el === document.activeElement && el.getAttribute('aria-selected') === 'true'));
    }
    await id('performance').scrollIntoViewIfNeeded();
    await page.locator('#performance img').evaluate(el=>el.decode());
    if(process.env.CAMWISP_SHOTS) await id('performance').screenshot({path:'target/preview-'+width+'.png'});
  } else {
    for(const summary of await page.locator('details > summary').all()){
      const open=await summary.evaluate(s=>s.parentElement.open);
      await summary.press('Enter');
      assert.equal(await summary.evaluate(s=>s.parentElement.open),!open);
    }
  }
  await audit(page,file+' after interaction '+width);
  // A new visible button needs a real activation and an outcome assertion above.
  assert.deepEqual(await page.locator('button:visible').evaluateAll(buttons =>
    buttons.filter(b => !window.activated.has(b)).map(b => b.id || b.outerHTML)), []);
  await page.emulateMedia({forcedColors:'active'});
  await page.addStyleTag({content:'html {font-size:200% !important}'});
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),file+' scaled overflow '+width);
  await checkScrollableRegions();
  await audit(page,file+' forced colors and 200% root font '+width);
  assert.deepEqual(errors,[]);
  await page.close();
}

(async()=>{
  const browser=await chromium.launch({channel:process.env.CAMWISP_BROWSER || 'chrome'});
  try{
    for(const width of [320,390,768,1440]) {
      for(const file of ['open.html','index.html','docs.html']) await run(browser,file,width);
    }
  }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
