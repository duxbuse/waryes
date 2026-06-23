import { beforeEach, describe, expect, it, vi } from 'vitest';
import { register } from '../../src/api/AuthApi';
import { createRegisterScreen } from '../../src/screens/RegisterScreen';

vi.mock('../../src/api/AuthApi', () => ({
  register: vi.fn(),
}));

describe('createRegisterScreen', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
    vi.clearAllMocks();
  });

  it('keeps the enlist button themed while processing and restores it after a successful submit', async () => {
    let resolveRegister!: (value: Awaited<ReturnType<typeof register>>) => void;
    const registerPromise = new Promise<Awaited<ReturnType<typeof register>>>((resolve) => {
      resolveRegister = resolve;
    });

    vi.mocked(register).mockReturnValue(registerPromise);

    const onRegisterSuccess = vi.fn();
    const screen = createRegisterScreen({
      onRegisterSuccess,
      onBackToLogin: vi.fn(),
    });

    const form = screen.element.querySelector('#register-form') as HTMLFormElement;
    const enlistBtn = screen.element.querySelector('#btn-enlist') as HTMLButtonElement;
    const backBtn = screen.element.querySelector('#btn-back-login') as HTMLButtonElement;
    const username = screen.element.querySelector('#reg-username') as HTMLInputElement;
    const displayName = screen.element.querySelector('#reg-display-name') as HTMLInputElement;
    const email = screen.element.querySelector('#reg-email') as HTMLInputElement;
    const password = screen.element.querySelector('#reg-password') as HTMLInputElement;

    username.value = 'recruit';
    displayName.value = 'New Recruit';
    email.value = 'recruit@example.com';
    password.value = 'secr3tpass';

    expect(enlistBtn.children).toHaveLength(2);
    expect(backBtn.children).toHaveLength(2);
    expect(enlistBtn.textContent).toBe('\u269C ENLIST \u269C');
    expect(backBtn.textContent).toBe('\u2726 RETURN \u2726');

    form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));

    expect(enlistBtn.disabled).toBe(true);
    expect(enlistBtn.children).toHaveLength(2);
    expect(enlistBtn.textContent).toBe('\u269C PROCESSING... \u269C');

    resolveRegister({
      success: true,
      player: {
        id: 'player-1',
        username: 'recruit',
        displayName: 'New Recruit',
        totalGames: 0,
        wins: 0,
        losses: 0,
      },
    });

    await registerPromise;
    await Promise.resolve();

    expect(enlistBtn.disabled).toBe(false);
    expect(enlistBtn.children).toHaveLength(2);
    expect(enlistBtn.textContent).toBe('\u269C ENLIST \u269C');
    expect(onRegisterSuccess).toHaveBeenCalledTimes(1);
  });
});
