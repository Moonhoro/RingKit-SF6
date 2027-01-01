import { useEffect, useRef } from 'react';
import { uiText } from './i18n';
export type OutfitScene = {
  vertices: string;
  indices: string;
  parts: { first: number; count: number; color: number[]; map: number | null }[];
  maps: { width: number; height: number; pixels: string }[];
};
const vertexShader = `#version 300 es
layout(location=0) in vec3 pos;
layout(location=1) in vec3 normal;
layout(location=2) in vec2 tex;
uniform vec3 center;
uniform vec3 scale;
uniform vec2 rotation;
out vec3 n;
out vec2 uv;
vec3 rotate(vec3 p) {
  vec2 s=sin(rotation), c=cos(rotation);
  p.xz=mat2(c.x,-s.x,s.x,c.x)*p.xz;
  p.yz=mat2(c.y,s.y,-s.y,c.y)*p.yz;
  return p;
}
void main(){
  n=rotate(normal);
  uv=tex;
  gl_Position=vec4(rotate(pos-center)*scale,1.);
}`;
const fragmentShader = `#version 300 es
precision highp float;
in vec3 n;
in vec2 uv;
uniform sampler2D albedo;
uniform vec3 color;
uniform bool textured;
out vec4 pixel;
void main(){
  vec3 normal=normalize(n);
  float light=max(-.35,dot(normal,normalize(vec3(-.41,.55,.72))));
  vec3 base=textured?texture(albedo,uv).rgb:color;
  float rim=pow(1.-abs(normal.z),3.)*.13;
  pixel=vec4(base*(.57+.55*light)+rim,1.);
}`;
function bytes(data: string) {
  const raw = atob(data),
    result = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) result[i] = raw.charCodeAt(i);
  return result;
}

function viewer(canvas: HTMLCanvasElement, scene: OutfitScene) {
  const gl = canvas.getContext('webgl2', { alpha: true, antialias: true });
  if (!gl) throw Error('WebGL2');
  const program = gl.createProgram()!;
  function shader(type: number, source: string) {
    const obj = gl!.createShader(type)!;
    gl!.shaderSource(obj, source);
    gl!.compileShader(obj);
    gl!.attachShader(program, obj);
    gl!.deleteShader(obj);
  }
  shader(gl.VERTEX_SHADER, vertexShader);
  shader(gl.FRAGMENT_SHADER, fragmentShader);
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error('WebGL shader');
  gl.useProgram(program);
  gl.enable(gl.DEPTH_TEST);
  const verts = bytes(scene.vertices),
    data = new DataView(verts.buffer);
  const lo = [Infinity, Infinity, Infinity],
    hi = lo.map(() => -Infinity);
  for (let k = 0; k < verts.length; k += 20)
    for (let i = 0; i < 3; i++) {
      const x = data.getFloat32(k + i * 4, true);
      lo[i] = Math.min(lo[i], x);
      hi[i] = Math.max(hi[i], x);
    }
  const size = Math.max(...hi.map((x, i) => x - lo[i]));
  if (!Number.isFinite(size) || size < 0.001) throw Error('empty');
  const vb = gl.createBuffer(),
    ib = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, vb);
  gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STATIC_DRAW);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, bytes(scene.indices), gl.STATIC_DRAW);
  gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 20, 0);
  gl.vertexAttribPointer(1, 3, gl.BYTE, true, 20, 12);
  gl.vertexAttribPointer(2, 2, gl.HALF_FLOAT, false, 20, 16);
  for (let i = 0; i < 3; i++) gl.enableVertexAttribArray(i);
  const maps = scene.maps.map((t) => {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA,
      t.width,
      t.height,
      0,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      bytes(t.pixels),
    );
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    return tex;
  });
  const loc = (name: string) => gl.getUniformLocation(program, name);
  gl.uniform3fv(
    loc('center'),
    lo.map((x, i) => (x + hi[i]) / 2),
  );
  const rotation = loc('rotation'),
    scale = loc('scale'),
    tint = loc('color'),
    textured = loc('textured');
  const draw = (yaw: number, pitch: number, zoom: number) => {
    const w = canvas.width,
      h = canvas.height;
    gl.viewport(0, 0, w, h);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const factor = (1.86 * Math.min(w, h) * zoom) / size;
    gl.uniform3f(scale, factor / w, factor / h, -0.96 / size);
    gl.uniform2f(rotation, yaw, pitch);
    for (const p of scene.parts) {
      gl.uniform3fv(
        tint,
        p.color.map((c) => c / 255),
      );
      gl.uniform1i(textured, p.map === null ? 0 : 1);
      gl.bindTexture(gl.TEXTURE_2D, p.map === null ? null : maps[p.map]);
      gl.drawElements(gl.TRIANGLES, p.count, gl.UNSIGNED_INT, p.first * 4);
    }
  };
  return {
    draw,
    dispose: () => {
      maps.forEach((t) => gl.deleteTexture(t));
      gl.deleteBuffer(vb);
      gl.deleteBuffer(ib);
      gl.deleteProgram(program);
    },
  };
}

