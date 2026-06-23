export class TypedEventBus<EventMap extends object> {
  private readonly listeners = new Map<keyof EventMap, Set<(payload: unknown) => void>>();

  on<K extends keyof EventMap>(event: K, listener: (payload: EventMap[K]) => void): () => void {
    let eventListeners = this.listeners.get(event);
    if (!eventListeners) {
      eventListeners = new Set();
      this.listeners.set(event, eventListeners);
    }

    eventListeners.add(listener as (payload: unknown) => void);

    return () => {
      eventListeners?.delete(listener as (payload: unknown) => void);
      if (eventListeners && eventListeners.size === 0) {
        this.listeners.delete(event);
      }
    };
  }

  emit<K extends keyof EventMap>(event: K, payload: EventMap[K]): void {
    const eventListeners = this.listeners.get(event);
    if (!eventListeners) return;

    for (const listener of eventListeners) {
      listener(payload);
    }
  }

  clear(): void {
    this.listeners.clear();
  }
}
