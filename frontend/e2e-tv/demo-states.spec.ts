import { expect, test, type Page } from '@playwright/test';
import { demoUrl, openTv, startScreenSync, type Flavor } from './remote';

function demoCases(flavor: Flavor) {
  const full = flavor === 'full';
  const stopped = full ? 'Screen sync stopped' : 'Capture stopped';
  const cases: [state: string, title: string, action?: string][] = [
    ['as it is', 'On'],
    ['asking, try again', stopped, 'Try again'],
    ['asking, set up', 'Prysm needs setting up', 'Set up service'],
    ['asking, restart the TV', 'Restart the TV'],
    ['failure', stopped, 'Try again'],
    ['waiting for video', 'Waiting for video'],
    ['asleep', 'TV is asleep'],
    ['stopping', full ? 'Restarting Prysm…' : 'Stopping capture…'],
  ];
  if (!full)
    cases.push(
      ['waiting for Prysm', 'Waiting for Prysm'],
      ['paused by Prysm', 'Paused by Prysm'],
      ['encoder failure', 'Encoding not supported'],
      ['Prysm of another version', 'Update Prysm or TV app'],
    );
  return cases;
}

for (const flavor of ['full', 'slim'] as const) {
  test(`${flavor}: each demo state replaces the previous one`, async ({
    page,
  }) => {
    await openTv(page, flavor, { focus: 'light-power' });
    await startScreenSync(page);
    const full = flavor === 'full';
    const cases = demoCases(flavor);
    const menu = page.getByTitle('Demo: the TV supervisor state');
    await expect(menu.locator('option')).toHaveText(
      cases.map(([state]) => 'TV: ' + state),
    );
    for (const [state, title, action] of [
      ...cases,
      ...cases.slice().reverse(),
    ]) {
      await test.step(state, async () => {
        await menu.selectOption('TV: ' + state);
        await expect(page.locator('#status-title')).toHaveText(title);
        const primary = page.locator('#primary');
        if (action) {
          await expect(primary).toHaveAccessibleName(action);
          await expect(primary).toBeEnabled();
        } else await expect(primary).toHaveCount(0);
        if (action === 'Set up service') {
          await expect(page.locator('#light-power')).toHaveCount(0);
          await expect(page.locator('.light-panel')).not.toHaveAttribute(
            'data-palette',
            /.+/,
          );
        }
      });
    }
    await expect(page.locator('#mode-screen_sync')).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    await menu.selectOption('TV: failure');
    await page.getByRole('button', { name: 'Try again' }).click();
    await expect(page.locator('#status-title')).toHaveText('On');
    await page.locator('#mode-effects').click();
    await menu.selectOption('TV: as it is');
    await expect(page.locator('#mode-effects')).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    if (!full) {
      await menu.selectOption('TV: stopping');
      await expect(page.locator('#status-title')).toHaveText('On');
      await expect(page.locator('#primary')).toHaveCount(0);
    }
    await page.locator('#light-power').click();
    await menu.selectOption('TV: asleep');
    await expect(page.locator('#status-title')).toHaveText('Off');
  });
}

