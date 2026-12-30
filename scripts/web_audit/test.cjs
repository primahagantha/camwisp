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
    const preview = id('signal-preview');
    for (const chapter of [0, 1, 2, 0]) {
      const article = page.locator(`[data-story="${chapter}"]`);
      await article.evaluate(el => el.scrollIntoView({block:'center'}));
      if (await preview.isVisible()) {
        await page.waitForFunction(step => document.getElementById('signal-preview').dataset.step === String(step), chapter);
        await page.waitForFunction(step => getComputedStyle(document.querySelector(`[data-shot="${step}"]`)).opacity === '1', chapter);
        assert.equal(await preview.locator('[aria-current=step]').count(), 1);
      } else {
        assert(await article.locator('.story-inline-link img').isVisible());
      }
    }

    const screen = id('studio-screen');
    const background = id('studio-background');
    for (const mode of ['blur','solid','chroma','image','original']) {
      await background.selectOption(mode);
      assert.equal(await screen.getAttribute('data-background'), mode);
    }
    await background.selectOption('blur');
    await id('studio-blur').press('ArrowRight');
    assert.equal(await screen.evaluate(el => el.style.getPropertyValue('--blur')), '11px');
    await background.selectOption('image');
    await id('studio-file').setInputFiles(resolve('website/media/studio-hero.webp'));
    await page.waitForFunction(() => document.getElementById('custom-backdrop').style.backgroundImage.includes('blob:'));
    await id('studio-file').setInputFiles({name:'invalid.png', mimeType:'image/png', buffer:Buffer.from('invalid')});
    await page.waitForFunction(() => document.getElementById('studio-status').value.startsWith('Could not load'));
    await id('studio-grade').selectOption('mono');
    await id('studio-strength').press('ArrowLeft');
    assert.equal(await screen.evaluate(el => el.style.getPropertyValue('--grade')), 'grayscale(0.99)');
    await page.getByRole('button', {name:'Halo'}).press('Enter');
    assert.equal(await screen.getAttribute('data-overlay'), 'halo');
    await id('studio-framing').press('ArrowRight');
    assert.equal(await screen.evaluate(el => el.style.getPropertyValue('--frame-x')), '1%');
    await id('studio-lock').press('Enter');
    assert.equal(await id('studio-lock').getAttribute('aria-pressed'), 'true');
    assert(await id('studio-framing').isDisabled());
    await id('studio-zoom').press('Enter');
    assert.equal(await screen.getAttribute('data-zoom'), 'true');
    await id('studio-reset').press('Enter');
    assert.equal(await screen.getAttribute('data-zoom'), 'false');
    assert.equal(await screen.evaluate(el => el.style.getPropertyValue('--frame-x')), '0%');
    assert.equal(await id('studio-lock').getAttribute('aria-pressed'), 'false');
    const pointer = page.getByRole('button', {name:'Pointer'});
    await pointer.press('Enter');
    assert.equal(await screen.getAttribute('data-overlay'), 'pointer');
    assert(await id('studio-zoom').isDisabled());
    await pointer.press('Enter');
    assert(await id('studio-zoom').isEnabled());

    const apk = page.locator('.apk-options summary');
    await apk.press('Enter');
    assert(await id('dl-android-arm64').isVisible());
    await apk.press('Enter');
    assert(!(await id('dl-android-arm64').isVisible()));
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

async function checkShortViewport(browser) {
  const page = await browser.newPage({viewport:{width:844,height:390}});
  await page.goto(pathToFileURL(resolve('website/index.html')).href);
  assert(!(await page.locator('#signal-preview').isVisible()));
  assert(await page.getByRole('link', {name:'See the desktop preview'}).isVisible());
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.setViewportSize({width:740,height:320});
  await page.goto(pathToFileURL(resolve('website/docs.html')).href);
  await page.locator('#mobile-menu-toggle').press('Enter');
  const lastLink = page.locator('#mobile-nav-drawer a').last();
  await lastLink.focus();
  assert(await lastLink.evaluate(el => el.getBoundingClientRect().bottom <= innerHeight));
  await page.close();
}

async function checkContinuousStory(browser) {
  const page = await browser.newPage({viewport:{width:1280,height:800},reducedMotion:'no-preference'});
  await page.goto(pathToFileURL(resolve('website/index.html')).href);
  await page.locator('[data-story="1"]').evaluate(el => {
    window.scrollBy(0, el.getBoundingClientRect().top - innerHeight / 2);
  });
  await page.waitForFunction(() => {
    const [first, second] = Array.from(document.querySelectorAll('[data-shot]'),
      shot => Number(getComputedStyle(shot).opacity));
    return first > 0.35 && first < 0.65 && second > 0.35 && second < 0.65;
  });
  await page.close();
}

(async()=>{
  const browser=await chromium.launch({
    channel:process.env.CAMWISP_BROWSER || 'chrome',
    args:['--allow-file-access-from-files']
  });
  try{
    for(const width of [320,390,620,768,820,1024,1440,1920]) {
      for(const file of ['open.html','index.html','docs.html']) await run(browser,file,width);
    }
    await checkShortViewport(browser);
    await checkContinuousStory(browser);
  }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
