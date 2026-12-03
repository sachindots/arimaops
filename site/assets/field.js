// The 3D particle field behind every page: one cloud of points that takes five shapes as you scroll
// (lion, team orbit, gate tunnel, layer stack, globe). Plain WebGL, no library, with a lighter 2D drawing for
// browsers that have WebGL turned off. A section picks its shape with
// data-scene="0..4", where the cloud sits with data-x (-1..1) and how bright it is with data-glow (0..1).
(function () {
  var canvas = document.getElementById("field");
  if (!canvas) return;
  var gl = canvas.getContext("webgl", { alpha: true, antialias: false, powerPreference: "low-power" });
  var ctx = gl ? null : canvas.getContext("2d");
  if (!gl && !ctx) return;

  var still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  var small = matchMedia("(max-width: 760px)").matches;
  var N = gl ? (small ? 6000 : 16000) : (small ? 2200 : 5000);
  var TAU = Math.PI * 2;

  // Seeded so the shapes are the same on every visit.
  var seed = 7;
  function rnd() { seed = (seed * 16807) % 2147483647; return seed / 2147483647; }

  function onSphere(cx, cy, cz, r) {
    var z = rnd() * 2 - 1, a = rnd() * TAU, s = Math.sqrt(1 - z * z);
    return [cx + r * s * Math.cos(a), cy + r * s * Math.sin(a), cz + r * z];
  }

  // The lion mark, drawn to a hidden canvas and sampled.
  function lion() {
    var path = document.querySelector(".brand svg");
    var S = 240, c = document.createElement("canvas");
    c.width = c.height = S;
    var g = c.getContext("2d");
    g.scale(S / 24, S / 24);
    g.fillStyle = "#fff";
    if (path) path.querySelectorAll("path").forEach(function (p) {
      g.fill(new Path2D(p.getAttribute("d")), p.getAttribute("fill-rule") || "nonzero");
    });
    var data = g.getImageData(0, 0, S, S).data, pts = [];
    for (var y = 0; y < S; y++) for (var x = 0; x < S; x++) if (data[(y * S + x) * 4 + 3] > 128) pts.push([x, y]);
    return function () {
      if (!pts.length) return onSphere(0, 0, 0, 1);
      var p = pts[(rnd() * pts.length) | 0];
      var x = (p[0] + rnd()) / S * 2 - 1, y = 1 - (p[1] + rnd()) / S * 2;
      // A little thickness, domed toward the middle, so it reads as a solid when it turns.
      var dome = Math.max(0, 1 - x * x - y * y) * 0.34;
      return [x * 1.15, y * 1.15, dome + (rnd() < 0.5 ? -0.1 : 0.1) + (rnd() - 0.5) * 0.04];
    };
  }

  // A lead in the middle, six workers around it, spokes between them.
  function orbit(i) {
    var k = i / N, w = (rnd() * 6) | 0, a = w / 6 * TAU, R = 1.25;
    var wx = Math.cos(a) * R, wz = Math.sin(a) * R, wy = (w % 2 ? 0.16 : -0.16);
    if (k < 0.26) return onSphere(0, 0, 0, 0.36);
    if (k < 0.66) return onSphere(wx, wy, wz, 0.15);
    if (k < 0.78) { var t = rnd(); return [wx * t, wy * t, wz * t]; }
    var b = rnd() * TAU, r = k < 0.9 ? R : R * 1.34 + (rnd() - 0.5) * 0.08;
    return [Math.cos(b) * r, (rnd() - 0.5) * 0.015, Math.sin(b) * r];
  }

  // Five gates, one behind the other.
  function gates(i) {
    var g = i % 5, a = rnd() * TAU, z = (g - 2) * 0.62;
    if (rnd() < 0.12) return [(rnd() - 0.5) * 0.04, (rnd() - 0.5) * 0.04, (rnd() * 4.4 - 2.2) * 0.62];
    var r = 0.92 + (rnd() < 0.8 ? (rnd() - 0.5) * 0.035 : 0.12);
    return [Math.cos(a) * r, Math.sin(a) * r, z];
  }

  // Four plates: you, HQ, agents, models.
  function layers(i) {
    var l = i % 4, n = 22, gx = (rnd() * n) | 0, gz = (rnd() * n) | 0;
    var along = rnd();
    var x = (gx + (rnd() < 0.5 ? along : 0)) / n, z = (gz + (rnd() < 0.5 ? 0 : along)) / n;
    return [x * 2 - 1, (l - 1.5) * 0.46, z * 2 - 1];
  }

  function globe(i) {
    if (i % 4 === 0) { var lat = (((rnd() * 9) | 0) - 4) / 9 * Math.PI, a = rnd() * TAU; return [Math.cos(lat) * Math.cos(a) * 1.2, Math.sin(lat) * 1.2, Math.cos(lat) * Math.sin(a) * 1.2]; }
    return onSphere(0, 0, 0, 1.2);
  }

  var shapes = [lion(), orbit, gates, layers, globe];
  var stride = shapes.length * 3 + 1;
  var data = new Float32Array(N * stride);
  for (var s = 0; s < shapes.length; s++) for (var i = 0; i < N; i++) data.set(shapes[s](i), i * stride + s * 3);
  for (var j = 0; j < N; j++) data[j * stride + stride - 1] = rnd();

  var vs = [
    "attribute vec3 a0,a1,a2,a3,a4; attribute float seed;",
    "uniform float scene,time,aspect,shift,scale,dpr,intro,burstAt; uniform vec2 rot,mouse;",
    "varying float vSeed; varying float vDepth; varying float vLight;",
    "float w(float s,float i){ return clamp(1.0-abs(s-i),0.0,1.0); }",
    "void main(){",
    "  float s = clamp(scene + (seed-0.5)*0.3*sin(fract(scene)*3.14159), 0.0, 4.0);",
    "  vec3 p = a0*w(s,0.0)+a1*w(s,1.0)+a2*w(s,2.0)+a3*w(s,3.0)+a4*w(s,4.0);",
    "  float burst = sin(fract(s)*3.14159);",
    "  p += vec3(sin(seed*91.0+time),cos(seed*57.0+time*0.8),sin(seed*33.0+time*1.2))*(0.008+burst*0.28*seed);",
    "  vLight = 0.0;",
    // A tenth of the points circle the lion on three tilted rings.
    "  float halo = step(seed,0.2) * w(s,0.0);",
    "  if(halo>0.0){ float k=floor(fract(seed*1811.0)*3.0); float an=fract(seed*937.0)*6.28318 + time*(0.35+k*0.16)*(k==1.0?-1.0:1.0); float r=1.28+k*0.13;",
    "    vec3 h=vec3(cos(an)*r, sin(an)*r*(k==0.0?0.26:0.5), sin(an)*r*0.8); if(k==2.0) h=vec3(h.y*1.1,h.x,h.z); p=mix(p,h,halo); vLight=0.35+0.9*step(0.86,fract(an*0.477-time*0.2)); }",
    // A band of light sweeps up the shape.
    "  vLight += smoothstep(0.16,0.0,abs(p.y - (fract(time*0.16)*4.4-2.2)));",
    // Points fly in from far out on the first load, and scatter again on a click.
    "  vec3 far = normalize(vec3(sin(seed*311.0),cos(seed*173.0),sin(seed*517.0)))*(2.0+fract(seed*29.0)*3.0);",
    "  float arrive = clamp(intro*1.6 - fract(seed*13.0)*0.6, 0.0, 1.0); arrive = 1.0-pow(1.0-arrive,3.0);",
    "  p = mix(far, p, arrive) + far*0.1*burstAt*fract(seed*71.0);",
    "  float cy=cos(rot.x), sy=sin(rot.x), cx=cos(rot.y), sx=sin(rot.y);",
    "  p = vec3(cy*p.x+sy*p.z, p.y, -sy*p.x+cy*p.z);",
    "  p = vec3(p.x, cx*p.y-sx*p.z, sx*p.y+cx*p.z);",
    "  float d = 4.0 - p.z;",
    "  vec2 q = p.xy * scale * 2.6 / d;",
    "  vec2 at = vec2(q.x/aspect + shift, q.y);",
    "  vec2 away = (at - mouse) * vec2(aspect,1.0); float near = smoothstep(0.34,0.0,length(away));",
    "  at += normalize(away+0.0001) * near * 0.11 / vec2(aspect,1.0); vLight += near*0.9;",
    "  gl_Position = vec4(at, 0.0, 1.0);",
    "  vLight += 0.35*sin(time*2.4+seed*400.0)*step(0.9,seed);",
    "  gl_PointSize = dpr * (1.0 + seed*2.2 + step(0.985,seed)*3.0) * 3.4 / d;",
    "  vSeed = seed; vDepth = clamp((p.z+1.4)/2.8, 0.0, 1.0);",
    "}"].join("\n");
  var fs = [
    "precision mediump float; uniform float glow; varying float vSeed; varying float vDepth; varying float vLight;",
    "void main(){",
    "  float d = length(gl_PointCoord-0.5)*2.0; if(d>1.0) discard;",
    "  vec3 c = mix(vec3(0.15,0.42,0.95), vec3(0.18,0.86,0.93), fract(vSeed*7.3));",
    "  if(vSeed>0.985) c = vec3(0.85,0.97,1.0);",
    "  c = mix(c, vec3(0.82,0.98,1.0), clamp(vLight,0.0,1.0));",
    "  float a = (1.0-d*d) * (0.25+0.75*vDepth) * glow * (1.0 + max(vLight,0.0)*1.4);",
    "  gl_FragColor = vec4(c*a, a);",
    "}"].join("\n");

  var U = {};
  if (gl) {
  function shader(type, src) {
    var sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    return sh;
  }
  var prog = gl.createProgram();
  gl.attachShader(prog, shader(gl.VERTEX_SHADER, vs));
  gl.attachShader(prog, shader(gl.FRAGMENT_SHADER, fs));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) { console.warn(gl.getProgramInfoLog(prog)); canvas.remove(); return; }
  gl.useProgram(prog);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
  ["a0", "a1", "a2", "a3", "a4", "seed"].forEach(function (name, k) {
    var loc = gl.getAttribLocation(prog, name);
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, k === 5 ? 1 : 3, gl.FLOAT, false, stride * 4, k * 12);
  });
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE);
  ["scene", "time", "aspect", "shift", "scale", "dpr", "rot", "glow", "intro", "burstAt", "mouse"].forEach(function (n) { U[n] = gl.getUniformLocation(prog, n); });
  }

  // What the page asks for at this scroll position.
  var stops = Array.prototype.slice.call(document.querySelectorAll("[data-scene]"));
  function want() {
    var mid = scrollY + innerHeight * 0.5;
    var list = stops.map(function (el) {
      var r = el.getBoundingClientRect();
      return { top: r.top + scrollY, bottom: r.bottom + scrollY, scene: +el.dataset.scene, x: +(el.dataset.x || 0), glow: +(el.dataset.glow || 0.5) };
    });
    if (!list.length) return { scene: 0, x: 0.45, glow: 0.35 };
    var a = list[0], b = list[0], t = 0, blend = innerHeight * 0.6;
    for (var k = 0; k < list.length; k++) {
      if (mid >= list[k].top - blend / 2) { a = list[Math.max(0, k - 1)]; b = list[k]; t = Math.min(1, Math.max(0, (mid - (list[k].top - blend / 2)) / blend)); }
    }
    var mix = function (p, q) { return p + (q - p) * t; };
    return { scene: mix(a.scene, b.scene), x: mix(a.x, b.x), glow: mix(a.glow, b.glow) };
  }

  var dpr = 1;
  function resize() {
    dpr = Math.min(devicePixelRatio || 1, 1.75);
    canvas.width = Math.round(canvas.clientWidth * dpr);
    canvas.height = Math.round(canvas.clientHeight * dpr);
    if (gl) gl.viewport(0, 0, canvas.width, canvas.height);
  }
  resize();

  var mx = 0, my = 0, px = 0, py = 0, burst = 0, born = null;
  if (!still) addEventListener("pointerdown", function () { burst = 1; }, { passive: true });
  if (!still) addEventListener("pointermove", function (e) { mx = e.clientX / innerWidth - 0.5; my = e.clientY / innerHeight - 0.5; }, { passive: true });

  var cur = want(), spin = 0, last = 0;
  // Yaw and pitch that show each shape best; the orbit and globe also keep turning.
  var YAW = [0, 0, 0.72, 0.7, 0], PITCH = [0, 0.46, 0.12, 0.5, 0.2], SPIN = [0, 1, 0, 0.25, 1];
  function at(arr, s) { var k = Math.min(3, Math.floor(s)); return arr[k] + (arr[k + 1] - arr[k]) * (s - k); }

  function draw(ms) {
    var t = still ? 0 : ms / 1000, dt = Math.min(0.05, t - last);
    last = t;
    var w = want(), ease = still ? 1 : 0.075;
    cur.scene += (w.scene - cur.scene) * ease;
    cur.x += (w.x - cur.x) * ease;
    cur.glow += (w.glow - cur.glow) * ease;
    px += (mx - px) * 0.05;
    py += (my - py) * 0.05;
    var aspect = canvas.width / canvas.height, wide = aspect > 1;
    var turning = at(SPIN, cur.scene);
    spin = (spin + dt * 0.22) % TAU;
    // The angle eases back to zero between turning and still shapes instead of snapping.
    var yaw = at(YAW, cur.scene) + Math.sin(spin) * Math.PI * 0.5 * turning + Math.sin(t * 0.35) * 0.28 * (1 - turning) + px * 0.7;
    if (born === null) born = t;
    burst *= 0.94;
    var intro = still ? 1 : Math.min(1, (t - born) / 2.6);
    if (ctx) { paint(t, yaw, at(PITCH, cur.scene) + py * 0.5, aspect, wide, intro); return; }
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform1f(U.scene, cur.scene);
    gl.uniform1f(U.time, t);
    gl.uniform1f(U.aspect, aspect);
    gl.uniform1f(U.shift, wide ? cur.x * 0.52 : 0);
    gl.uniform1f(U.scale, wide ? 1 : Math.min(1, aspect * 1.25));
    gl.uniform1f(U.dpr, dpr * Math.max(0.8, canvas.clientHeight / 800));
    gl.uniform2f(U.rot, yaw, at(PITCH, cur.scene) + py * 0.5);
    gl.uniform1f(U.glow, cur.glow * (wide ? 1 : 0.6));
    gl.uniform1f(U.intro, intro);
    gl.uniform1f(U.burstAt, burst);
    gl.uniform2f(U.mouse, still || (!mx && !my) ? 9 : mx * 2, still ? 9 : -my * 2);
    gl.drawArrays(gl.POINTS, 0, N);
  }

  // The same cloud without WebGL: fewer points, projected here.
  function paint(t, yaw, pitch, aspect, wide, intro) {
    var W = canvas.width, H = canvas.height, sc = wide ? 1 : Math.min(1, aspect * 1.25), shift = wide ? cur.x * 0.52 : 0;
    var lo = Math.min(3, Math.floor(cur.scene)), f = cur.scene - lo, loose = Math.sin(f * Math.PI);
    var cy = Math.cos(yaw), sy = Math.sin(yaw), cx = Math.cos(pitch), sx = Math.sin(pitch);
    var mX = (mx + 0.5) * W, mY = (my + 0.5) * H, reach = H * 0.17, size = dpr * Math.max(0.8, canvas.clientHeight / 800);
    ctx.clearRect(0, 0, W, H);
    ctx.globalCompositeOperation = "lighter";
    for (var tone = 0; tone < 2; tone++) {
      ctx.fillStyle = tone ? "#2ee0ee" : "#3b7bf5";
      for (var i = tone; i < N; i += 2) {
        var o = i * stride, a = o + lo * 3, b = a + 3, seed = data[o + stride - 1];
        var x = data[a] + (data[b] - data[a]) * f, y = data[a + 1] + (data[b + 1] - data[a + 1]) * f, z = data[a + 2] + (data[b + 2] - data[a + 2]) * f;
        var wob = 0.008 + loose * 0.28 * seed;
        x += Math.sin(seed * 91 + t) * wob; y += Math.cos(seed * 57 + t * 0.8) * wob;
        // Fly in from far out, and scatter again on a click.
        var in_ = Math.min(1, Math.max(0, intro * 1.6 - (seed * 13 % 1) * 0.6)); in_ = 1 - Math.pow(1 - in_, 3);
        var far = 2 + (seed * 29 % 1) * 3, out = (1 - in_) * far + burst * 0.1 * far * (seed * 71 % 1);
        x = x * in_ + Math.sin(seed * 311) * out; y = y * in_ + Math.cos(seed * 173) * out; z = z * in_ + Math.sin(seed * 517) * out;
        var rx = cy * x + sy * z, rz = -sy * x + cy * z, ry = cx * y - sx * rz, d = 4 - (sx * y + cx * rz);
        if (d < 0.4) continue;
        var X = (rx * sc * 2.6 / d / aspect + shift + 1) / 2 * W, Y = (1 - ry * sc * 2.6 / d) / 2 * H;
        var dx = X - mX, dy = Y - mY, near = !still && (mx || my) ? Math.max(0, 1 - Math.sqrt(dx * dx + dy * dy) / reach) : 0;
        if (near) { X += dx * near * 0.35; Y += dy * near * 0.35; }
        var sweep = Math.max(0, 1 - Math.abs(ry - ((t * 0.16) % 1 * 4.4 - 2.2)) / 0.16);
        var r = size * (1.1 + seed * 1.9 + (seed > 0.985 ? 3 : 0)) * 3.4 / d;
        ctx.globalAlpha = Math.min(1, cur.glow * (wide ? 1 : 0.6) * (0.55 + sweep + near));
        ctx.fillRect(X - r / 2, Y - r / 2, r, r);
      }
    }
    ctx.globalAlpha = 1;
  }

  function loop(ms) { draw(ms); requestAnimationFrame(loop); }
  if (still) {
    draw(0);
    addEventListener("scroll", function () { requestAnimationFrame(draw); }, { passive: true });
  } else requestAnimationFrame(loop);
  addEventListener("resize", function () { resize(); if (still) draw(0); });
})();
