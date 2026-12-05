import { downloadAll, expect, test, type Page, texts } from './fixtures';
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const SHOTS = join(process.cwd(), '..', 'docs', 'screenshots');
mkdirSync(SHOTS, { recursive: true });
const shot = (page: Page, name: string) => page.screenshot({ path: join(SHOTS, `${name}.png`) });

/** The core pack has the `curriculum` table (the pipeline's, or scripts/e2e-curriculum.py's sample rows in local data). */
const HAS_CURRICULUM = (() => {
  try {
    const m = JSON.parse(readFileSync(join(process.cwd(), 'public', 'data', 'manifest.json'), 'utf8'));
    return (m.packs?.find((p: { id: string }) => p.id === 'core')?.counts?.curriculum ?? 0) > 0;
  } catch { return false; }
})();

const pager = (page: Page) => page.getByRole('region', { name: /^Today/ });
const slides = (page: Page) => pager(page).getByRole('group', { name: /^\d of \d$/ }).filter({ has: page.locator('.today-card') });
const titles = (page: Page) => texts(page.locator('.today-card .card-hw .hangul'));
const kinds = (page: Page) => page.locator('.today-card').evaluateAll((els) => els.map((e) => e.getAttribute('data-kind')));
/** The page the track rests on, and moving to one (as a swipe would). */
const curPage = (page: Page) => page.locator('.car-track').first().evaluate((t) => Math.round(t.scrollLeft / t.clientWidth));
const goPage = (page: Page, i: number) => page.locator('.car-track').first().evaluate((t, i) => t.scrollTo({ left: i * t.clientWidth }), i);
const onPage = async (page: Page, i: number) => (await curPage(page)) === i;
/** Every card header fits on one line: nothing overflows it and the save star stays inside the card. */
const headsFit = (page: Page, scope = '') => page.locator(`${scope} .today-card`).evaluateAll((cards) => cards.map((c) => {
  const head = c.querySelector('.card-head') as HTMLElement, star = head.querySelector('.save-btn') as HTMLElement;
  const ok = head.scrollWidth <= head.clientWidth + 1 && star.getBoundingClientRect().right <= c.getBoundingClientRect().right - 2;
  return ok ? '' : `${c.getAttribute('data-kind')}: ${head.innerText.replace(/\s+/g, ' ')}`;
}).filter(Boolean));
const dateRe = /^Today\s*·\s*\d{1,2} [A-Z][a-z]{2}$/;

