import { useEffect, useRef, useState, type MouseEvent, type PointerEvent as RPointerEvent, useMemo } from "react";
import { useEditor } from "../../store/editor";
import { useApp } from "../../store/app";
import { canvasToContent, renderFrame, webcamVisible } from "../../lib/render";
import { frameRgb, maskImage, PersonMaskFeed } from "../../lib/personMask";
import { FULL_CROP } from "../../lib/crop";
import { applyDrag, hitTest, visibleAnnotations, type Handle } from "../../lib/annotations";
import { rgbToHex } from "../../lib/chroma";
import { sampleWebcam, webcamRect } from "../../lib/overlay";
import { t } from "../../i18n";
import type { Annotation, AnnotationKind, ShapeDraft } from "../../types";
import type { AspectPreset } from "../../types";
import type { MediaEngine } from "../../lib/media";
import { backend, isTauri, joinPath } from "../../backend";
import { AnnotationLayer, type Ghost } from "./AnnotationLayer";

const RATIO: Record<AspectPreset, number> = { "16:9": 16 / 9, "9:16": 9 / 16, "1:1": 1 };
/** Pick radius for handles and shapes, in content units. */
const PICK_TOL = 0.015;

type Images = { background: HTMLImageElement | null; webcamBackground: HTMLImageElement | null };

/** Loads the project images (framed-screen background, webcam background replacement) through the asset protocol. */
function useProjectImages(dir: string | undefined, bgFile: string | undefined, camFile: string | undefined): Images {
  const [imgs, setImgs] = useState<Images>({ background: null, webcamBackground: null });
  useEffect(() => {
    let alive = true;
    const load = async (file: string | undefined) => {
      if (!file || !dir || !isTauri) return null;
      try {
        const url = await backend.assetUrl(joinPath(dir, file));
        if (!url) return null;
        const img = new Image();
        img.crossOrigin = "anonymous";
        img.src = url;
        await img.decode();
        return img;
      } catch {
        return null;
      }
    };
    void Promise.all([load(bgFile), load(camFile)]).then(([background, webcamBackground]) => {
      if (alive) {
        setImgs({ background, webcamBackground });
        useEditor.setState({}); // repaint
      }
    });
    return () => {
      alive = false;
    };
  }, [dir, bgFile, camFile]);
  return imgs;
}

/** The rubber band shown while placing a ready-made shape. */
const ghostKind = (d: ShapeDraft): AnnotationKind => (d.shape === "arrow" || d.shape === "line" ? d.shape : "rect");

type Drag =
  | { mode: "shape"; draft: ShapeDraft; p1: { x: number; y: number } }
  | { mode: "create"; kind: AnnotationKind; p1: { x: number; y: number } }
  | { mode: "edit"; id: string; handle: Handle; last: { x: number; y: number } };

