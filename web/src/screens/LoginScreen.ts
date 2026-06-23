/**
 * LoginScreen - Player authentication screen
 */

import { ScreenType, type Screen } from '../core/ScreenManager';
import { login } from '../api/AuthApi';
import { setFlourishedButtonLabel } from '../ui/FlourishedButton';

export interface LoginScreenCallbacks {
  onLoginSuccess: () => void;
  onRegister: () => void;
  onGuest: () => void;
}

export function createLoginScreen(callbacks: LoginScreenCallbacks): Screen {
  const element = document.createElement('div');
  element.id = 'login-screen';
  const container = document.createElement('div');
  container.className = 'login-container';

  const crest = document.createElement('div');
  crest.className = 'aquila-crest';
  crest.textContent = '\u269C \u2720 \u269C';

  const title = document.createElement('h1');
  title.className = 'login-title';
  title.setAttribute('data-text', 'STELLAR SIEGE');
  title.textContent = 'STELLAR SIEGE';

  const subtitle = document.createElement('p');
  subtitle.className = 'login-subtitle';
  subtitle.textContent = 'AUTHENTICATION REQUIRED';

  const divider = document.createElement('div');
  divider.className = 'gothic-divider';
  divider.append(
    createDividerLine(),
    createDividerSymbol('\u2720'),
    createDividerLine(),
  );

  const loginFormShell = document.createElement('form');
  loginFormShell.className = 'login-form';
  loginFormShell.id = 'login-form';

  const usernameField = document.createElement('div');
  usernameField.className = 'form-field';
  usernameField.append(
    createFieldLabel('DESIGNATION'),
    createTextInput('login-username', 'Username', 'username', 'text'),
  );

  const passwordField = document.createElement('div');
  passwordField.className = 'form-field';
  passwordField.append(
    createFieldLabel('AUTHORIZATION CODE'),
    createTextInput('login-password', 'Password', 'current-password', 'password'),
  );

  const loginErrorShell = document.createElement('div');
  loginErrorShell.className = 'login-error';
  loginErrorShell.id = 'login-error';

  const loginButtonShell = document.createElement('button');
  loginButtonShell.type = 'submit';
  loginButtonShell.className = 'menu-btn primary';
  loginButtonShell.id = 'btn-login';

  loginFormShell.append(usernameField, passwordField, loginErrorShell, loginButtonShell);

  const loginLinks = document.createElement('div');
  loginLinks.className = 'login-links';

  const registerButtonShell = document.createElement('button');
  registerButtonShell.className = 'menu-btn';
  registerButtonShell.id = 'btn-register';

  const guestButtonShell = document.createElement('button');
  guestButtonShell.className = 'menu-btn corrupted';
  guestButtonShell.id = 'btn-guest';

  loginLinks.append(registerButtonShell, guestButtonShell);

  const footer = document.createElement('span');
  footer.className = 'menu-footer';
  footer.textContent = 'v0.5.0 \u2014 Secure Connection';

  container.append(crest, title, subtitle, divider, loginFormShell, loginLinks, footer);

  const style = document.createElement('style');
  style.textContent = `
    #login-screen {
      position: absolute;
      top: 0; left: 0;
      width: 100%; height: 100%;
      background: transparent;
      display: flex;
      justify-content: center;
      align-items: center;
      z-index: 100;
    }
    #login-screen .login-container {
      text-align: center;
      padding: 40px 20px;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 16px;
      max-width: 440px;
      width: 100%;
      animation: sectionBootUp 1.0s ease-out both;
    }
    #login-screen .login-title {
      font-family: var(--font-display);
      font-size: 42px;
      color: var(--gold);
      text-shadow: 0 0 20px rgba(255,200,100,0.5);
      margin: 0;
    }
    #login-screen .login-subtitle {
      font-family: var(--font-mono);
      font-size: 11px;
      color: var(--blue-dim);
      letter-spacing: 4px;
      margin: 0;
    }
    #login-screen .login-form {
      display: flex;
      flex-direction: column;
      gap: 12px;
      width: 100%;
      max-width: 320px;
    }
    #login-screen .form-field {
      display: flex;
      flex-direction: column;
      gap: 4px;
      text-align: left;
    }
    #login-screen .form-field label {
      font-family: var(--font-mono);
      font-size: 10px;
      color: var(--blue-dim);
      letter-spacing: 2px;
    }
    #login-screen .form-field input {
      background: rgba(0,0,0,0.6);
      border: 1px solid var(--blue-dim);
      color: var(--text);
      padding: 10px 12px;
      font-family: var(--font-mono);
      font-size: 14px;
      outline: none;
      transition: border-color 0.2s;
    }
    #login-screen .form-field input:focus {
      border-color: var(--gold);
    }
    #login-screen .login-error {
      color: #ff4444;
      font-family: var(--font-mono);
      font-size: 12px;
      min-height: 18px;
    }
    #login-screen .login-links {
      display: flex;
      flex-direction: column;
      gap: 8px;
      width: 100%;
      max-width: 320px;
    }
  `;
  element.replaceChildren(container, style);

  // Event handlers
  const form = element.querySelector('#login-form') as HTMLFormElement;
  const errorDiv = element.querySelector('#login-error') as HTMLDivElement;
  const loginBtn = element.querySelector('#btn-login') as HTMLButtonElement;
  const registerBtn = element.querySelector('#btn-register') as HTMLButtonElement;
  const guestBtn = element.querySelector('#btn-guest') as HTMLButtonElement;

  setFlourishedButtonLabel(loginBtn, 'AUTHENTICATE', {
    flourishGlyph: '\u269C',
    flourishClassName: 'btn-flourish',
  });
  setFlourishedButtonLabel(registerBtn, 'NEW RECRUIT', {
    flourishGlyph: '\u2726',
    flourishClassName: 'btn-flourish',
  });
  setFlourishedButtonLabel(guestBtn, 'PLAY AS GUEST', {
    flourishGlyph: '\u2620',
    flourishClassName: 'btn-flourish warp',
  });

  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const username = (element.querySelector('#login-username') as HTMLInputElement).value;
    const password = (element.querySelector('#login-password') as HTMLInputElement).value;

    errorDiv.textContent = '';
    loginBtn.disabled = true;
    setFlourishedButtonLabel(loginBtn, 'AUTHENTICATING...', {
      flourishGlyph: '\u269C',
      flourishClassName: 'btn-flourish',
    });

    const result = await login(username, password);

    loginBtn.disabled = false;
    setFlourishedButtonLabel(loginBtn, 'AUTHENTICATE', {
      flourishGlyph: '\u269C',
      flourishClassName: 'btn-flourish',
    });

    if (result.success) {
      callbacks.onLoginSuccess();
    } else {
      errorDiv.textContent = result.error;
    }
  });

  element.querySelector('#btn-register')?.addEventListener('click', callbacks.onRegister);
  element.querySelector('#btn-guest')?.addEventListener('click', callbacks.onGuest);

  return {
    type: ScreenType.Login,
    element,
  };
}

function createDividerLine(): HTMLDivElement {
  const line = document.createElement('div');
  line.className = 'line';
  return line;
}

function createDividerSymbol(symbol: string): HTMLSpanElement {
  const span = document.createElement('span');
  span.className = 'sym';
  span.textContent = symbol;
  return span;
}

function createFieldLabel(label: string): HTMLLabelElement {
  const element = document.createElement('label');
  element.textContent = label;
  return element;
}

function createTextInput(
  id: string,
  placeholder: string,
  autocomplete: string,
  type: string,
): HTMLInputElement {
  const input = document.createElement('input');
  input.id = id;
  input.type = type;
  input.placeholder = placeholder;
  input.setAttribute('autocomplete', autocomplete);
  input.required = true;
  return input;
}
