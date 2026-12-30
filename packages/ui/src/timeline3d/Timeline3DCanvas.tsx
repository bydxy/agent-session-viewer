import React, { useCallback, useEffect, useImperativeHandle, useMemo, useRef, useState } from 'react';
import { projectCanonicalEvents, type SpatialEvent, type SpatialNode } from './spatialModel';
import './timeline3d.css';

export interface Timeline3DCameraHandle {
  resetCamera: () => void;
}

export interface Timeline3DCanvasProps {
  events: readonly SpatialEvent[];
  selectedEventId?: string | null | undefined;
  showLabels?: boolean | undefined;
  resetKey?: number | undefined;
  onSelectEvent?: ((eventId: string) => void) | undefined;
  onFallbackTo2D?: (() => void) | undefined;
  className?: string;
}

interface Camera {
  yaw: number;
  pitch: number;
  distance: number;
  panX: number;
  panY: number;
}

interface ProjectedPoint {
  node: SpatialNode;
  x: number;
  y: number;
  leftPct: number;
  topPct: number;
  depth: number;
  radius: number;
}

interface Palette {
  background: string;
  text: string;
  accent: string;
  success: string;
  warning: string;
  danger: string;
  border: string;
}

const INITIAL_CAMERA: Camera = { yaw: -0.45, pitch: -0.18, distance: 5.4, panX: 0, panY: 0 };

const readPalette = (canvas: HTMLCanvasElement): Palette => {
  const styles = getComputedStyle(canvas);
  const read = (name: string, fallback: string): string => styles.getPropertyValue(name).trim() || fallback;
  return {
    background: read('--asv-bg-canvas', 'transparent'),
    text: read('--asv-text-primary', 'currentColor'),
    accent: read('--asv-accent', 'currentColor'),
    success: read('--asv-status-success', 'currentColor'),
    warning: read('--asv-status-warning', 'currentColor'),
    danger: read('--asv-status-danger', 'currentColor'),
    border: read('--asv-border-default', 'currentColor'),
  };
};