export function OutfitCanvas({
  scene,
  angle,
  large,
  expand,
  fallback,
}: {
  scene: OutfitScene;
  angle: number;
  large: boolean;
  expand: () => void;
  fallback: () => void;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const refresh = useRef<() => void>(() => {});
  const view = useRef({ x: 0, y: 0, zoom: 1 });
  const drag = useRef<{ x: number; y: number; start: number; tilt: number; moved: boolean } | null>(
    null,
  );
  useEffect(() => {
    const c = ref.current!;
    let renderer: ReturnType<typeof viewer>;
    try {
      renderer = viewer(c, scene);
    } catch {
      fallback();
      return;
    }
    let frame = 0;
    refresh.current = () => {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        const { x, y, zoom } = view.current;
        renderer.draw(x, y, zoom);
      });
    };
    const observer = new ResizeObserver(() => {
      const ratio = Math.min(devicePixelRatio * 1.5, 2);
      c.width = Math.max(1, Math.floor(c.clientWidth * ratio));
      c.height = Math.max(1, Math.floor(c.clientHeight * ratio));
      refresh.current();
    });
    observer.observe(c);
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      view.current.zoom = Math.max(0.6, Math.min(3, view.current.zoom * Math.exp(-e.deltaY * 0.0015)));
      refresh.current();
    };
    c.addEventListener('wheel', wheel, { passive: false });
    c.addEventListener('webglcontextlost', fallback);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
      renderer.dispose();
      c.removeEventListener('wheel', wheel);
      c.removeEventListener('webglcontextlost', fallback);
    };
  }, [scene]);
  useEffect(() => {
    view.current.x = (angle * Math.PI) / 4;
    refresh.current();
  }, [angle]);
  return (
    <canvas
      ref={ref}
      className="fitShape"
      title={uiText('拖动旋转，滚轮缩放，双击复位')}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        drag.current = {
          x: e.clientX,
          y: e.clientY,
          start: view.current.x,
          tilt: view.current.y,
          moved: false,
        };
      }}
      onPointerMove={(e) => {
        const d = drag.current;
        if (!d) return;
        const dx = e.clientX - d.x,
          dy = e.clientY - d.y;
        if (Math.abs(dx) + Math.abs(dy) < 4 && !d.moved) return;
        d.moved = true;
        view.current.x = d.start + dx * 0.014;
        view.current.y = Math.min(1.5, Math.max(-1.5, d.tilt + dy * 0.01));
        refresh.current();
      }}
      onPointerCancel={() => {
        drag.current = null;
      }}
      onPointerUp={() => {
        if (drag.current && !drag.current.moved && !large) expand();
        drag.current = null;
      }}
      onDoubleClick={() => {
        view.current = { x: 0, y: 0, zoom: 1 };
        refresh.current();
      }}
    />
  );
}
