import { expect, it, vi } from 'vitest';

const loadEngine = vi.hoisted(() => vi.fn());
vi.mock('../../src/core/Game', () => {
  loadEngine();
  return { Game: class {} };
});

it('opens the title and settings without creating the 3D or simulation runtime', async () => {
  document.body.innerHTML = '<div id="screen-container"></div><div id="loading-screen"></div>';
  await import('../../src/main');
  expect(document.querySelector('#login-screen')).toBeNull();
  await vi.waitFor(() => expect(document.querySelector('#btn-settings')).toBeTruthy());
  document.querySelector<HTMLButtonElement>('#btn-settings')!.click();
  await vi.waitFor(() => expect(document.querySelector('#settings-back-btn')).toBeTruthy());
  document.querySelector<HTMLButtonElement>('#settings-back-btn')!.click();
  expect(document.querySelector('#main-menu-screen')?.classList.contains('hidden')).toBe(false);
  document.querySelector<HTMLButtonElement>('#btn-auth')!.click();
  await vi.waitFor(() => expect(document.querySelector('#btn-guest')).toBeTruthy());
  document.querySelector<HTMLButtonElement>('#btn-guest')!.click();
  expect(document.querySelector('#main-menu-screen')?.classList.contains('hidden')).toBe(false);
  expect(loadEngine).not.toHaveBeenCalled();
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: true, json: async () => [] }));
  try {
    document.querySelector<HTMLButtonElement>('#btn-join-game')!.click();
    await vi.waitFor(() => expect(document.querySelector('#join-game-lobby-list')).toBeTruthy());
    expect(loadEngine).not.toHaveBeenCalled();
  } finally {
    vi.unstubAllGlobals();
  }
});
