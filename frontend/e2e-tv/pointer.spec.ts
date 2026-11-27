import { expect, test } from '@playwright/test';
import { openTv } from './remote';

for (const flavor of ['full', 'slim'] as const) {
  test(`${flavor}: pointer focus stays with the clicked control, and Off survives capture cleanup`, async ({
    page,
  }) => {
    await openTv(page, flavor, {
      flags: ['preview=effects'],
      focus: 'light-power',
    });
    const title = page.locator('#status-title');
    const power = page.getByRole('button', { name: 'Power', exact: true });
    const sync = page.getByRole('button', { name: 'Screen sync', exact: true });
    await expect(title).toHaveText('On');
    const heading = await title.evaluateHandle((el) => {
      const changes: string[] = [];
      new MutationObserver(() => changes.push(el.textContent ?? '')).observe(
        el,
        { subtree: true, characterData: true, childList: true },
      );
      return changes;
    });
    await sync.click();
    await expect(sync).toHaveAttribute('aria-pressed', 'true');
    await expect(sync).toBeFocused();
    const setting = page.getByRole('switch', { name: /Start with TV/ });
    await setting.click();
    await expect(setting).toHaveAttribute('aria-checked', 'true');
    await expect(setting).toBeFocused();
    expect(await heading.jsonValue()).toEqual([]);
    await power.click();
    await expect(title).toHaveText('Off');
    if (flavor === 'slim') {
      await page.evaluate(() =>
        window.demo.supervisor.publish({
          enabled: true,
          capturing: false,
          fps: null,
        }),
      );
      await expect(title).toHaveText('Off');
    }
    expect(await heading.jsonValue()).toEqual(['Off']);
    await expect(power).toBeFocused();
  });
}
