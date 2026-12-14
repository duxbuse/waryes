import { type Screen, ScreenType } from '../core/ScreenManager';
import type { login } from '../api/AuthApi';
import { setFlourishedButtonLabel } from '../ui/FlourishedButton';
import { createEl, div, divider } from '../ui/elements';
import '../styles/auth.css';

export function authField(label: string, id: string, placeholder: string, attrs: Record<string, string>) {
  const input = createEl('input', { id, attrs: { placeholder, required: '', ...attrs } });
  const row = div('form-field', createEl('label', { attrs: { for: id }, text: label }), input);
  return { input, row };
}

export function authLink(id: string, label: string, action: () => void, guest = false) {
  const button = createEl('button', { id, className: guest ? 'menu-btn corrupted' : 'menu-btn' });
  setFlourishedButtonLabel(button, label, guest ? { flourishGlyph: '☠', flourishClassName: 'btn-flourish warp' } : {});
  button.addEventListener('click', action);
  return button;
}

interface AuthForm {
  type: ScreenType.Login | ScreenType.Register;
  title: string;
  subtitle: string;
  fields: HTMLDivElement[];
  buttonId: string;
  label: string;
  pending: string;
  submit: () => ReturnType<typeof login>;
  success: () => void;
  links: HTMLElement[];
}

export function authForm(options: AuthForm): Screen {
  const { type, title, subtitle, buttonId, label, pending, fields, links, submit, success } = options;
  const error = createEl('div', { id: type + '-error', className: type + '-error' });
  const button = createEl('button', { id: buttonId, className: 'menu-btn primary', attrs: { type: 'submit' } });
  const form = createEl('form', { id: type + '-form', className: type + '-form' }, [...fields, error, button]);

  function setPending(busy: boolean) {
    button.disabled = busy;
    setFlourishedButtonLabel(button, busy ? pending : label, { flourishGlyph: '⚜' });
  }

  setPending(false);
  form.addEventListener('submit', async event => {
    event.preventDefault();
    error.textContent = '';
    setPending(true);
    const result = await submit();
    setPending(false);
    if (result.success) success();
    else error.textContent = result.error;
  });

  const heading = createEl('h1', { className: type + '-title', text: title });
  if (type === ScreenType.Login) heading.dataset.text = title;
  const element = createEl('div', { id: type + '-screen' }, [
    div(type + '-container', div('aquila-crest', '⚜ ✠ ⚜'), heading,
      createEl('p', { className: type + '-subtitle', text: subtitle }),
      divider(['✠']), form, ...links),
  ]);
  return { type, element };
}
