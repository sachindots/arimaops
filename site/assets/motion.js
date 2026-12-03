// Motion on top of the page: the headline assembling, agents circling the lion, a task running through its
// gates, the ticker, headings arriving, and small pointer effects. Without it (or with reduced motion) the
// page is simply still.
(function () {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  var root = document.documentElement;
  root.classList.add("moving");
  var $ = function (s) { return Array.prototype.slice.call(document.querySelectorAll(s)); };

  // Headline: each word flips up in turn. Words are wrapped in place so the line breaks stay.
  var n = 0;
  function split(node) {
    Array.prototype.slice.call(node.childNodes).forEach(function (c) {
      if (c.nodeType === 1) { if (c.tagName !== "BR") split(c); return; }
      var frag = document.createDocumentFragment();
      c.textContent.split(/(\s+)/).forEach(function (w) {
        if (!w.trim()) { frag.appendChild(document.createTextNode(w)); return; }
        var s = document.createElement("span");
        s.className = "w";
        s.style.setProperty("--i", n++);
        s.textContent = w;
        frag.appendChild(s);
      });
      node.replaceChild(frag, c);
    });
  }
  var h1 = document.querySelector(".hero3 h1");
  if (h1) { h1.setAttribute("aria-label", h1.textContent.replace(/\s+/g, " ").trim()); split(h1); h1.classList.add("split"); }

  // Scroll progress bar and a soft light that follows the pointer.
  var bar = document.body.appendChild(Object.assign(document.createElement("div"), { className: "progress" }));
  var glow = document.body.appendChild(Object.assign(document.createElement("div"), { className: "cursor-glow" }));
  bar.setAttribute("aria-hidden", "true");
  glow.setAttribute("aria-hidden", "true");
  var progress = function () { bar.style.transform = "scaleX(" + scrollY / Math.max(1, root.scrollHeight - innerHeight) + ")"; };
  addEventListener("scroll", progress, { passive: true });
  progress();
  addEventListener("pointermove", function (e) { glow.style.transform = "translate(" + e.clientX + "px," + e.clientY + "px)"; }, { passive: true });

  // Buttons lean toward the pointer.
  $(".btn").forEach(function (b) {
    b.addEventListener("pointermove", function (e) {
      var r = b.getBoundingClientRect();
      b.style.translate = (e.clientX - r.left - r.width / 2) * 0.18 + "px " + (e.clientY - r.top - r.height / 2) * 0.3 + "px";
    });
    b.addEventListener("pointerleave", function () { b.style.translate = ""; });
  });

  // Headings, cards and rows arrive as they scroll into view, one after another.
  var arrive = $(".head > *, .feature > *, .flow-tab, .step, .arch3 li, .chapters li, .grid > .card, .metric, .gallery-panel, .bug-card, .stat");
  if (typeof IntersectionObserver === "function") {
    var io = new IntersectionObserver(function (es) {
      es.forEach(function (e) {
        if (!e.isIntersecting) return;
        io.unobserve(e.target);
        e.target.classList.add("arrived");
        // Let the tilt and hover transforms take over afterwards.
        setTimeout(function () { e.target.classList.remove("arrive", "arrived"); }, 1600);
      });
    }, { threshold: 0.1 });
    arrive.forEach(function (el) {
      if (el.classList.contains("reveal")) return;
      el.style.setProperty("--d", Array.prototype.indexOf.call(el.parentNode.children, el) % 6 * 0.09 + "s");
      el.classList.add("arrive");
      io.observe(el);
    });
  }

  // Hero stats count up.
  $(".hero3-stats b").forEach(function (b) {
    var to = +b.textContent, t0 = performance.now() + 700;
    (function tick(t) {
      var k = Math.min(1, Math.max(0, (t - t0) / 1100));
      b.textContent = Math.round(to * (1 - Math.pow(1 - k, 3)));
      if (k < 1) requestAnimationFrame(tick);
    })(performance.now());
  });

  // Agents circling the lion, in depth: nearer ones are larger and in front.
  var orbit = document.querySelector("[data-orbit]");
  if (orbit) {
    var pods = Array.prototype.slice.call(orbit.querySelectorAll(".pod"));
    var states = pods.map(function (p) { return p.getAttribute("data-states").split("|"); });
    var shown = pods.map(function () { return -1; });
    (function turn(t) {
      if (scrollY < innerHeight * 1.2) {
        var rx = orbit.clientWidth / 2, ry = orbit.clientHeight / 2;
        pods.forEach(function (p, i) {
          var a = t / 3600 + i / pods.length * Math.PI * 2, z = Math.sin(a);
          p.style.transform = "translate(-50%,-50%) translate(" + Math.cos(a) * rx + "px," + (z * ry * 0.85 + Math.sin(a * 2 + i) * 14) + "px) scale(" + (0.86 + z * 0.18) + ")";
          p.style.opacity = 0.78 + z * 0.22;
          p.style.zIndex = z > 0 ? 3 : 1;
          var s = Math.floor(t / 2600 + i * 0.7) % states[i].length;
          if (s !== shown[i]) { shown[i] = s; var em = p.querySelector("em"); em.textContent = states[i][s]; em.classList.remove("swap"); void em.offsetWidth; em.classList.add("swap"); }
        });
      }
      requestAnimationFrame(turn);
    })(performance.now());
  }

  // One task running through the gates, over and over.
  var run = document.querySelector("[data-run]");
  if (run) {
    var rows = Array.prototype.slice.call(run.querySelectorAll("li"));
    var at = 0;
    (function next() {
      rows.forEach(function (r, i) { r.classList.toggle("done", i < at); r.classList.toggle("now", i === at); });
      var last = at === rows.length;
      at = last ? 0 : at + 1;
      setTimeout(next, last ? 2600 : 1400);
    })();
  }
})();
