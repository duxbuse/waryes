const createCanvasGradientMock = (): CanvasGradient => ({
  addColorStop: () => undefined,
});

const createCanvasPatternMock = (): CanvasPattern => ({
  setTransform: () => undefined,
});

const createCanvasRenderingContext2DMock = (canvas: HTMLCanvasElement): CanvasRenderingContext2D => {
  const context = {
    canvas,
    fillStyle: '#000000',
    strokeStyle: '#000000',
    font: '10px sans-serif',
    textAlign: 'start',
    textBaseline: 'alphabetic',
    globalAlpha: 1,
    lineWidth: 1,
    beginPath: () => undefined,
    arc: () => undefined,
    fill: () => undefined,
    stroke: () => undefined,
    fillRect: () => undefined,
    strokeRect: () => undefined,
    clearRect: () => undefined,
    moveTo: () => undefined,
    lineTo: () => undefined,
    closePath: () => undefined,
    fillText: () => undefined,
    strokeText: () => undefined,
    save: () => undefined,
    restore: () => undefined,
    translate: () => undefined,
    rotate: () => undefined,
    scale: () => undefined,
    setTransform: () => undefined,
    resetTransform: () => undefined,
    drawImage: () => undefined,
    createLinearGradient: createCanvasGradientMock,
    createRadialGradient: createCanvasGradientMock,
    createPattern: createCanvasPatternMock,
    measureText: (text: string) => ({ width: text.length * 10 }),
    getImageData: (width = 1, height = 1) => ({
      data: new Uint8ClampedArray(width * height * 4),
      width,
      height,
      colorSpace: 'srgb',
    }),
    putImageData: () => undefined,
  };

  return context as unknown as CanvasRenderingContext2D;
};

const contexts = new WeakMap<HTMLCanvasElement, CanvasRenderingContext2D>();

Object.defineProperty(HTMLCanvasElement.prototype, 'getContext', {
  configurable: true,
  value(this: HTMLCanvasElement, contextId: string) {
    if (contextId !== '2d') {
      return null;
    }

    let context = contexts.get(this);
    if (!context) {
      context = createCanvasRenderingContext2DMock(this);
      contexts.set(this, context);
    }

    return context;
  },
});
