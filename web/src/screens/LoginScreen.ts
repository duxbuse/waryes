import { ScreenType } from '../core/ScreenManager';
import { login } from '../api/AuthApi';
import { authField, authForm, authLink } from './authForm';
import { createEl, div } from '../ui/elements';

interface LoginScreenCallbacks {
  onLoginSuccess: () => void;
  onRegister: () => void;
  onGuest: () => void;
}

export function createLoginScreen({ onLoginSuccess, onRegister, onGuest }: LoginScreenCallbacks) {
  const user = authField('DESIGNATION', 'login-username', 'Username', { type: 'text', autocomplete: 'username' });
  const password = authField('AUTHORIZATION CODE', 'login-password', 'Password', {
    type: 'password', autocomplete: 'current-password',
  });
  return authForm({
    type: ScreenType.Login,
    title: 'STELLAR SIEGE',
    subtitle: 'AUTHENTICATION REQUIRED',
    fields: [user.row, password.row],
    buttonId: 'btn-login',
    label: 'AUTHENTICATE',
    pending: 'AUTHENTICATING...',
    submit: () => login(user.input.value, password.input.value),
    success: onLoginSuccess,
    links: [
      div('login-links',
        authLink('btn-register', 'NEW RECRUIT', onRegister),
        authLink('btn-guest', 'PLAY AS GUEST', onGuest, true)),
      createEl('span', { className: 'menu-footer', text: 'v0.5.0 — Secure Connection' }),
    ],
  });
}
