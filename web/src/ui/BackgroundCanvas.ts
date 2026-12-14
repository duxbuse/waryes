/** CSS animates a few points of ash above a static painting. No per-frame JS or canvas resize. */
type RandomSource = () => number;

export function buildBackgroundField(random: RandomSource) {
  return Array.from({ length: 28 }, () => ({
    left: 4 + random() * 95,
    bottom: random() * 38,
    drift: random() * 120 - 90,
    delay: -random() * 18,
    duration: 9 + random() * 9,
  }));
}

export function initBackground(random: RandomSource): void {
  const sky = document.getElementById('siege-sky');
  if (!sky) return;
  sky.setAttribute('aria-hidden', 'true');
  sky.replaceChildren(...buildBackgroundField(random).map(({left, bottom, drift, duration, delay}) => {
    const ember = document.createElement('i');
    ember.style.left = left + '%';
    ember.style.bottom = bottom + '%';
    ember.style.setProperty('--drift', drift + 'px');
    ember.style.animationDuration = duration + 's';
    ember.style.animationDelay = delay + 's';
    return ember;
  }));
}

export function showBackground(): void {
  const sky = document.getElementById('siege-sky');
  if (sky) sky.hidden = false;
}

export function hideBackground(): void {
  const sky = document.getElementById('siege-sky');
  if (sky) sky.hidden = true;
}
