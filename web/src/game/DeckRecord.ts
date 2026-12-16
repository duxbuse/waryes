/** Results are stored only for games the person played, never CPU trials. */
export function recordDeckResult(id: string, winner: 'player' | 'enemy' | null): void {
  const key = 'stellarSiege_stats_' + id;
  const record = { wins: 0, losses: 0, draws: 0 };
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? 'null');
    for (const k of ['wins', 'losses', 'draws'] as const) {
      if (Number.isSafeInteger(saved?.[k]) && saved[k] >= 0) record[k] = saved[k];
    }
  } catch { /* A missing or damaged record starts fresh. */ }
  record[winner === 'player' ? 'wins' : winner === 'enemy' ? 'losses' : 'draws']++;
  try { localStorage.setItem(key, JSON.stringify(record)); } catch { /* Storage can be disabled. */ }
}