test('slim: switching to WLED effects while capture asks for a retry', async ({
  page,
}) => {
  await openTv(page, 'slim', { focus: 'light-power' });
  await startScreenSync(page);
  await page
    .getByTitle('Demo: the TV supervisor state')
    .selectOption('TV: asking, try again');
  const title = page.locator('#status-title');
  const retry = page.getByRole('button', { name: 'Try again' });
  await expect(title).toHaveText('Capture stopped');
  await expect(retry).toBeEnabled();

  await page.getByRole('button', { name: 'WLED effects' }).click();
  await expect(title).toHaveText('On');
  await expect(page.locator('.light-panel')).toHaveAttribute(
    'data-palette',
    'effects',
  );
  await expect(retry).toHaveCount(0);
  expect(
    (await page.evaluate(() => window.demo.supervisor.state())).worker.phase,
  ).toBe('asking');

  await page.evaluate(() =>
    window.demo.application.publish({
      session: {
        state: 'stopped',
        failure: {
          kind: 'adapter',
          section: 'output',
          message: 'WLED did not answer',
        },
      },
    }),
  );
  await expect(title).toHaveText('WLED effects stopped');
  await expect(page.locator('.light-panel')).toHaveAttribute(
    'data-palette',
    'error',
  );
  await expect(retry).toHaveCount(0);

  await page.getByRole('button', { name: 'Screen sync' }).click();
  await expect(title).toHaveText('Capture stopped');
  await retry.click();
  await expect(title).toHaveText('On');
  await expect(page.locator('#mode-screen_sync')).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

type Mode = 'off' | 'screen_sync' | 'effects';
const controls = ['light-power', 'mode-screen_sync', 'mode-effects'] as const;

async function openState(
  page: Page,
  flavor: Flavor,
  initial: Mode,
  state: string,
) {
  await page.goto(demoUrl(flavor));
  const power = page.locator('#light-power');
  await expect(power).toBeEnabled();
  if (initial !== 'off') {
    await power.click();
    await page.locator('#mode-' + initial).click();
    await expect(page.locator('#mode-' + initial)).toHaveAttribute(
      'aria-pressed',
      'true',
    );
  }
  await page
    .getByTitle('Demo: the TV supervisor state')
    .selectOption('TV: ' + state);
}

for (const flavor of ['full', 'slim'] as const) {
  for (const [state, syncTitle, action] of demoCases(flavor)) {
    test(`${flavor}: Power and mode presses during ${state}`, async ({
      page,
    }) => {
      const full = flavor === 'full';
      const setup = state === 'asking, set up';
      const unavailable =
        full && (state === 'stopping' || state === 'asking, restart the TV');
      const serviceRetry = full && state === 'asking, try again';
      const primary = page.locator('#primary');
      const power = page.locator('#light-power');
      const modes = page.getByRole('group', { name: 'Lighting mode' });
      for (const initial of ['off', 'effects', 'screen_sync'] as const) {
        await openState(page, flavor, initial, state);
        if (setup || unavailable) {
          if (setup) {
            await expect(power).toHaveCount(0);
            await expect(primary).toHaveText('Set up service');
          } else {
            await expect(power).toBeDisabled();
            await expect(primary).toHaveCount(0);
          }
          await expect(modes).toHaveCount(0);
          continue;
        }
        const canSwitch = initial !== 'off' && !serviceRetry;
        if (!canSwitch) await expect(modes).toHaveCount(0);
        for (const id of canSwitch ? controls : (['light-power'] as const)) {
          await test.step(initial + ' → ' + id, async () => {
            if (id !== 'light-power')
              await openState(page, flavor, initial, state);
            await page.locator('#' + id).click();
            let target: Mode;
            if (id === 'mode-effects') target = 'effects';
            else if (id === 'mode-screen_sync') target = 'screen_sync';
            else if (initial === 'off') target = 'effects';
            else target = serviceRetry ? initial : 'off';
            const recovering = full && (serviceRetry || state === 'failure');
            let title = target === 'off' ? 'Off' : 'On';
            if (target === 'screen_sync' && !recovering) title = syncTitle;
            await expect(page.locator('#status-title')).toHaveText(title);
            await expect(power).toHaveAttribute(
              'aria-pressed',
              String(target !== 'off'),
            );
            await expect(power).toBeEnabled();
            const retry =
              target === 'screen_sync' && !recovering && action === 'Try again';
            if (retry) await expect(primary).toHaveAccessibleName('Try again');
            else await expect(primary).toHaveCount(0);
            const captureFault =
              retry ||
              [
                'Restart the TV',
                'Encoding not supported',
                'Update Prysm or TV app',
              ].includes(title);
            const palette = target === 'screen_sync' ? 'sync' : target;
            await expect(page.locator('.light-panel')).toHaveAttribute(
              'data-palette',
              captureFault ? 'error' : palette,
            );
            if (target === 'off') {
              await expect(modes).toHaveCount(0);
              await power.click();
              await expect(power).toHaveAttribute('aria-pressed', 'true');
              const resumed =
                initial === 'screen_sync' && !recovering ? syncTitle : 'On';
              await expect(page.locator('#status-title')).toHaveText(resumed);
            } else {
              await expect(modes.getByRole('button')).toHaveCount(2);
              await expect(page.locator('#mode-' + target)).toHaveAttribute(
                'aria-pressed',
                String(!captureFault),
              );
              await expect(
                page.locator('.mode[aria-pressed=true]'),
              ).toHaveCount(captureFault ? 0 : 1);
            }
          });
        }
      }
    });
  }
}

for (const flavor of ['full', 'slim'] as const) {
  for (const [state, , action] of demoCases(flavor)) {
    if (!action) continue;
    for (const initial of ['off', 'effects', 'screen_sync'] as const) {
      if (
        flavor === 'slim' &&
        action === 'Try again' &&
        initial !== 'screen_sync'
      )
        continue;
      test(`${flavor}: ${action} during ${state} restores ${initial}`, async ({
        page,
      }) => {
        await openState(page, flavor, initial, state);
        await page.getByRole('button', { name: action, exact: true }).click();
        const on = initial !== 'off';
        const power = page.getByRole('button', { name: 'Power', exact: true });
        await expect(page.locator('#status-title')).toHaveText(
          on ? 'On' : 'Off',
        );
        await expect(page.locator('#primary')).toHaveCount(0);
        await expect(power).toBeEnabled();
        await expect(power).toHaveAttribute('aria-pressed', String(on));
        if (on)
          await expect(page.locator('#mode-' + initial)).toHaveAttribute(
            'aria-pressed',
            'true',
          );
        else
          await expect(
            page.getByRole('group', { name: 'Lighting mode' }),
          ).toHaveCount(0);
        await expect
          .poll(() =>
            page.evaluate(() => window.demo.supervisor.state().worker.phase),
          )
          .toBe('running');
      });
    }
  }
}

test('full: Power from a stopped service resumes the mode remembered before Off', async ({
  page,
}) => {
  await openState(page, 'full', 'screen_sync', 'as it is');
  const power = page.locator('#light-power');
  await power.click();
  await expect(page.locator('#status-title')).toHaveText('Off');
  await page
    .getByTitle('Demo: the TV supervisor state')
    .selectOption('TV: asking, try again');
  await expect(page.getByRole('button', { name: 'Try again' })).toBeVisible();
  await power.click();
  await expect(page.locator('#mode-screen_sync')).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(page.locator('#status-title')).toHaveText('On');
});