test('home: one framed card per page, six tabs, search bar only on the Search tab', async ({ page }) => {
  test.setTimeout(600_000);
  await page.goto('/');
  await downloadAll(page);
  await page.getByRole('link', { name: 'Settings' }).click();
  await page.getByRole('radio', { name: 'Light' }).click();
  await page.goto('/#/');

  // ---- the app opens on the Home tab, first of six; no search bar, no Recent block ----
  const nav = page.getByRole('navigation', { name: 'Main' });
  await expect(nav.getByRole('link')).toHaveText(['Home', 'Search', 'Reader', 'Games', 'Lists', 'Settings']);
  await expect(nav.getByRole('link', { name: 'Home' })).toHaveAttribute('aria-current', 'page');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(dateRe);
  await expect(page.getByRole('searchbox', { name: 'Search' })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Recent' })).toHaveCount(0);
  for (const l of await nav.getByRole('link').all()) {   // all six labels fit (none is cut off)
    const fits = await l.locator('span').evaluate((s) => s.scrollWidth <= s.clientWidth + 1 && s.getBoundingClientRect().right <= (s.closest('a') as HTMLElement).getBoundingClientRect().right + 1);
    expect(fits).toBe(true);
  }
  await nav.screenshot({ path: join(SHOTS, 'tabbar-phone.png') });

  // ---- pages: a proverb, a 성어, then 3 words, 2 grammar patterns (7 with a curriculum table, else the two idioms) ----
  await expect(pager(page)).toBeVisible();
  const n = HAS_CURRICULUM ? 7 : 2;
  await expect(slides(page)).toHaveCount(n);
  expect(await kinds(page)).toEqual(['proverb', 'seongeo', ...(HAS_CURRICULUM ? ['word', 'word', 'word', 'grammar', 'grammar'] : [])]);
  const idiom = page.locator('.today-card[data-kind=proverb]');
  await expect(idiom.locator('.card-kind')).toHaveText('Proverb 속담');
  await expect(page.locator('.today-card[data-kind=seongeo] .card-kind')).toHaveText('Four-character idiom 성어');
  await expect(idiom.locator('.card-kind')).toHaveJSProperty('innerText', '속담');   // a phone card shows the short Korean label
  await expect(idiom.locator('.cur-lvl')).toHaveCount(0);           // idioms have no curriculum level
  await expect(idiom.locator('.card-gloss')).not.toBeEmpty();
  for (const t of await titles(page)) expect(t).not.toMatch(/[∼~…]/);   // fixed expressions, never a frame with a slot
  // the whole entry is inside the card (no "Open entry"): the dictionary's senses with their examples
  await expect(idiom.locator('.entry-inline .sense').first()).toBeVisible();
  await expect(idiom.locator('.entry-inline .ex-ko').first()).toBeAttached();
  await expect(page.getByRole('link', { name: 'Open entry' })).toHaveCount(0);
  // the card sits inside the page with margins
  const cb = (await idiom.boundingBox())!;
  expect(cb.x).toBeGreaterThanOrEqual(12);
  // the first page fills the space between header and tab bar
  const track = pager(page).locator('.car-track');
  const tb = (await track.boundingBox())!, hb = (await page.locator('.topbar').first().boundingBox())!, nb = (await nav.boundingBox())!;
  expect(tb.y).toBeLessThanOrEqual(hb.y + hb.height + 1);
  expect(tb.y + tb.height).toBeLessThanOrEqual(nb.y + 1);
  expect(tb.height).toBeGreaterThan(400);
  await page.waitForTimeout(300);
  await shot(page, 'home-phone-idiom');

  if (!HAS_CURRICULUM) {   // current packs: no placeholder pages, no pager controls
    await expect(pager(page).getByRole('button', { name: /^\d of \d$/ })).toHaveCount(0);
    await shot(page, 'home-phone');
  } else {
    for (let i = 0; i < 7; i++) await expect(pager(page).getByRole('group', { name: `${i + 1} of 7` }).first()).toBeAttached();
    // level labels name the curriculum, never plain "TOPIK n"
    const lv = page.locator('.today-card .cur-lvl');
    await expect(lv).toHaveCount(5);
    for (const t of await texts(lv)) expect(t).toMatch(/^[456]급 · 표준 교육과정$/);
    await expect(lv.first()).toHaveAttribute('title', /^National standard Korean curriculum level [456] \(≈ TOPIK [456]\)$/);
    expect(await pager(page).innerText()).not.toMatch(/TOPIK/);

    const first = await titles(page);
    // no pager buttons under the cards: each card's header says where it is ("1 / 7"); keys and swipes move
    await expect(pager(page).getByRole('button', { name: /^(Previous|Next) page$|^\d of 7$/ })).toHaveCount(0);
    expect(await headsFit(page)).toEqual([]);
    expect(await texts(page.locator('.today-card .card-n'))).toEqual(['1 / 7', '2 / 7', '3 / 7', '4 / 7', '5 / 7', '6 / 7', '7 / 7']);
    await expect(onPage(page, 0)).resolves.toBe(true);
    await pager(page).locator('.car-track').focus();
    await page.keyboard.press('ArrowRight');
    await expect.poll(() => curPage(page)).toBe(1);
    // the 성어 page: from "All learner 성어", four syllables, the whole entry inside
    const sg = page.locator('.today-card[data-kind=seongeo]');
    await expect(sg).toBeInViewport({ ratio: 0.9 });
    expect([...(await sg.locator('.card-hw .hangul').innerText()).trim()]).toHaveLength(4);
    // and its four hanja under the headword (like a word card)
    expect([...(await sg.locator('.card-sub .hanja').first().innerText()).trim()]).toHaveLength(4);
    await expect(sg.locator('.entry-inline .sense').first()).toBeVisible();
    await page.waitForTimeout(400);
    await shot(page, 'home-phone-seongeo');
    // a word page: badge, headword, gloss, then the whole entry (every dictionary, all senses)
    await goPage(page, 2);
    await expect.poll(() => curPage(page)).toBe(2);
    const w = page.locator('.today-card[data-kind=word]').first();
    await expect(w.locator('.card-gloss')).not.toBeEmpty();
    await expect(w.locator('.card-kind')).toHaveText('Word 단어');
    await expect(w.locator('.entry-inline details.dict').first()).toBeVisible();
    await expect(w.locator('.entry-inline .sense').first()).toBeVisible();
    // every card's header strip is one line: kind, level, star
    for (const c of await page.locator('.today-card .card-head').all()) expect((await c.boundingBox())!.height).toBeLessThan(60);
    await page.waitForTimeout(400);
    await shot(page, 'home-phone');
    // the card body scrolls vertically (the header strip stays), and the page stays the same one
    const body = w.locator('.card-body');
    const head0 = (await w.locator('.card-head').boundingBox())!.y;
    expect(await body.evaluate((b) => b.scrollHeight > b.clientHeight)).toBe(true);
    const bb = (await body.boundingBox())!;
    await page.mouse.move(bb.x + bb.width / 2, bb.y + bb.height / 2);
    await page.mouse.wheel(0, 600);
    await expect.poll(() => body.evaluate((b) => b.scrollTop)).toBeGreaterThan(100);
    expect((await w.locator('.card-head').boundingBox())!.y).toBe(head0);
    await expect.poll(() => curPage(page)).toBe(2);
    await page.waitForTimeout(300);
    await shot(page, 'home-phone-scrolled');
    await body.evaluate((b) => b.scrollTo(0, 0));
    await goPage(page, 5);
    await expect.poll(() => curPage(page)).toBe(5);
    await expect(page.locator('.today-card[data-kind=grammar]').first()).toBeInViewport({ ratio: 0.9 });
    const g = page.locator('.today-card[data-kind=grammar]').first();
    await expect(g.locator('.card-gloss')).not.toBeEmpty();
    // a grammar card carries the grammar lesson, as the entry page does; scrolled to it the header stays
    const lesson = g.getByTestId('lesson').first();
    await expect(lesson).toBeAttached();
    await g.locator('.card-body').evaluate((b) => {
      const l = b.querySelector('[data-testid=lesson]') as HTMLElement;
      b.scrollTo(0, l.getBoundingClientRect().top - b.getBoundingClientRect().top + b.scrollTop - 12);
    });
    await expect(lesson).toBeInViewport();
    await expect(g.locator('.card-head')).toBeInViewport();
    await page.waitForTimeout(600);
    await shot(page, 'home-phone-grammar');
    await goPage(page, 6);
    await expect.poll(() => curPage(page)).toBe(6);
    await page.keyboard.press('ArrowRight');   // the last page simply ends
    await page.waitForTimeout(300);
    expect(await curPage(page)).toBe(6);
    await track.focus();
    await page.keyboard.press('ArrowLeft');
    await expect.poll(() => curPage(page)).toBe(5);
    await page.keyboard.press('ArrowRight');
    await expect.poll(() => curPage(page)).toBe(6);
    // mouse drag (touch swipes natively; a desktop pointer drags the track)
    await goPage(page, 0);
    await expect.poll(() => curPage(page)).toBe(0);
    const box = (await track.boundingBox())!;
    await page.mouse.move(box.x + box.width - 30, box.y + 200);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width - 120, box.y + 200, { steps: 6 });
    await page.mouse.move(box.x + 20, box.y + 200, { steps: 6 });
    await page.mouse.up();
    await expect.poll(() => curPage(page)).toBe(1);
    expect(page.url()).not.toMatch(/#\/(entry|word)\//);   // a drag is not a tap

    // ---- the save star ----
    const star = w.getByRole('button', { name: /^Save to / });
    await star.click();
    await expect(w.getByRole('button', { name: /^Remove from / })).toBeVisible();
    await w.getByRole('button', { name: /^Remove from / }).click();

    // ---- the headword opens the entry page; Back returns to Home, again on page 1 ----
    await goPage(page, 2);
    await expect.poll(() => curPage(page)).toBe(2);
    await w.locator('.card-link').click();
    await expect(page).toHaveURL(/#\/entry\//);
    await expect(page.locator('h1')).toContainText(first[2]);
    await expect(nav.getByRole('link', { name: 'Home' })).toHaveAttribute('aria-current', 'page');
    await page.goBack();
    await expect(pager(page)).toBeVisible();
    await expect(page).toHaveURL(/#\/$/);
    await expect.poll(() => curPage(page)).toBe(0);

    // ---- the same pages for the same date, others on other dates ----
    await page.clock.setFixedTime(new Date(2026, 2, 5, 12, 0, 0));
    await page.reload();
    await expect(slides(page)).toHaveCount(7);
    const mar5 = await titles(page);
    await page.clock.setFixedTime(new Date(2026, 2, 5, 23, 59, 0));
    await page.reload();
    await expect(slides(page)).toHaveCount(7);
    expect(await titles(page)).toEqual(mar5);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today · 5 Mar');
    await page.clock.setFixedTime(new Date(2026, 2, 6, 0, 1, 0));
    await page.reload();
    await expect(slides(page)).toHaveCount(7);
    expect(await titles(page)).not.toEqual(mar5);
    await page.clock.resume();
  }

  // ---- the Search tab: Recent only, search bar low on the screen with a gap above the tab bar ----
  await nav.getByRole('link', { name: 'Search' }).click();
  await expect(page.getByRole('heading', { name: 'Recent' })).toBeVisible();
  await expect(pager(page)).toHaveCount(0);
  const bar = page.getByRole('searchbox', { name: 'Search' });
  const vh = page.viewportSize()!.height;
  const barGap = async () => {
    const bb = (await page.locator('form.searchbar').boundingBox())!, nb2 = (await nav.boundingBox())!;
    expect(bb.y).toBeGreaterThan(vh * 0.7);              // lower part of the screen
    const gap = nb2.y - (bb.y + bb.height);              // above the tab bar, not under it or flush on it
    expect(gap).toBeGreaterThanOrEqual(12);
    expect(gap).toBeLessThanOrEqual(20);
  };
  await barGap();
  await page.waitForTimeout(300);
  await shot(page, 'search-phone');
  await bar.fill('학교');
  await expect(page.locator('.row .hw', { hasText: '학교' }).first()).toBeVisible();
  await barGap();                                        // the results list keeps it
  await page.waitForTimeout(300);
  await shot(page, 'search-phone-results');
  // ---- a status bar over the WebView (Android edge to edge): no screen puts content under it ----
  // (the owner's phone: the first result sat under the clock once the search bar moved to the bottom)
  await page.evaluate(() => document.documentElement.style.setProperty('--safe-area-inset-top', '30px'));
  const firstTop = async (sel: string) => (await page.locator(sel).first().boundingBox())!.y;
  expect(await firstTop('.row')).toBeGreaterThanOrEqual(30);
  await page.locator('main').evaluate((m) => m.scrollTo(0, 400));
  await expect(page.locator('.status-pad')).toHaveCSS('height', '30px');   // a solid strip: rows scroll under it, not under the clock
  await shot(page, 'search-phone-statusbar');
  await page.locator('main').evaluate((m) => m.scrollTo(0, 0));
  // the highest piece of visible text on the screen (whatever the tab shows) starts below the status bar
  const textTop = () => page.evaluate(() => {
    let top = Infinity;
    const w = document.createTreeWalker(document.querySelector('.app')!, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      if (!n.textContent?.trim()) continue;
      const r = document.createRange(); r.selectNodeContents(n);
      for (const b of r.getClientRects()) if (b.height > 0 && b.bottom > 0) top = Math.min(top, b.top);
    }
    return top;
  });
  for (const tab of ['Lists', 'Settings', 'Reader', 'Games', 'Home']) {
    await nav.getByRole('link', { name: tab }).click();
    await expect(nav.getByRole('link', { name: tab })).toHaveAttribute('aria-current', 'page');
    await page.waitForTimeout(300);
    expect(await textTop(), tab).toBeGreaterThanOrEqual(30);
  }
  await nav.getByRole('link', { name: 'Search' }).click();
  await expect(page.locator('.row').first()).toBeVisible();
  expect(await firstTop('.row')).toBeGreaterThanOrEqual(30);
  await page.evaluate(() => document.documentElement.style.removeProperty('--safe-area-inset-top'));
  // a keyboard shrinks the viewport: the bar stays whole, right above it, and the tab bar gets out of the way
  await bar.focus();
  await page.setViewportSize({ width: 390, height: 500 });
  await page.waitForTimeout(300);
  const kb = (await bar.boundingBox())!;
  expect(kb.y).toBeGreaterThanOrEqual(0);
  expect(kb.y + kb.height).toBeLessThanOrEqual(500);
  expect(kb.y + kb.height).toBeGreaterThan(500 - 80);  // sits at the bottom edge of what is left
  await expect(nav).toBeHidden();
  await shot(page, 'search-phone-keyboard');
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(nav).toBeVisible();
  // ---- no search bar anywhere else: an entry (even one opened from the results), Lists, Settings, Home ----
  await bar.blur();
  await page.locator('a.row', { has: page.locator('.hw', { hasText: '학교' }) }).first().click();
  await expect(page).toHaveURL(/#\/(entry|word)\//);
  await expect(page.locator('h1')).toContainText('학교');
  await expect(bar).toHaveCount(0);
  await expect(nav.getByRole('link', { name: 'Search' })).toHaveAttribute('aria-current', 'page');
  await nav.getByRole('link', { name: 'Search' }).click();     // the Search tab brings the results (and the bar) back
  await expect(page).toHaveURL(/q=/);
  await expect(bar).toHaveValue('학교');
  await bar.fill('');
  await expect(page.getByRole('heading', { name: 'Recent' })).toBeVisible();
  for (const tab of ['Lists', 'Settings', 'Reader', 'Games', 'Home']) {
    await nav.getByRole('link', { name: tab }).click();
    await expect(nav.getByRole('link', { name: tab })).toHaveAttribute('aria-current', 'page');
    await expect(bar).toHaveCount(0);
  }
  await expect(pager(page)).toBeVisible();
});

test('home: iPad two-pane and dark mode screenshots', async ({ page }) => {
  test.setTimeout(600_000);
  await page.setViewportSize({ width: 1180, height: 820 });
  await page.goto('/');
  await downloadAll(page);
  await page.getByRole('link', { name: 'Settings' }).click();
  await page.getByRole('radio', { name: 'Light' }).click();
  await page.getByRole('link', { name: 'Home' }).click();
  // Home fills the screen beside the tab rail (no side pane, no empty "Pick a card" panel): one card per screen, centred
  await expect(page.locator('.pane-left')).toHaveCount(0);
  await expect(page.locator('.pane-right.home-full').getByRole('heading', { level: 1 })).toHaveText(dateRe);
  await expect(page.locator('.today-card[data-kind=proverb]')).toBeVisible();
  const [c1, c2] = await page.locator('.today-card').evaluateAll((els) => els.slice(0, 2).map((e) => e.getBoundingClientRect().toJSON()));
  expect(c1.width).toBe(760);                                 // centred at a readable width, not stretched
  expect(Math.abs(c1.left + c1.width / 2 - (await page.locator('.pane-right').evaluate((e) => { const r = e.getBoundingClientRect(); return r.left + r.width / 2; })))).toBeLessThan(2);
  if (HAS_CURRICULUM) {
    expect(c2.left).toBeGreaterThanOrEqual(1180);             // the next card is off screen
    await expect(page.locator('.today-card .card-n').first()).toHaveText('1 / 7');
  }
  expect(await headsFit(page, '.pane-right')).toEqual([]);
  await page.waitForTimeout(800);
  await shot(page, 'home-ipad');
  await page.setViewportSize({ width: 820, height: 1180 });   // portrait: one card, full width
  await page.waitForTimeout(500);
  const p1 = await page.locator('.today-card').first().evaluate((e) => e.getBoundingClientRect().width);
  expect(p1).toBeGreaterThan(560);
  await shot(page, 'home-ipad-portrait');
  await page.setViewportSize({ width: 1180, height: 820 });
  await page.waitForTimeout(300);
  // a card opens its entry in the right pane; Home then sits in the left pane beside it
  await page.locator('.today-card .card-link').first().click();
  await expect(page.locator('.pane-right h1')).toBeVisible();
  await expect(page.locator('.pane-left .today-card').first()).toBeVisible();
  await expect(page.getByRole('link', { name: 'Home' })).toHaveAttribute('aria-current', 'page');
  // Search tab: Recent only, search bar stays at the top of the left pane
  await page.getByRole('link', { name: 'Search' }).click();
  await expect(page.locator('.pane-left').getByRole('heading', { name: 'Recent' })).toBeVisible();
  await expect(page.locator('.pane-left .today-card')).toHaveCount(0);
  const sb = (await page.locator('.pane-left').getByRole('searchbox', { name: 'Search' }).boundingBox())!;
  expect(sb.y).toBeLessThan(120);
  await page.waitForTimeout(300);
  await shot(page, 'search-ipad');

  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/#/settings');
  await page.getByRole('radio', { name: 'Dark' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.goto('/#/');
  await expect(page.locator('.today-card[data-kind=proverb]')).toBeVisible();
  if (HAS_CURRICULUM) {
    await goPage(page, 1);
    await expect.poll(() => curPage(page)).toBe(1);
  }
  await page.waitForTimeout(500);
  await shot(page, 'home-dark');
});