/** Opaque preview canvas. Re-renders on any editor state change (rAF-throttled). */
export function Preview({ aspect, engine }: { aspect: AspectPreset; engine: MediaEngine | null }) {
  const wrap = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ w: 640, h: 360 });
  const [mediaError, setMediaError] = useState<string | null>(null);
  const [ghost, setGhost] = useState<Ghost | null>(null);
  const drag = useRef<Drag | null>(null);
  const suppressClick = useRef(false);
  const project = useEditor((s) => s.project);
  const images = useProjectImages(project?.media.dir, project?.style.backgroundImage?.file, project?.style.webcam.background.image);
  const imagesRef = useRef(images);
  imagesRef.current = images;
  // The person finder's mask and its one-at-a-time requests, per recording.
  const redraw = useRef(() => {});
  const mask = useRef<CanvasImageSource | null>(null);
  const feed = useMemo(() => {
    mask.current = null;
    const grabCanvas = document.createElement("canvas");
    const maskCanvas = document.createElement("canvas");
    return new PersonMaskFeed<CanvasImageSource>(
      (rgb) => backend.personMask(rgb),
      (frame) => frameRgb(frame, grabCanvas),
      (m) => {
        mask.current = maskImage(m, maskCanvas);
        redraw.current();
      },
      (e) => {
        console.warn("person finder failed", e);
        // An old silhouette would cut every later frame wrongly.
        mask.current = null;
        redraw.current();
        useEditor.setState({ personFailed: true });
        useApp.getState().showToast(t("webcam.errFind"), "error");
      },
    );
    // Switching the finder off and on again is how a failed one gets another try.
  }, [project?.media.dir, project?.style.webcam.findPerson]);
  useEffect(() => useEditor.setState({ personFailed: false }), [feed]);

  useEffect(() => {
    const el = wrap.current!;
    const ro = new ResizeObserver(() => {
      const r = RATIO[aspect];
      const pw = el.clientWidth - 24;
      const ph = el.clientHeight - 24;
      let w = pw;
      let h = w / r;
      if (h > ph) {
        h = ph;
        w = h * r;
      }
      setSize({ w: Math.max(80, Math.floor(w)), h: Math.max(45, Math.floor(h)) });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [aspect]);

  useEffect(() => {
    const c = canvas.current!;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    c.width = Math.round(size.w * dpr);
    c.height = Math.round(size.h * dpr);
    const ctx = c.getContext("2d", { alpha: false })!;
    let raf = 0;
    let lastDraw = 0;
    const draw = () => {
      raf = 0;
      const { project, playhead, selection, playing } = useEditor.getState();
      if (!project) return;
      // While playing, never redraw faster than the recording's frame rate (the display may refresh at 120+ Hz).
      const now = performance.now();
      const fps = project.media.fps;
      if (playing && fps > 0 && now - lastDraw < 900 / fps) return;
      lastDraw = now;
      const cam = engine?.webcamFrame() ?? null;
      const findPerson = project.style.webcam.findPerson && webcamVisible(project);
      if (findPerson && cam) feed.request(cam, (cam as HTMLVideoElement).currentTime);
      renderFrame(ctx, c.width, c.height, project, playhead, {
        showFocus: selection?.kind === "zoom",
        frame: engine?.frame() ?? null,
        webcamFrame: cam,
        webcamPerson: findPerson ? mask.current : null,
        images: { background: imagesRef.current.background, webcamBackground: imagesRef.current.webcamBackground },
      });
    };
    const schedule = () => {
      if (!raf) raf = requestAnimationFrame(draw);
    };
    redraw.current = schedule;
    draw();
    const unsub = useEditor.subscribe(schedule);
    const unFrame = engine?.onFrame(() => {
      schedule();
      if (engine.error) setMediaError(engine.error);
    });
    return () => {
      unsub();
      unFrame?.();
      if (raf) cancelAnimationFrame(raf);
    };
  }, [size, engine, feed]);

  // Eyedropper: Esc cancels.
  const eyedropper = useEditor((s) => s.eyedropper);
  useEffect(() => {
    if (!eyedropper) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        useEditor.getState().setEyedropper(false);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [eyedropper]);

  /** Pointer position in content units. Creating stays inside the crop; picking and dragging must reach outside it. */
  const point = (e: { clientX: number; clientY: number }, el: HTMLElement, inCrop = true) => {
    const rect = el.getBoundingClientRect();
    const st = useEditor.getState();
    return { rect, st, ...canvasToContent(e.clientX - rect.left, e.clientY - rect.top, rect.width, rect.height, st.project!, st.playhead, inCrop) };
  };

  /** Hit test with the pick radius relative to the visible picture. */
  const pick = (a: Annotation, x: number, y: number) => {
    const c = useEditor.getState().project!.crop ?? FULL_CROP;
    return hitTest(a, x, y, PICK_TOL * c.w, PICK_TOL * c.h);
  };

  const sampleEyedropper = (e: RPointerEvent<HTMLCanvasElement>) => {
    const { rect, st } = point(e, e.currentTarget);
    const wc = st.project!.style.webcam;
    const r = webcamRect(rect.width, rect.height, wc);
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    const inside = px >= r.x && px <= r.x + r.size && py >= r.y && py <= r.y + r.size;
    let rgb: [number, number, number] | null = null;
    const cam = engine?.webcamFrame();
    if (inside && cam) rgb = sampleWebcam(cam, (px - r.x) / r.size, (py - r.y) / r.size, wc.mirror);
    else if (inside) {
      // Demo scene (no camera frame): read the pixel the preview shows.
      const c = canvas.current!;
      const d = c.getContext("2d")!.getImageData(Math.round((px / rect.width) * c.width), Math.round((py / rect.height) * c.height), 1, 1).data;
      rgb = [d[0], d[1], d[2]];
    }
    if (!rgb) {
      useApp.getState().showToast(t("webcam.eyedropperFail"), "warning");
      return;
    }
    st.setStyle("webcam", { chromaKey: { ...wc.chromaKey, color: rgbToHex(...rgb) } }, "webcam.key.color");
    st.setEyedropper(false);
  };

  const onPointerDown = (e: RPointerEvent<HTMLCanvasElement>) => {
    suppressClick.current = false;
    const st0 = useEditor.getState();
    if (!st0.project || e.button !== 0) return;
    if (st0.eyedropper) {
      suppressClick.current = true;
      sampleEyedropper(e);
      return;
    }
    const { st, x, y } = point(e, e.currentTarget);
    if (st.shapeDraft) {
      e.currentTarget.setPointerCapture?.(e.pointerId);
      suppressClick.current = true;
      drag.current = { mode: "shape", draft: st.shapeDraft, p1: { x, y } };
      setGhost({ kind: ghostKind(st.shapeDraft), p1: { x, y }, p2: { x, y } });
      return;
    }
    if (st.tool) {
      e.currentTarget.setPointerCapture?.(e.pointerId);
      suppressClick.current = true;
      drag.current = { mode: "create", kind: st.tool, p1: { x, y } };
      setGhost({ kind: st.tool, p1: { x, y }, p2: { x, y } });
      return;
    }
    // Selected annotation first (its handles), then the topmost visible one under the pointer.
    const vis = visibleAnnotations(st.project!.annotations, st.playhead);
    const sel = st.selection?.kind === "annotation" ? vis.find((a) => a.id === st.selection!.id) : undefined;
    const order: Annotation[] = [...(sel ? [sel] : []), ...vis.filter((a) => a !== sel).reverse()];
    const raw = point(e, e.currentTarget, false);
    for (const a of order) {
      const h = pick(a, raw.x, raw.y);
      if (!h) continue;
      e.currentTarget.setPointerCapture?.(e.pointerId);
      suppressClick.current = true;
      st.select({ kind: "annotation", id: a.id });
      st.setPlaying(false);
      st.beginGesture();
      drag.current = { mode: "edit", id: a.id, handle: h, last: { x: raw.x, y: raw.y } };
      return;
    }
  };

  const onPointerMove = (e: RPointerEvent<HTMLCanvasElement>) => {
    const d = drag.current;
    if (!d) return;
    const { st, x, y } = point(e, e.currentTarget, d.mode !== "edit");
    if (d.mode === "create") {
      setGhost({ kind: d.kind, p1: d.p1, p2: { x, y } });
      return;
    }
    if (d.mode === "shape") {
      setGhost({ kind: ghostKind(d.draft), p1: d.p1, p2: { x, y } });
      return;
    }
    const a = st.project!.annotations.find((q) => q.id === d.id);
    if (!a) return;
    const n = applyDrag(a, d.handle, x - d.last.x, y - d.last.y, st.project!.crop);
    d.last = { x, y };
    st.updateAnnotation(a.id, { x: n.x, y: n.y, w: n.w, h: n.h, x2: n.x2, y2: n.y2 }, { history: false });
  };

  const onPointerUp = (e: RPointerEvent<HTMLCanvasElement>) => {
    const d = drag.current;
    drag.current = null;
    if (!d) return;
    const st = useEditor.getState();
    if (d.mode === "create") {
      const { x, y } = point(e, e.currentTarget);
      setGhost(null);
      st.addAnnotation(d.kind, d.p1, { x, y });
    } else if (d.mode === "shape") {
      const { x, y } = point(e, e.currentTarget);
      setGhost(null);
      // Escape or a cancelled pointer during the drag places nothing.
      if (st.shapeDraft && e.type !== "pointercancel") void st.addShape(d.draft, d.p1, { x, y });
    } else {
      st.endGesture();
    }
  };

  /** With a zoom segment selected, clicking the preview sets its focus point. */
  const onClick = (e: MouseEvent<HTMLCanvasElement>) => {
    // The click that ends a drag on the canvas is not a focus click.
    if (suppressClick.current) return void (suppressClick.current = false);
    const st = useEditor.getState();
    if (!st.project || st.selection?.kind !== "zoom") return;
    const rect = e.currentTarget.getBoundingClientRect();
    const { x: cx, y: cy } = canvasToContent(e.clientX - rect.left, e.clientY - rect.top, rect.width, rect.height, st.project, st.playhead);
    st.updateZoom(st.selection.id, { cx, cy }, { coalesce: undefined });
  };

  const onDoubleClick = (e: MouseEvent<HTMLCanvasElement>) => {
    const { st, x, y } = point(e, e.currentTarget, false);
    const a = visibleAnnotations(st.project!.annotations, st.playhead)
      .reverse()
      .find((q) => q.kind === "text" && pick(q, x, y));
    if (a) {
      st.select({ kind: "annotation", id: a.id });
      st.setTextEdit(a.id);
    }
  };

  const sel = useEditor((s) => s.selection);
  const tool = useEditor((s) => s.tool);
  const drawingShape = useEditor((s) => !!s.shapeDraft);

  return (
    <div className="preview" ref={wrap}>
      <div style={{ position: "relative", width: size.w, height: size.h }}>
        <canvas
          ref={canvas}
          style={{ width: size.w, height: size.h, cursor: eyedropper ? "crosshair" : tool || drawingShape || sel?.kind === "zoom" ? "crosshair" : "default", touchAction: "none" }}
          role="img"
          aria-label={sel?.kind === "zoom" ? t("preview.zoomFocus") : t("preview.video")}
          onClick={onClick}
          onDoubleClick={onDoubleClick}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerUp}
        />
        <AnnotationLayer w={size.w} h={size.h} ghost={ghost} />
      </div>
      {!isTauri && <span className="preview__badge">{t("preview.demo")}</span>}
      {mediaError && (
        <span className="preview__badge preview__badge--error" role="alert">
          {t("preview.mediaError", { error: mediaError })}
        </span>
      )}
    </div>
  );
}
