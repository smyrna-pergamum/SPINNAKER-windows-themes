// The desktop behind the glass. A WebGL fragment shader draws a looping
// video (media/blackhole.mp4; media/gradient.jpg until it plays) through reeded glass that slowly flows, and a round
// glass lens that follows the pointer, bending the picture and splitting
// its colours at the rim. Scrolling frosts the glass a little more.
// Without WebGL the CSS background (the same picture under a scrim) stays.
(() => {
  const backdrop = document.querySelector('.backdrop');
  const canvas = document.getElementById('glass');
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // Videos play only while on screen, and not at all with reduced motion.
  const videos = document.querySelectorAll('video[data-autoplay]');
  if (!still && 'IntersectionObserver' in window) {
    const io = new IntersectionObserver((entries) => entries.forEach((e) => {
      if (e.isIntersecting) e.target.play().catch(() => {}); else e.target.pause();
    }), { threshold: 0.2 });
    videos.forEach((v) => io.observe(v));
  }

  // The cat clock shows the visitor's own time.
  const catTime = document.querySelector('[data-cat-time]');
  if (catTime) {
    const tick = () => { catTime.textContent = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false }); };
    tick();
    setInterval(tick, 15000);
  }

  const gl = canvas && canvas.getContext('webgl', { antialias: false, premultipliedAlpha: false });
  if (!gl) return;

  const VERT = `attribute vec2 p; varying vec2 v; void main(){ v = p * 0.5 + 0.5; gl_Position = vec4(p, 0.0, 1.0); }`;
  const FRAG = `
precision highp float;
varying vec2 v;
uniform sampler2D img;
uniform vec2 res, imgRes, mouse;
uniform float time, frost, dimBase, flip;

vec2 cover(vec2 uv) {
  float ra = res.x / res.y, ri = imgRes.x / imgRes.y;
  vec2 s = ra > ri ? vec2(1.0, ri / ra) : vec2(ra / ri, 1.0);
  return (uv - 0.5) * s + 0.5;
}
vec3 tap(vec2 uv) { return texture2D(img, cover(vec2(mix(uv.x, 1.0 - uv.x, flip), 1.0 - uv.y))).rgb; }

void main() {
  vec2 uv = v;
  vec2 px = uv * res;
  float t = time * 0.04;

  // The wallpaper drifts like warm air under the glass.
  vec2 w = uv + 0.035 * vec2(sin(uv.y * 3.1 + t * 2.0), cos(uv.x * 2.4 - t * 1.6));

  // Reeded glass: vertical ribs, each one a small cylinder lens.
  float rib = 54.0 * (res.y / 900.0);
  float fx = fract(px.x / rib);
  float slope = fx * 2.0 - 1.0;
  float ribPower = mix(0.012, 0.03, frost);
  w.x += slope * ribPower;

  // The pointer lens: a glass droplet with a curved surface.
  vec2 d = (px - mouse) / res.y;
  float r = 0.15;
  float dist = length(d);
  float inLens = 1.0 - smoothstep(r - 0.004, r, dist);
  float z = sqrt(max(0.0, 1.0 - (dist * dist) / (r * r)));
  vec2 bend = -(d / r) * (1.0 - z) * 0.09 * inLens;
  // Inside the lens the ribs disappear: it is clear glass.
  w.x -= slope * ribPower * inLens;

  vec3 col;
  col.r = tap(w + bend * 1.10).r;
  col.g = tap(w + bend).g;
  col.b = tap(w + bend * 0.90).b;

  // Each rib catches light on one side.
  col *= mix(1.0, 0.9 + 0.12 * (1.0 - abs(slope)), 1.0 - inLens);

  // The lens rim: a thin bright edge and a soft shadow outside it.
  float rim = smoothstep(r - 0.01, r - 0.002, dist) * inLens;
  float shade = smoothstep(r + 0.05, r, dist) * (1.0 - inLens);
  col += rim * 0.22;
  col *= 1.0 - shade * 0.25;

  // Dim for reading; frost more as the page scrolls.
  float dim = mix(dimBase, 0.86, frost);
  col = mix(col, col * 0.3, dim * (1.0 - inLens * 0.55));
  gl_FragColor = vec4(col, 1.0);
}`;

  const shader = (type, src) => {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
    return s;
  };
  let prog;
  try {
    prog = gl.createProgram();
    gl.attachShader(prog, shader(gl.VERTEX_SHADER, VERT));
    gl.attachShader(prog, shader(gl.FRAGMENT_SHADER, FRAG));
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
  } catch (e) {
    console.warn('glass: WebGL shader failed, keeping the picture', e);
    return;
  }
  gl.useProgram(prog);

  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(prog, 'p');
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  const U = (n) => gl.getUniformLocation(prog, n);
  const u = { res: U('res'), imgRes: U('imgRes'), mouse: U('mouse'), time: U('time'), frost: U('frost'), dimBase: U('dimBase'), flip: U('flip') };
  gl.uniform1f(u.dimBase, 0.7);
  gl.uniform1f(u.flip, 0);

  const image = new Image();
  image.src = 'media/gradient.jpg';
  image.decode().then(() => {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, image);
    gl.uniform2f(u.imgRes, image.naturalWidth, image.naturalHeight);
    start();
    if (!still) startVideo();
  }).catch(() => {});

  // Once it can play, the looping video takes the picture's place under the
  // glass, one new frame per draw. The picture stays if it cannot play.
  let video = null;
  function startVideo() {
    const v = document.createElement('video');
    v.src = 'media/blackhole.mp4';
    v.muted = true; v.loop = true; v.playsInline = true; v.preload = 'auto';
    v.addEventListener('playing', () => {
      video = v;
      gl.uniform2f(u.imgRes, v.videoWidth, v.videoHeight);
      // The black hole is dark already: dim it less than the bright picture.
      gl.uniform1f(u.dimBase, 0.25);
      // Mirrored, so the black hole sits on the right, away from the headline.
      gl.uniform1f(u.flip, 1);
    }, { once: true });
    v.play().catch(() => {});
    document.addEventListener('visibilitychange', () => { if (document.hidden) v.pause(); else v.play().catch(() => {}); });
  }

  let w = 0, h = 0, scale = 1;
  const size = () => {
    scale = Math.min(window.devicePixelRatio || 1, 1.5) * 0.75;
    w = Math.round(innerWidth * scale);
    h = Math.round(innerHeight * scale);
    canvas.width = w; canvas.height = h;
    gl.viewport(0, 0, w, h);
    gl.uniform2f(u.res, w, h);
  };

  // The lens rests to the right of the headline until the pointer moves.
  const target = { x: innerWidth * 0.72, y: innerHeight * 0.45 };
  const lens = { ...target };
  let idle = true;
  addEventListener('pointermove', (e) => { target.x = e.clientX; target.y = e.clientY; idle = false; }, { passive: true });

  let frost = 0;
  const readScroll = () => { frost = Math.min(1, scrollY / (innerHeight * 1.2)); };
  addEventListener('scroll', readScroll, { passive: true });

  const draw = (ms) => {
    if (idle && !still) {
      const s = ms / 1000;
      target.x = innerWidth * (0.7 + 0.12 * Math.sin(s * 0.35));
      target.y = innerHeight * (0.45 + 0.15 * Math.sin(s * 0.5 + 1.2));
    }
    lens.x += (target.x - lens.x) * 0.12;
    lens.y += (target.y - lens.y) * 0.12;
    gl.uniform2f(u.mouse, lens.x * scale, h - lens.y * scale);
    gl.uniform1f(u.time, still ? 0 : ms / 1000);
    gl.uniform1f(u.frost, frost);
    if (video && video.readyState >= 2) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, video);
    gl.drawArrays(gl.TRIANGLES, 0, 6);
  };

  let raf = 0;
  const loop = (ms) => { draw(ms); raf = requestAnimationFrame(loop); };

  function start() {
    size();
    readScroll();
    backdrop.classList.add('gl');
    addEventListener('resize', () => { size(); draw(performance.now()); });
    if (still) {
      // One quiet frame; redraw only when the visitor moves the lens.
      lens.x = target.x; lens.y = target.y;
      draw(0);
      addEventListener('pointermove', () => { lens.x = target.x; lens.y = target.y; draw(0); }, { passive: true });
      addEventListener('scroll', () => draw(0), { passive: true });
      return;
    }
    raf = requestAnimationFrame(loop);
    document.addEventListener('visibilitychange', () => {
      cancelAnimationFrame(raf);
      if (!document.hidden) raf = requestAnimationFrame(loop);
    });
  }
})();
