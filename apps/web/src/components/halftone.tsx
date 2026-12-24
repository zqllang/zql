"use client";

import { useEffect, useRef } from "react";

const VERTEX = `attribute vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }`;

/**
 * Folded sheets of squares. Each cell samples a slow density field, sizes its
 * square by it, and drops out at random where the field is thin.
 */
const FRAGMENT = `
precision highp float;
uniform vec2 size;
uniform float cell, time;

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

// A band running along \`angle\`, dense at one edge and fading to the other.
float sheet(vec2 p, float angle, float edge, float width) {
  vec2 normal = vec2(-sin(angle), cos(angle));
  float d = (dot(p, normal) - edge) / width;
  return smoothstep(-0.03, 0.03, d) * pow(1.0 - clamp(d, 0.0, 1.0), 1.3);
}

void main() {
  vec2 id = floor(gl_FragCoord.xy / cell);
  vec2 local = fract(gl_FragCoord.xy / cell) - 0.5;
  vec2 p = (id * cell - 0.5 * size) / size.y;

  float t = time * 0.12;
  p.y += 0.07 * sin(p.x * 1.7 + t * 2.1) + 0.03 * sin(p.x * 4.3 - t * 3.0);
  p.x += 0.05 * sin(p.y * 2.9 + t * 1.6);

  float field = max(
    sheet(p, 0.52, -0.34 + 0.05 * sin(t), 0.62),
    max(
      0.85 * sheet(p, -0.44, 0.10 + 0.06 * cos(t * 1.3), 0.50),
      0.55 * sheet(p, 0.52, 0.42 + 0.04 * sin(t * 0.7), 0.80)
    )
  );

  float keep = step(hash(id), smoothstep(0.0, 0.34, field));
  float side = keep * mix(0.12, 0.43, field);
  float inside = step(max(abs(local.x), abs(local.y)), side);
  vec3 gold = vec3(0.957, 0.718, 0.157) * mix(0.42, 1.0, field);
  gl_FragColor = vec4(mix(vec3(0.055, 0.054, 0.051), gold, inside), 1.0);
}`;

/** Decorative animated texture. Renders one still frame if motion is reduced. */
export function Halftone({ className }: { className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    const gl = canvas?.getContext("webgl", { antialias: false, alpha: false });
    if (!canvas || !gl) return;

    const program = gl.createProgram();
    for (const [type, source] of [
      [gl.VERTEX_SHADER, VERTEX],
      [gl.FRAGMENT_SHADER, FRAGMENT],
    ] as const) {
      const shader = gl.createShader(type);
      if (!shader) return;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return;
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.bindAttribLocation(program, 0, "p");
    gl.vertexAttribPointer(gl.getAttribLocation(program, "p"), 2, gl.FLOAT, false, 0, 0);
    const uniform = (name: string) => gl.getUniformLocation(program, name);
    const [size, cell, time] = [uniform("size"), uniform("cell"), uniform("time")];

    const still = matchMedia("(prefers-reduced-motion: reduce)");
    let frame = 0;
    let visible = false;

    const draw = (now: number) => {
      gl.uniform1f(time, still.matches ? 0 : now / 1000);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      frame = visible && !still.matches ? requestAnimationFrame(draw) : 0;
    };
    const restart = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(draw);
    };
    const resize = new ResizeObserver(() => {
      const ratio = Math.min(devicePixelRatio, 2);
      canvas.width = Math.round(canvas.clientWidth * ratio);
      canvas.height = Math.round(canvas.clientHeight * ratio);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.uniform2f(size, canvas.width, canvas.height);
      gl.uniform1f(cell, Math.round(8 * ratio));
      restart();
    });
    const intersection = new IntersectionObserver(([entry]) => {
      visible = entry?.isIntersecting ?? false;
      if (visible) restart();
    });
    resize.observe(canvas);
    intersection.observe(canvas);
    still.addEventListener("change", restart);
    return () => {
      cancelAnimationFrame(frame);
      resize.disconnect();
      intersection.disconnect();
      still.removeEventListener("change", restart);
    };
  }, []);

  return <canvas ref={ref} className={className} aria-hidden="true" />;
}
