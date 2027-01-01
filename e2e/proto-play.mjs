// PROTOTYPE (#179): plays a variant through and takes pictures.
// node proto-play.mjs <A|B|C|D> <phone|desktop> <outdir>
import { chromium } from '@playwright/test';
const [which, device, out, tag = ''] = process.argv.slice(2); // tag "detour": try the other option first
const viewport = { phone: { width: 390, height: 844 }, small: { width: 320, height: 640 }, side: { width: 844, height: 390 }, tablet: { width: 768, height: 1024 } }[device] ?? { width: 1280, height: 800 };
const browser = await chromium.launch();
const page = await browser.newPage({ viewport });
page.setDefaultTimeout(5000);
const problems = [];
page.on('pageerror', (e) => problems.push(`error ${e.message}`));
page.on('console', (m) => ['error', 'warning'].includes(m.type()) && !/integrity/.test(m.text()) && problems.push(m.text().slice(0, 300)));
const shot = (n) => page.screenshot({ path: `${out}/${which}${tag}-${device}-${n}.png` });
const wait = (ms = 80) => page.waitForTimeout(ms);
const coach = page.locator('.coach:visible');
const say = async (n) => console.log(`[${n}]`, (await coach.innerText()).replace(/\s*\n+\s*/g, ' | '));
const marked = page.locator('.cand[data-cross=true][data-status=candidate]:visible');
const hideAll = async () => { for (let i = 0; i < 14 && await marked.count(); i += 1) { await marked.first().click({ button: 'right' }); await wait(60); } };
const openLit = async () => { await page.locator('.clue[data-lit=true]:visible .clue-btn').click(); await wait(150); };
const strip = (s) => s.replace(/\s/g, '');
const pick = async (sel, test) => {
  for (const b of await page.locator(`${sel}:visible`).all()) if (test(strip(await b.innerText()))) { await b.click(); await wait(200); return; }
  throw new Error(`no ${sel} to pick`);
};
try {
  await page.goto(which === 'D' ? 'http://127.0.0.1:8082/' : `http://127.0.0.1:8082/?tutorial=${which}`);
  await page.locator(({ C: '#dock-hint', D: '.learn-card' })[which] ?? '.coach').first().waitFor({ timeout: 8000 });
  await wait(300);
  await shot('start');
  if (which === 'C') {
    const hint = page.locator('#dock-hint'); const line = page.locator('.hint-line');
    const box = () => page.locator('.board').first().boundingBox();
    const before = await box();
    console.log('quiet at start:', !await line.isVisible());
    let end = false; const seen = {}; let tries = tag ? 1 : 0;
    for (let i = 0; i < 90 && !end; i += 1) {
      if (await page.locator('.status-text').count()) { console.log('status:', await page.locator('.status-text').innerText()); end = true; break; }
      await hint.click(); await wait(120);
      const first = strip(await line.innerText());
      if (!seen[first]) { seen[first] = 1; console.log('hint:', await line.innerText()); await shot(`hint${Object.keys(seen).length}`); }
      const finishPath = async (how) => { await page.locator('#trial-start:visible').click(); await wait(); await page.locator(`${how}:visible`).click(); await wait(200); };
      if (/deadend/.test(first)) { await finishPath('#trial-discard'); await openLit(); await page.locator('.branch-cross:visible').nth(tries % 2).click(); await wait(200); tries = 0; continue; }
      if (/Everythingfits/.test(first)) { await finishPath('#trial-keep'); continue; }
      if (/provesnothing/.test(first)) { await finishPath('#trial-discard'); tries += 1; continue; }
      if (/No(clue|hint)/.test(first)) {
        await hint.click(); await wait(120); console.log('how:', (await line.innerText()).split('\n')[0]); await shot('fork');
        if (/Nohint/.test(first)) break;
        await openLit(); await page.locator('.branch-try:visible').nth(tries % 2).click(); await wait(200); continue;
      }
      if (await marked.count()) console.log('SPOILED: tiles shown on first press');
      await hint.click(); await wait(120);
      if (i < 3) { console.log('tiles:', (await line.innerText()).replace(/\n+/g, ' | '), 'focus', await page.evaluate(() => document.activeElement?.id)); await shot(`tiles${i}`); console.log('first mark in view:', await marked.first().evaluate((e) => { const r = e.getBoundingClientRect(); return e.contains(document.elementFromPoint(r.right - 4, r.bottom - 4)); })); const now = await box(); console.log('board moved:', now.y !== before.y || now.height !== before.height); }
      if (i === 0) { await page.locator('.hint-close').click(); await wait(); console.log('closed:', !await line.isVisible(), 'marks left:', await marked.count()); continue; }
      const n = await marked.count(); if (!n) { console.log('NO TILES'); break; }
      await hideAll(); await wait(60);
      if (i === 1) console.log('closes itself:', !await line.isVisible());
    }
    await shot('end'); console.log(end ? 'FINISHED' : 'NOT FINISHED');
  } else if (which === 'D') {
    console.log('welcome:', strip(await page.locator('.learn-card').innerText()));
    await page.goto('http://127.0.0.1:8082/?tutorial=C');
    await page.locator('.clue:visible').first().waitFor();
    await page.locator('.cand[data-status=candidate]').first().click({ button: 'right' }); await wait(150);
    const board = () => page.locator('.cand').evaluateAll((c) => c.map((x) => x.dataset.status).join());
    const before = await board();
    await page.locator('.clue:visible .clue-btn').first().click();
    await page.locator('.explain:visible').click(); await wait(200); await shot('explain');
    await page.locator('#practice-topic').click(); await wait(300); await shot('practice');
    console.log('focus:', await page.evaluate(() => document.activeElement?.id)); await say('practice');
    await hideAll(); await page.locator('#drill-next').click(); await wait();
    await page.locator('#practice-back').click(); await wait(200);
    console.log('puzzle unchanged:', before === await board(), 'visible:', await page.locator('.clue:visible').count() > 0);
    await page.locator('#menu-button').click(); await page.locator('.menu button', { hasText: 'How to play' }).click(); await wait(200);
    await shot('help'); console.log('practice buttons:', await page.locator('.topic .practice-go').count());
    await page.locator('.topic .practice-go').last().click(); await wait(200); await say('from help');
    await page.locator('#practice-back').click(); await wait(200);
    console.log('back on help:', await page.locator('.topic').count() > 0);
  } else {
    let step = 0; let last = ''; let detours = tag ? 1 : 0; let picks = 0; let end = false;
    for (let i = 0; i < 200 && !end; i += 1) {
      const h = await coach.locator('h2').innerText();
      const at = `${await page.locator('.drill-chapters [aria-current]').allInnerTexts()}${await page.locator('.drill-dot[data-state=done]').count()}`;
      const key = `${h}${at}${await coach.locator('.coach-sentence').allInnerTexts()}`;
      if (key !== last) { step += 1; last = key; await say(`${step} ${at}`); await shot(String(step).padStart(2, '0')); }
      if (/You solved it|every kind of clue/.test(h)) { end = true; break; }
      const stage = await coach.getAttribute('data-stage');
      const foot = page.locator('.drill-foot .coach-more');
      if (which === 'B' && await foot.count()) { picks = 0; await foot.first().click(); await wait(); continue; }
      const choices = page.locator('.compare-pick');
      if (await choices.count()) { // every answer in turn, until one is right
        await choices.nth(picks).click(); picks += 1; await wait(150);
        console.log('  picked', picks, await page.locator('.drill-foot .coach-said').innerText());
        if (await foot.count()) { await say('right'); await shot(`${step}-right`); }
        continue;
      }
      if (stage === 'suppose') {
        await openLit(); await shot('trymenu');
        await page.locator('.branch-try:visible').nth(detours % 2).click(); await wait(200);
        detours += 1; continue;
      }
      if (['dead', 'loose', 'fits'].includes(stage)) { await page.locator('#trial-start:visible').click(); await wait(); await shot('finish'); await page.locator(stage === 'fits' ? '#trial-keep:visible' : '#trial-discard:visible').click(); await wait(200); continue; }
      if (stage === 'cross' || stage === 'unproved') {
        // Cross out the wrong option first, to see it corrected.
        const lose = await page.evaluate(() => window.protoLose);
        await openLit();
        const b = page.locator('.branch-cross:visible');
        if (stage === 'cross' && !lose) { await page.evaluate(() => { window.protoLose = 1; }); await b.last().click(); } else if (stage === 'unproved') await pick('.branch-cross', (s) => s.startsWith('Bringback')); else await b.first().click();
        await wait(200); continue;
      }
      if (await marked.count()) { await marked.first().click({ button: 'right' }); await wait(60); continue; }
      const more = page.getByRole('button', { name: /^(Which clue\?|Show me)$/ });
      if (!(await more.count())) { console.log('STUCK'); await shot('stuck'); break; }
      await more.first().click(); await wait();
    }
    console.log(end ? 'FINISHED' : 'NOT FINISHED');
  }
} catch (e) { console.log('FAILED', e.message.slice(0, 500)); await shot("failed").catch(() => console.log("page frozen")); }
console.log('problems', [...new Set(problems)]);
await browser.close();
