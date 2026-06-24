export interface EconomyZoneCapturedEvent {
  zoneId: string;
  capturedBy: 'player' | 'enemy';
}

export interface EconomyEventMap {
  zoneCaptured: EconomyZoneCapturedEvent;
}
