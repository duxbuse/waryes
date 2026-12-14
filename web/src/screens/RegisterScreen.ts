import { ScreenType } from '../core/ScreenManager';
import { register } from '../api/AuthApi';
import { authField, authForm, authLink } from './authForm';

interface RegisterScreenCallbacks {
  onRegisterSuccess: () => void;
  onBackToLogin: () => void;
}

export function createRegisterScreen({ onRegisterSuccess, onBackToLogin }: RegisterScreenCallbacks) {
  const user = authField('DESIGNATION', 'reg-username', 'Username (3-32 chars)', {
    type: 'text', autocomplete: 'username', minlength: '3', maxlength: '32',
  });
  const name = authField('DISPLAY NAME', 'reg-display-name', 'Display Name', { type: 'text', maxlength: '64' });
  const email = authField('COMMS CHANNEL', 'reg-email', 'Email', { type: 'email', autocomplete: 'email' });
  const password = authField('AUTHORIZATION CODE', 'reg-password', 'Password (min 8 chars)', {
    type: 'password', autocomplete: 'new-password', minlength: '8',
  });
  return authForm({
    type: ScreenType.Register,
    title: 'NEW RECRUIT',
    subtitle: 'ENLISTMENT FORM',
    fields: [user.row, name.row, email.row, password.row],
    buttonId: 'btn-enlist',
    label: 'ENLIST',
    pending: 'PROCESSING...',
    submit: () => register(user.input.value, email.input.value, password.input.value, name.input.value),
    success: onRegisterSuccess,
    links: [authLink('btn-back-login', 'RETURN', onBackToLogin)],
  });
}
