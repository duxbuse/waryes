/**
 * DOM-based notification and dialog system
 * Replaces browser alert/confirm dialogs for better automation compatibility
 */

let notificationContainer: HTMLDivElement | null = null;

function ensureContainer(): HTMLDivElement {
  if (!notificationContainer) {
    notificationContainer = document.createElement('div');
    notificationContainer.id = 'ui-notifications';
    notificationContainer.style.cssText = `
      position: fixed;
      top: 108px;
      right: 20px;
      z-index: 10000;
      display: flex;
      flex-direction: column;
      gap: 10px;
      pointer-events: none;
    `;
    document.body.appendChild(notificationContainer);
  }
  return notificationContainer;
}

export function showNotification(message: string, duration: number = 3000): void {
  const container = ensureContainer();

  const notification = document.createElement('div');
  notification.className = 'ui-notification';
  notification.textContent = message;

  container.appendChild(notification);

  setTimeout(() => {
    notification.classList.add('leaving');
    setTimeout(() => notification.remove(), 300);
  }, duration);
}

export function showConfirmDialog(message: string): Promise<boolean> {
  return new Promise((resolve) => {
    const overlay = document.createElement('div');
    overlay.className = 'ui-confirm-overlay';
    overlay.style.cssText = `
      position: fixed;
      top: 0;
      left: 0;
      width: 100%;
      height: 100%;
      background: rgba(0, 0, 0, 0.7);
      display: flex;
      align-items: center;
      justify-content: center;
      z-index: 10001;
    `;

    const dialog = document.createElement('div');
    dialog.className = 'ui-confirm-dialog';

    const messageEl = document.createElement('p');
    messageEl.textContent = message;

    const buttonContainer = document.createElement('div');
    buttonContainer.style.cssText = `
      display: flex;
      gap: 12px;
      justify-content: center;
    `;

    const confirmBtn = document.createElement('button');
    confirmBtn.textContent = 'Confirm';
    confirmBtn.className = 'ui-confirm-btn';

    const cancelBtn = document.createElement('button');
    cancelBtn.textContent = 'Cancel';
    cancelBtn.className = 'ui-cancel-btn';

    const cleanup = () => overlay.remove();

    confirmBtn.onclick = () => { cleanup(); resolve(true); };
    cancelBtn.onclick = () => { cleanup(); resolve(false); };
    overlay.onclick = (e) => { if (e.target === overlay) { cleanup(); resolve(false); } };

    buttonContainer.appendChild(confirmBtn);
    buttonContainer.appendChild(cancelBtn);
    dialog.appendChild(messageEl);
    dialog.appendChild(buttonContainer);
    overlay.appendChild(dialog);
    document.body.appendChild(overlay);

    confirmBtn.focus();
  });
}
