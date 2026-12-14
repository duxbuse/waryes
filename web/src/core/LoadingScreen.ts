export class LoadingScreen {
  public updateLoadingScreen(progress: number, text: string): void {
    const loadingScreen = document.getElementById('loading-screen');
    const loadingProgress = document.getElementById('loading-progress');
    const loadingText = document.getElementById('loading-text');

    if (!loadingScreen || !loadingProgress || !loadingText) {
      return;
    }

    loadingScreen.classList.remove('hidden');
    loadingProgress.style.width = `${progress}%`;
    loadingText.textContent = text;
    loadingText.style.color = '';
  }

  public showLoadingError(message: string): void {
    const loadingScreen = document.getElementById('loading-screen');
    const loadingText = document.getElementById('loading-text');

    if (!loadingScreen || !loadingText) {
      return;
    }

    loadingScreen.classList.remove('hidden');
    loadingText.textContent = `Error: ${message}`;
    loadingText.style.color = 'var(--red-glow, #ff4444)';
  }

  public hideLoadingScreen(): void {
    document.getElementById('loading-screen')?.classList.add('hidden');
  }
}
