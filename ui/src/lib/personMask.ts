/**
 * The person finder in the preview: send the camera frame, get a mask back, apply it with
 * the same soft edge as the export (shaders.wgsl, webcam bubble).
 */
export const MASK_W = 256;
export const MASK_H = 144;

const EDGE_LO = 0.35;
const EDGE_HI = 0.65;

/** Make camera pixels transparent where there is no person. `mask` holds the upscaled probability in its red channel. */
export function applyPersonMask(cam: Uint8ClampedArray, mask: Uint8ClampedArray): void {
  for (let i = 0; i + 3 < cam.length; i += 4) {
    const t = Math.min(1, Math.max(0, (mask[i] / 255 - EDGE_LO) / (EDGE_HI - EDGE_LO)));
    cam[i + 3] = Math.round(cam[i + 3] * t * t * (3 - 2 * t));
  }
}

/**
 * One request in flight, one per camera frame (`key`, e.g. the video time). A redraw
 * follows every answer, so a frame skipped while busy is asked for then. After a
 * failure it stops asking.
 */
export class PersonMaskFeed<Frame> {
  private busy = false;
  private failed = false;
  private last: unknown;

  constructor(
    private readonly run: (rgb: Uint8Array) => Promise<Uint8Array>,
    private readonly grab: (frame: Frame) => Uint8Array | null,
    private readonly onMask: (mask: Uint8Array) => void,
    private readonly onError: (e: unknown) => void,
  ) {}

  request(frame: Frame, key: unknown): void {
    if (this.busy || this.failed || key === this.last) return;
    const rgb = this.grab(frame);
    if (!rgb) return;
    this.busy = true;
    this.last = key;
    this.run(rgb).then(
      (mask) => {
        this.busy = false;
        this.onMask(mask);
      },
      (e) => {
        this.failed = true;
        this.onError(e);
      },
    );
  }
}

/** The whole camera frame shrunk to the model's size, as tight RGB. */
export function frameRgb(frame: CanvasImageSource, cv: HTMLCanvasElement): Uint8Array | null {
  cv.width = MASK_W;
  cv.height = MASK_H;
  const ctx = cv.getContext("2d", { willReadFrequently: true });
  if (!ctx) return null;
  try {
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(frame, 0, 0, MASK_W, MASK_H);
    const rgba = ctx.getImageData(0, 0, MASK_W, MASK_H).data;
    const rgb = new Uint8Array(MASK_W * MASK_H * 3);
    for (let i = 0; i < rgb.length; i++) rgb[i] = rgba[Math.floor(i / 3) * 4 + (i % 3)] ?? 0;
    return rgb;
  } catch {
    return null; // a frame that can't be read yet; the next redraw tries again
  }
}

/** The mask bytes as a grey picture `drawImage` can stretch. */
export function maskImage(mask: Uint8Array, cv: HTMLCanvasElement): HTMLCanvasElement | null {
  cv.width = MASK_W;
  cv.height = MASK_H;
  const ctx = cv.getContext("2d");
  if (!ctx || mask.length !== MASK_W * MASK_H) return null;
  const img = ctx.createImageData(MASK_W, MASK_H);
  for (let i = 0; i < mask.length; i++) img.data.set([mask[i], mask[i], mask[i], 255], i * 4);
  ctx.putImageData(img, 0, 0);
  return cv;
}
