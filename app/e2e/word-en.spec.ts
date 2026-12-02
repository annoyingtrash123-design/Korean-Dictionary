import { downloadAll, expect, test } from './fixtures';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

/** Reviewed AI English for 표준국어대사전 meanings that had none (pipeline/data/word_en.tsv): English search now finds
 *  them, and the entry labels the English as AI (CLAUDE.md: AI-written content is always labelled). Needs packs built
 *  with the overlay (manifest count `word_en`); older local data skips. */
const WORD_EN = (() => {
  try {
    const m = JSON.parse(readFileSync(join(process.cwd(), 'public', 'data', 'manifest.json'), 'utf8'));
    return (m.packs?.find((p: { id: string }) => p.id === 'core')?.counts?.word_en ?? 0) > 0;
  } catch { return false; }
})();

test('English search finds 선물 先物 "futures" with an AI-labelled gloss (phone + iPad)', async ({ page }) => {
  test.skip(!WORD_EN, 'packs built before the word_en overlay');
  test.setTimeout(300_000);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  await downloadAll(page);
  await page.getByRole('searchbox', { name: 'Search' }).fill('futures');
  const row = page.locator('.row', { has: page.locator('.hw', { hasText: /^선물$/ }) }).filter({ hasText: 'futures (finance)' }).first();
  await expect(row).toBeVisible();
  await expect(row.locator('.hanja')).toHaveText('先物');
  await page.waitForTimeout(300);
  await page.screenshot({ path: '../docs/screenshots/word-en-search-phone.png' });
  await row.click();
  await expect(page.locator('h1')).toContainText('선물');
  const gloss = page.locator('.gloss', { hasText: 'futures (finance)' }).first();
  await expect(gloss).toBeVisible();
  const chip = gloss.locator('xpath=following-sibling::span[contains(@class,"chip-ai")]').first();
  await expect(chip).toHaveText('AI');
  await expect(chip).toHaveAttribute('aria-label', 'English written by AI (reviewed)');
  // stdict's own Korean definition stays with it
  await expect(page.getByText('장래의 일정한 시기에 현품을 넘겨준다는 조건으로').first()).toBeVisible();
  // a word, not an idiom: its own heading
  await expect(page.getByText('한뿌리 English notes (AI-assisted)', { exact: false }).first()).toBeVisible();
  await expect(page.getByText(/idiom notes/i)).toHaveCount(0);
  // its own reviewed AI example sentence (word_en_examples.tsv), both lines labelled AI
  const ex = page.locator('.ex', { hasText: '원유 선물을' }).first();
  await expect(ex).toBeVisible();
  await expect(ex.locator('.ex-en')).toContainText('crude oil futures');
  await expect(ex.locator('.chip-ai').first()).toBeVisible();
  await ex.scrollIntoViewIfNeeded();
  await page.screenshot({ path: '../docs/screenshots/word-en-entry-phone.png' });
  await page.setViewportSize({ width: 1180, height: 820 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: '../docs/screenshots/word-en-entry-ipad.png' });
});

/** The Sents tab searches by spelling; for a spelling with several meanings each meaning keeps its own sentences
 *  (the owner's report: 선물 先物 "futures" listed the 선물 膳物 "present" sentences; the matching by English is unit-
 *  tested in lib/sentence-sense.test.ts). 사과: 沙果 apple is the common meaning and shows the sentences; 謝過 apology
 *  shows only those whose English fits, and folds the ones it cannot place under "could be another meaning". */
test('Sents keeps homographs apart by reviewed meaning tags: 사과 沙果 apple vs 謝過 apology, 수도 (phone + iPad)', async ({ page }) => {
  test.setTimeout(300_000);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  await downloadAll(page);
  const open = async (hanja: string) => {
    await page.goto('/#/search?q=사과');
    await page.locator('.row', { has: page.locator('.hanja', { hasText: hanja }) }).first().click();
    await expect(page.locator('h1')).toContainText('사과');
    await page.getByRole('tab', { name: 'Sents', exact: true }).click();
  };
  await open('謝過');
  // reviewed meaning tags (sentence_meanings.tsv) place the untranslated krdict sentences: apologies, never apples
  const main = page.locator('.sents > ol .ex-ko');
  await expect(main.first()).toBeVisible({ timeout: 20_000 });
  const ko = await main.allTextContents();
  expect(ko.length).toBeGreaterThanOrEqual(5);
  expect(ko.some((t) => /사과(를|하|드)/.test(t))).toBe(true);
  for (const t of ko) expect(t).not.toMatch(/사과(를 깎|나무|즙|밭|잼)/);
  await page.waitForTimeout(300);
  await page.screenshot({ path: '../docs/screenshots/sents-homograph-phone.png' });
  await page.setViewportSize({ width: 1180, height: 820 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: '../docs/screenshots/sents-homograph-ipad.png' });
  await page.setViewportSize({ width: 390, height: 844 });
  await open('沙果');   // the common meaning: apple sentences in the main list, never apologies
  await expect(page.locator('.sents > ol .ex').first()).toBeVisible({ timeout: 20_000 });
  // tagged apology sentences never show here (untagged, untranslated corpus sentences still default to this, the
  // commonest meaning: nothing tells them apart)
  await expect(page.locator('.sents .ex-ko', { hasText: '사과를 받으러 간' })).toHaveCount(0);
  await expect(page.locator('.sents .ex-ko', { hasText: '공식 사과에' })).toHaveCount(0);
  // 수도 首都 (capital): "할 수도 있다" is not the word (tagged other) and never shows
  await page.goto('/#/search?q=수도');
  await page.locator('.row', { has: page.locator('.hanja', { hasText: '首都' }) }).first().click();
  await page.getByRole('tab', { name: 'Sents', exact: true }).click();
  await expect(page.locator('.sents .ex').first()).toBeVisible({ timeout: 20_000 });
  for (const t of await page.locator('.sents > ol .ex-ko').allTextContents()) expect(t).not.toMatch(/[을를ㄹ] 수도/);
});

/** The owner's report: 선물 先物 "futures" listed the 선물 膳物 "present" sentences. With krdict's example sentences
 *  carrying their reviewed English, the gift sentences are recognised as the other 선물 and left out. */
test('Sents for 선물 先物 (futures) leaves out the gift sentences', async ({ page }) => {
  test.skip(!WORD_EN, 'packs built before the word_en overlay');
  test.setTimeout(300_000);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  await downloadAll(page);
  await page.getByRole('searchbox', { name: 'Search' }).fill('futures');
  await page.locator('.row', { has: page.locator('.hw', { hasText: /^선물$/ }) }).filter({ hasText: 'futures (finance)' }).first().click();
  await expect(page.locator('h1')).toContainText('선물');
  await page.getByRole('tab', { name: 'Sents', exact: true }).click();
  await expect(page.locator('.sents-note')).toContainText('different word spelled the same way', { timeout: 20_000 });
  for (const t of await page.locator('.sents > ol .ex-en').allTextContents()) expect(t).not.toMatch(/present|gift/i);
  // its own reviewed AI example (word_en_examples) is in the Sents list too, labelled AI
  const own = page.locator('.sents > ol .ex', { hasText: '원유 선물을' });
  await expect(own).toBeVisible();
  await expect(own.locator('.chip-ai')).toHaveCount(2);
  await page.waitForTimeout(300);
  await page.screenshot({ path: '../docs/screenshots/sents-futures-phone.png' });
  await page.setViewportSize({ width: 1180, height: 820 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: '../docs/screenshots/sents-futures-ipad.png' });
});
