// PROTOTYPE (#179): plays a variant through and takes pictures.
import { chromium } from '@playwright/test';
const [which, device, out] = process.argv.slice(2);
const viewport = device === 'phone' ? { width: 390, height: 844 } : { width: 1280, height: 800 };
const browser = await chromium.launch();
const page = await browser.newPage({ viewport });
page.setDefaultTimeout(5000);
const problems = [];
page.on('pageerror', (e) => problems.push(`error ${e.message}`));
page.on('console', (m) => ['error', 'warning'].includes(m.type()) && problems.push(m.text().slice(0, 300)));
const shot = (n) => page.screenshot({ path: `${out}/${which}-${device}-${n}.png` });
const coach = () => page.locator('.coach').innerText();
const say = async (n) => console.log(`[${n}]`, (await coach()).replace(/\s*\n+\s*/g, ' | '));
try {
  await page.goto(`http://127.0.0.1:8082/?tutorial=${which}`);
  await page.locator('.coach').waitFor({ timeout: 20000 });
  await page.waitForTimeout(300);
  await shot('start'); await say('start');
  const faded = page.locator('.cand[data-faded=true][data-status=candidate]');
  if (which === 'C') {
    await page.locator('.clue:visible .clue-btn').first().click(); await page.waitForTimeout(200);
    await say('tapped'); await shot('tapped');
    await page.keyboard.press('Escape');
    if (await page.getByRole('button', { name: 'Got it' }).count()) await page.getByRole('button', { name: 'Got it' }).click();
    await page.getByRole('button', { name: "I'm stuck" }).click(); await say('stuck');
    await page.getByRole('button', { name: 'Show me' }).click(); await page.waitForTimeout(200);
    await say('shown'); await shot('shown');
    for (let i = 0; i < 12 && await faded.count(); i += 1) { await faded.first().click({ button: 'right' }); await page.waitForTimeout(60); }
    await say('done'); await shot('done');
  } else {
    if (which === 'A') {
      const wrong = page.locator('.cand[data-lit=true][data-faded=false][data-status=candidate]').first();
      await wrong.click({ button: 'right' }); await page.waitForTimeout(150); await say('unproved hide'); await shot('unproved');
    }
    let step = 0; let last = '';
    for (let i = 0; i < 120; i += 1) {
      const h = await page.locator('.coach h2').innerText();
      const key = `${h}${await page.locator('.drill-dot[data-state=done]').count()}${await page.locator('.coach-sentence').allInnerTexts()}`;
      if (key !== last) { step += 1; last = key; await say(step); if (step <= 12) await shot(step); }
      if (/You solved it|You know three/.test(h)) break;
      const next = page.locator('#drill-next');
      if (await next.count()) { console.log('   said:', await page.locator('.coach-said').innerText()); await next.click(); await page.waitForTimeout(80); continue; }
      if (await faded.count()) { await faded.first().click({ button: 'right' }); await page.waitForTimeout(80); continue; }
      const more = page.getByRole('button', { name: /^(Which clue\?|Show me)$/ });
      if (!(await more.count())) { console.log('STUCK'); await shot('stuckbug'); break; }
      await more.first().click(); await page.waitForTimeout(80);
    }
    await shot('end');
  }
} catch (e) { console.log('FAILED', e.message.slice(0, 500)); await shot('failed'); }
console.log('problems', problems);
await browser.close();