const parseColor = (value: string): [number, number, number, number] => {
  const hex = value.trim().replace(/^#/, '');
  if (/^[0-9a-f]{3,8}$/i.test(hex)) {
    const expanded = hex.length <= 4 ? hex.split('').map((part) => `${part}${part}`).join('') : hex;
    const numeric = Number.parseInt(expanded.slice(0, 6), 16);
    const alpha = expanded.length >= 8 ? Number.parseInt(expanded.slice(6, 8), 16) / 255 : 1;
    return [((numeric >> 16) & 255) / 255, ((numeric >> 8) & 255) / 255, (numeric & 255) / 255, alpha];
  }
  const rgb = value.match(/rgba?\(\s*([\d.]+)[, ]+\s*([\d.]+)[, ]+\s*([\d.]+)(?:\s*[,/]\s*([\d.]+))?/i);
  if (rgb) return [Number(rgb[1]) / 255, Number(rgb[2]) / 255, Number(rgb[3]) / 255, rgb[4] ? Number(rgb[4]) : 1];
  return [0, 0, 0, 0];
};

const supportsWebGL = (canvas: HTMLCanvasElement): boolean => {
  try {
    const context = canvas.getContext('webgl2', { antialias: true }) ?? canvas.getContext('webgl', { antialias: true });
    return Boolean(context && typeof context.clear === 'function' && typeof context.createShader === 'function' && typeof context.createProgram === 'function');
  } catch {
    return false;
  }
};

const resizeCanvas = (canvas: HTMLCanvasElement): { width: number; height: number } => {
  const ratio = Math.max(1, window.devicePixelRatio || 1);
  const width = Math.max(1, Math.floor(canvas.clientWidth * ratio));
  const height = Math.max(1, Math.floor(canvas.clientHeight * ratio));
  if (canvas.width !== width) canvas.width = width;
  if (canvas.height !== height) canvas.height = height;
  return { width, height };
};

const projectNode = (node: SpatialNode, camera: Camera, width: number, height: number): ProjectedPoint => {
  const cosYaw = Math.cos(camera.yaw);
  const sinYaw = Math.sin(camera.yaw);
  const rotatedX = node.x * cosYaw - node.z * sinYaw;
  const rotatedZ = node.x * sinYaw + node.z * cosYaw;
  const cosPitch = Math.cos(camera.pitch);
  const sinPitch = Math.sin(camera.pitch);
  const rotatedY = node.y * cosPitch - rotatedZ * sinPitch;
  const depth = rotatedY * sinPitch + rotatedZ * cosPitch;
  const perspective = camera.distance / Math.max(1.5, camera.distance + depth);
  const x = width / 2 + camera.panX + rotatedX * width * 0.26 * perspective;
  const y = height / 2 + camera.panY - rotatedY * height * 0.24 * perspective;
  return {
    node,
    x,
    y,
    leftPct: width > 0 ? (x / width) * 100 : 0,
    topPct: height > 0 ? (y / height) * 100 : 0,
    depth,
    radius: Math.max(4, 7 * perspective),
  };
};

const createProgram = (gl: WebGLRenderingContext): WebGLProgram | null => {
  const vertex = gl.createShader(gl.VERTEX_SHADER);
  const fragment = gl.createShader(gl.FRAGMENT_SHADER);
  if (!vertex || !fragment) return null;
  gl.shaderSource(vertex, 'attribute vec2 a_position; attribute float a_size; attribute vec4 a_color; varying vec4 v_color; void main() { gl_Position = vec4(a_position, 0.0, 1.0); gl_PointSize = a_size; v_color = a_color; }');
  gl.shaderSource(fragment, 'precision mediump float; varying vec4 v_color; void main() { vec2 point = gl_PointCoord - vec2(0.5); if (dot(point, point) > 0.25) discard; gl_FragColor = v_color; }');
  gl.compileShader(vertex);
  gl.compileShader(fragment);
  if (!gl.getShaderParameter(vertex, gl.COMPILE_STATUS) || !gl.getShaderParameter(fragment, gl.COMPILE_STATUS)) {
    gl.deleteShader(vertex);
    gl.deleteShader(fragment);
    return null;
  }
  const program = gl.createProgram();
  if (!program) return null;
  gl.attachShader(program, vertex);
  gl.attachShader(program, fragment);
  gl.linkProgram(program);
  gl.deleteShader(vertex);
  gl.deleteShader(fragment);
  return gl.getProgramParameter(program, gl.LINK_STATUS) ? program : null;
};

/** Optional read-only WebGL spatial timeline renderer with automatic 2D fallback. */
export const Timeline3DCanvas = React.forwardRef<Timeline3DCameraHandle, Timeline3DCanvasProps>(function Timeline3DCanvas(
  { events, selectedEventId, showLabels = true, resetKey = 0, onSelectEvent, onFallbackTo2D, className },
  ref,
): React.JSX.Element {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const cameraRef = useRef<Camera>({ ...INITIAL_CAMERA });
  const dragRef = useRef<{ x: number; y: number; mode: 'orbit' | 'pan' } | null>(null);
  const nodes = useMemo(() => projectCanonicalEvents(events), [events]);
  const nodesRef = useRef(nodes);
  const selectedIdRef = useRef<string | null | undefined>(selectedEventId);
  const drawRef = useRef<((time: number) => void) | null>(null);
  nodesRef.current = nodes;
  selectedIdRef.current = selectedEventId;
  const [availability, setAvailability] = useState<'checking' | 'available' | 'unavailable'>('checking');
  const [projected, setProjected] = useState<readonly ProjectedPoint[]>([]);

  const resetCamera = useCallback((): void => {
    cameraRef.current = { ...INITIAL_CAMERA };
    drawRef.current?.(performance.now());
  }, []);
  useImperativeHandle(ref, () => ({ resetCamera }), [resetCamera]);
  useEffect(() => {
    if (resetKey > 0) resetCamera();
  }, [resetCamera, resetKey]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return undefined;
    if (!supportsWebGL(canvas)) {
      setAvailability('unavailable');
      return undefined;
    }
    setAvailability('available');
    const gl = (canvas.getContext('webgl2', { antialias: true }) ?? canvas.getContext('webgl', { antialias: true })) as WebGLRenderingContext | null;
    if (!gl) {
      setAvailability('unavailable');
      return undefined;
    }
    const program = createProgram(gl);
    if (!program) {
      setAvailability('unavailable');
      return undefined;
    }
    const position = gl.getAttribLocation(program, 'a_position');
    const size = gl.getAttribLocation(program, 'a_size');
    const color = gl.getAttribLocation(program, 'a_color');
    const buffer = gl.createBuffer();
    if (position < 0 || size < 0 || color < 0 || !buffer) {
      setAvailability('unavailable');
      return undefined;
    }
    let palette = readPalette(canvas);
    const reducedMotion = (): boolean => (
      document.documentElement.dataset.reducedMotion === 'true'
      || window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true
    );
    let frame = 0;
    let visible = !document.hidden;
    let lastLabelUpdate = 0;
    const draw = (time: number): void => {
      if (!visible) return;
      const { width, height } = resizeCanvas(canvas);
      const camera = cameraRef.current;
      if (!reducedMotion() && !dragRef.current) camera.yaw += 0.0008;
      gl.viewport(0, 0, width, height);
      const [r, g, b, a] = parseColor(palette.background);
      gl.clearColor(r, g, b, a);
      gl.clear(gl.COLOR_BUFFER_BIT);
      const points = nodesRef.current.map((node) => projectNode(node, camera, width, height));
      const visiblePoints = points.filter((point) => point.depth < camera.distance * 2);
      const data = new Float32Array(visiblePoints.length * 7);
      const activeId = selectedIdRef.current;
      const selected = activeId ? nodesRef.current.find((node) => node.eventId === activeId) : undefined;
      const colorFor = (node: SpatialNode): string => (
        node.status === 'success'
          ? palette.success
          : node.status === 'retry'
            ? palette.warning
            : node.status === 'error'
              ? palette.danger
              : node.status === 'running'
                ? palette.accent
                : palette.border
      );
      visiblePoints.forEach((point, index) => {
        const [pointR, pointG, pointB, pointA] = parseColor(colorFor(point.node));
        const offset = index * 7;
        data[offset] = (point.x / width) * 2 - 1;
        data[offset + 1] = 1 - (point.y / height) * 2;
        data[offset + 2] = point.node === selected ? point.radius + 4 : point.radius;
        data[offset + 3] = pointR;
        data[offset + 4] = pointG;
        data[offset + 5] = pointB;
        data[offset + 6] = pointA;
      });
      gl.useProgram(program);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW);
      gl.enableVertexAttribArray(position);
      gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 28, 0);
      gl.enableVertexAttribArray(size);
      gl.vertexAttribPointer(size, 1, gl.FLOAT, false, 28, 8);
      gl.enableVertexAttribArray(color);
      gl.vertexAttribPointer(color, 4, gl.FLOAT, false, 28, 12);
      gl.drawArrays(gl.POINTS, 0, visiblePoints.length);
      if (time - lastLabelUpdate > 80 || lastLabelUpdate === 0) {
        lastLabelUpdate = time;
        setProjected(visiblePoints);
      }
      if (!reducedMotion()) frame = window.requestAnimationFrame(draw);
    };
    const onVisibility = (): void => {
      visible = !document.hidden;
      if (visible && !reducedMotion() && frame === 0) frame = window.requestAnimationFrame(draw);
      if (!visible && frame !== 0) window.cancelAnimationFrame(frame);
      if (!visible) frame = 0;
    };
    const themeObserver = typeof MutationObserver !== 'undefined'
      ? new MutationObserver(() => {
        palette = readPalette(canvas);
        if (visible) draw(performance.now());
      })
      : null;
    themeObserver?.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme', 'data-reduced-motion'],
    });
    document.addEventListener('visibilitychange', onVisibility);
    const onResize = (): void => {
      if (visible) draw(performance.now());
    };
    window.addEventListener('resize', onResize);
    drawRef.current = draw;
    draw(performance.now());
    return () => {
      drawRef.current = null;
      themeObserver?.disconnect();
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('resize', onResize);
      if (frame !== 0) window.cancelAnimationFrame(frame);
      gl.deleteBuffer(buffer);
      gl.deleteProgram(program);
    };
  }, []);

  useEffect(() => {
    drawRef.current?.(performance.now());
  }, [nodes, selectedEventId, showLabels]);

  const onPointerDown = (event: React.PointerEvent<HTMLCanvasElement>): void => {
    if (availability !== 'available') return;
    dragRef.current = { x: event.clientX, y: event.clientY, mode: event.shiftKey || event.button === 2 ? 'pan' : 'orbit' };
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const onPointerMove = (event: React.PointerEvent<HTMLCanvasElement>): void => {
    const previous = dragRef.current;
    if (!previous) return;
    const ratio = Math.max(1, window.devicePixelRatio || 1);
    if (previous.mode === 'pan') {
      cameraRef.current.panX += (event.clientX - previous.x) * ratio;
      cameraRef.current.panY += (event.clientY - previous.y) * ratio;
    } else {
      cameraRef.current.yaw += (event.clientX - previous.x) * 0.008;
      cameraRef.current.pitch = Math.max(-1.1, Math.min(1.1, cameraRef.current.pitch + (event.clientY - previous.y) * 0.008));
    }
    dragRef.current = { x: event.clientX, y: event.clientY, mode: previous.mode };
    drawRef.current?.(performance.now());
  };
  const onPointerUp = (event: React.PointerEvent<HTMLCanvasElement>): void => {
    dragRef.current = null;
    event.currentTarget.releasePointerCapture?.(event.pointerId);
  };
  const onWheel = (event: React.WheelEvent<HTMLCanvasElement>): void => {
    if (availability !== 'available') return;
    event.preventDefault();
    cameraRef.current.distance = Math.max(2.2, Math.min(12, cameraRef.current.distance + event.deltaY * 0.008));
    drawRef.current?.(performance.now());
  };
  const onClick = (event: React.MouseEvent<HTMLCanvasElement>): void => {
    if (availability !== 'available' || !onSelectEvent) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const ratio = Math.max(1, window.devicePixelRatio || 1);
    const width = Math.max(1, Math.floor(rect.width * ratio));
    const height = Math.max(1, Math.floor(rect.height * ratio));
    const point = nodesRef.current
      .map((node) => projectNode(node, cameraRef.current, width, height))
      .find((candidate) => Math.hypot(candidate.x - (event.clientX - rect.left) * ratio, candidate.y - (event.clientY - rect.top) * ratio) <= candidate.radius + 10);
    if (point) onSelectEvent(point.node.eventId);
  };

  if (availability === 'unavailable') {
    return (
      <div className={`asv-timeline3d-fallback${className ? ` ${className}` : ''}`} role="status">
        <strong>WebGL unavailable</strong>
        <span>3D spatial timeline requires WebGL in the current environment. You can switch back to the 2D timeline.</span>
        <button type="button" onClick={onFallbackTo2D}>Switch back to 2D Timeline</button>
      </div>
    );
  }

  return (
    <div className={`asv-timeline3d-canvas-shell${className ? ` ${className}` : ''}`}>
      <canvas
        ref={canvasRef}
        className="asv-timeline3d-canvas"
        aria-label="3D spatial timeline"
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        onContextMenu={(event) => event.preventDefault()}
        onWheel={onWheel}
        onClick={onClick}
      />
      {showLabels ? (
        <div className="asv-timeline3d-labels" aria-hidden="true">
          {projected.map((point) => (
            <span
              key={point.node.eventId}
              className="asv-timeline3d-label"
              style={{ left: `${point.leftPct}%`, top: `${point.topPct}%` }}
            >
              {point.node.summary || point.node.eventId}
            </span>
          ))}
        </div>
      ) : null}
    </div>
  );
});

export { supportsWebGL };
export default Timeline3DCanvas;
