/**
 * RegisterScreen - New player registration
 */

import { ScreenType, type Screen } from '../core/ScreenManager';
import { register } from '../api/AuthApi';
import { setFlourishedButtonLabel } from '../ui/FlourishedButton';

export interface RegisterScreenCallbacks {
  onRegisterSuccess: () => void;
  onBackToLogin: () => void;
}

export function createRegisterScreen(callbacks: RegisterScreenCallbacks): Screen {
  const element = document.createElement('div');
  element.id = 'register-screen';
  const container = document.createElement('div');
  container.className = 'register-container';

  const crest = document.createElement('div');
  crest.className = 'aquila-crest';
  crest.textContent = '\u269C \u2720 \u269C';

  const title = document.createElement('h1');
  title.className = 'register-title';
  title.textContent = 'NEW RECRUIT';

  const subtitle = document.createElement('p');
  subtitle.className = 'register-subtitle';
  subtitle.textContent = 'ENLISTMENT FORM';

  const divider = document.createElement('div');
  divider.className = 'gothic-divider';
  divider.append(
    createDividerLine(),
    createDividerSymbol('\u2720'),
    createDividerLine(),
  );

  const registerFormShell = document.createElement('form');
  registerFormShell.className = 'register-form';
  registerFormShell.id = 'register-form';

  const usernameField = document.createElement('div');
  usernameField.className = 'form-field';
  usernameField.append(
    createFieldLabel('DESIGNATION'),
    createTextInput('reg-username', 'Username (3-32 chars)', 'username', 'text', 3, 32),
  );

  const displayNameField = document.createElement('div');
  displayNameField.className = 'form-field';
  displayNameField.append(
    createFieldLabel('DISPLAY NAME'),
    createTextInput('reg-display-name', 'Display Name', '', 'text', undefined, 64),
  );

  const emailField = document.createElement('div');
  emailField.className = 'form-field';
  emailField.append(
    createFieldLabel('COMMS CHANNEL'),
    createTextInput('reg-email', 'Email', 'email', 'email'),
  );

  const passwordField = document.createElement('div');
  passwordField.className = 'form-field';
  passwordField.append(
    createFieldLabel('AUTHORIZATION CODE'),
    createTextInput('reg-password', 'Password (min 8 chars)', 'new-password', 'password', 8),
  );

  const registerErrorShell = document.createElement('div');
  registerErrorShell.className = 'register-error';
  registerErrorShell.id = 'register-error';

  const enlistButtonShell = document.createElement('button');
  enlistButtonShell.type = 'submit';
  enlistButtonShell.className = 'menu-btn primary';
  enlistButtonShell.id = 'btn-enlist';

  registerFormShell.append(
    usernameField,
    displayNameField,
    emailField,
    passwordField,
    registerErrorShell,
    enlistButtonShell,
  );

  const backButtonShell = document.createElement('button');
  backButtonShell.className = 'menu-btn';
  backButtonShell.id = 'btn-back-login';

  container.append(crest, title, subtitle, divider, registerFormShell, backButtonShell);

  const style = document.createElement('style');
  style.textContent = `
    #register-screen {
      position: absolute;
      top: 0; left: 0;
      width: 100%; height: 100%;
      background: transparent;
      display: flex;
      justify-content: center;
      align-items: center;
      z-index: 100;
    }
    #register-screen .register-container {
      text-align: center;
      padding: 40px 20px;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 14px;
      max-width: 440px;
      width: 100%;
      animation: sectionBootUp 1.0s ease-out both;
    }
    #register-screen .register-title {
      font-family: var(--font-display);
      font-size: 36px;
      color: var(--gold);
      text-shadow: 0 0 20px rgba(255,200,100,0.5);
      margin: 0;
    }
    #register-screen .register-subtitle {
      font-family: var(--font-mono);
      font-size: 11px;
      color: var(--blue-dim);
      letter-spacing: 4px;
      margin: 0;
    }
    #register-screen .register-form {
      display: flex;
      flex-direction: column;
      gap: 10px;
      width: 100%;
      max-width: 320px;
    }
    #register-screen .form-field {
      display: flex;
      flex-direction: column;
      gap: 4px;
      text-align: left;
    }
    #register-screen .form-field label {
      font-family: var(--font-mono);
      font-size: 10px;
      color: var(--blue-dim);
      letter-spacing: 2px;
    }
    #register-screen .form-field input {
      background: rgba(0,0,0,0.6);
      border: 1px solid var(--blue-dim);
      color: var(--text);
      padding: 10px 12px;
      font-family: var(--font-mono);
      font-size: 14px;
      outline: none;
      transition: border-color 0.2s;
    }
    #register-screen .form-field input:focus {
      border-color: var(--gold);
    }
    #register-screen .register-error {
      color: #ff4444;
      font-family: var(--font-mono);
      font-size: 12px;
      min-height: 18px;
    }
  `;
  element.replaceChildren(container, style);

  const form = element.querySelector('#register-form') as HTMLFormElement;
  const errorDiv = element.querySelector('#register-error') as HTMLDivElement;
  const enlistBtn = element.querySelector('#btn-enlist') as HTMLButtonElement;
  const backBtn = element.querySelector('#btn-back-login') as HTMLButtonElement;

  setFlourishedButtonLabel(enlistBtn, 'ENLIST', {
    flourishGlyph: '\u269C',
    flourishClassName: 'btn-flourish',
  });
  setFlourishedButtonLabel(backBtn, 'RETURN', {
    flourishGlyph: '\u2726',
    flourishClassName: 'btn-flourish',
  });

  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const username = (element.querySelector('#reg-username') as HTMLInputElement).value;
    const displayName = (element.querySelector('#reg-display-name') as HTMLInputElement).value;
    const email = (element.querySelector('#reg-email') as HTMLInputElement).value;
    const password = (element.querySelector('#reg-password') as HTMLInputElement).value;

    errorDiv.textContent = '';
    enlistBtn.disabled = true;
    setFlourishedButtonLabel(enlistBtn, 'PROCESSING...', {
      flourishGlyph: '\u269C',
      flourishClassName: 'btn-flourish',
    });

    const result = await register(username, email, password, displayName);

    enlistBtn.disabled = false;
    setFlourishedButtonLabel(enlistBtn, 'ENLIST', {
      flourishGlyph: '\u269C',
      flourishClassName: 'btn-flourish',
    });

    if (result.success) {
      callbacks.onRegisterSuccess();
    } else {
      errorDiv.textContent = result.error;
    }
  });

  element.querySelector('#btn-back-login')?.addEventListener('click', callbacks.onBackToLogin);

  return {
    type: ScreenType.Register,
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
  type: 'text' | 'email' | 'password',
  minLength?: number,
  maxLength?: number,
): HTMLInputElement {
  const input = document.createElement('input');
  input.id = id;
  input.type = type;
  input.placeholder = placeholder;
  if (autocomplete) {
    input.setAttribute('autocomplete', autocomplete);
  }
  input.required = true;
  if (minLength !== undefined) {
    input.minLength = minLength;
  }
  if (maxLength !== undefined) {
    input.maxLength = maxLength;
  }
  return input;
}
