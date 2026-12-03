// Depth effects: cards that lean toward the pointer, the 3D ring of screenshots, and the pieces that
// unfold as you scroll. Everything reads fine with this file missing or with reduced motion.
(function () {
  var still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  var fine = matchMedia("(hover: hover) and (pointer: fine)").matches;

  if (!still && fine) {
    document.querySelectorAll(".card, .metric, .run-card, .tilt").forEach(function (el) {
      el.classList.add("tilts");
      el.addEventListener("pointermove", function (e) {
        var r = el.getBoundingClientRect();
        var x = (e.clientX - r.left) / r.width, y = (e.clientY - r.top) / r.height;
        var max = r.width > 600 ? 3 : 7;
        el.style.setProperty("--ry", (x - 0.5) * max + "deg");
        el.style.setProperty("--rx", (0.5 - y) * max + "deg");
        el.style.setProperty("--gx", x * 100 + "%");
        el.style.setProperty("--gy", y * 100 + "%");
      });
      el.addEventListener("pointerleave", function () { el.style.removeProperty("--rx"); el.style.removeProperty("--ry"); });
    });
  }

  // The ring: panels on a cylinder. Arrows, drag and arrow keys turn it; it drifts when left alone.
  var ring = document.querySelector("[data-ring]");
  if (ring) {
    var track = ring.querySelector(".ring-track");
    var items = Array.prototype.slice.call(track.children);
    var step = 360 / items.length, angle = 0, target = 0, held = null, moved = 0, idle = 0;
    var caption = ring.parentNode.querySelector("[data-ring-caption]");
    var flat = matchMedia("(max-width: 760px)");
    items.forEach(function (it, i) { it.style.setProperty("--a", i * step + "deg"); });
    var front = -1;
    var paint = function () {
      track.style.setProperty("--spin", angle + "deg");
      var f = ((Math.round(-angle / step) % items.length) + items.length) % items.length;
      if (f !== front) {
        front = f;
        items.forEach(function (it, i) { it.classList.toggle("front", i === f); });
        if (caption) caption.textContent = items[f].getAttribute("data-label");
      }
    };
    var turn = function (n) { target = Math.round(target / step) * step - n * step; idle = performance.now(); if (still) { angle = target; paint(); } };
    ring.parentNode.querySelectorAll("[data-ring-turn]").forEach(function (b) { b.addEventListener("click", function () { turn(+b.getAttribute("data-ring-turn")); }); });
    ring.addEventListener("keydown", function (e) {
      if (e.key === "ArrowRight") turn(1); else if (e.key === "ArrowLeft") turn(-1); else return;
      e.preventDefault();
    });
    ring.addEventListener("pointerdown", function (e) { if (!flat.matches) { held = { x: e.clientX, from: angle }; moved = 0; } });
    addEventListener("pointermove", function (e) {
      if (!held) return;
      var dx = e.clientX - held.x;
      moved = Math.max(moved, Math.abs(dx));
      target = angle = held.from + dx * 0.18;
      paint();
    });
    addEventListener("pointerup", function () { if (held) { held = null; turn(0); } });
    // A drag must not also open the screenshot under it.
    ring.addEventListener("click", function (e) { if (moved > 6) { e.stopPropagation(); e.preventDefault(); } }, true);
    ring.addEventListener("dragstart", function (e) { e.preventDefault(); });
    var hover = false;
    ring.addEventListener("pointerenter", function () { hover = true; });
    ring.addEventListener("pointerleave", function () { hover = false; });
    paint();
    if (!still) (function spin(now) {
      if (!held && !hover && now - idle > 3800 && !flat.matches && !document.querySelector(".lightbox")) { target -= step; idle = now; }
      angle += (target - angle) * 0.08;
      paint();
      requestAnimationFrame(spin);
    })(performance.now());
  }

  // --p runs 0 → 1 as the element crosses the screen; CSS turns it into the unfolding.
  var unfold = Array.prototype.slice.call(document.querySelectorAll("[data-unfold]"));
  if (unfold.length && !still) {
    var queued = false;
    var update = function () {
      queued = false;
      unfold.forEach(function (el) {
        var r = el.getBoundingClientRect();
        var p = Math.min(1, Math.max(0, (innerHeight - r.top) / (innerHeight * 0.75)));
        el.style.setProperty("--p", p.toFixed(3));
      });
    };
    var ask = function () { if (!queued) { queued = true; requestAnimationFrame(update); } };
    addEventListener("scroll", ask, { passive: true });
    addEventListener("resize", ask);
    update();
  }
})();
